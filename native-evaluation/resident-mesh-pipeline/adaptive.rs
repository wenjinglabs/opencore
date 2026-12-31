//! Optional, geometry-only bounded derived cache with exact two-touch gate.
//! The existing pipeline's adapter, scratch preflight and builder are shared.
//! No payload insertion/eviction, dirty acknowledgement, GPU cache or I/O.
use super::{signature,Cached,Error,Limits,MeshRef,Mode,Scratch,Signature,MAX_CACHE_BYTES,MAX_UNIT_FACES};
use super::owner::{Key,Owner};
use super::mesh::Quad;
const NONE:u16=u16::MAX;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Policy{Eager,TwoTouch}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Stats{
    pub hits:u64,pub misses:u64,pub builds:u64,pub admissions:u64,pub evictions:u64,
    pub invalidated:u64,pub first_touch_bypasses:u64,pub budget_bypasses:u64,pub rejects:u64,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Memory{
    pub slots:usize,pub slot_bytes:usize,pub cached_sections:usize,pub cache_entry_bytes:usize,
    pub quad_bytes:usize,pub retained_bytes:usize,pub peak_retained_bytes:usize,pub scratch_backing_bytes:usize,
    pub cap_bytes:usize,
}
// Owner window id is checked/reset globally, center generation nonzero and
// unique for the lifetime of that owner, and each of the four neighbor keys
// is uniquely determined by the center slot's generation. Generation zero
// is missing. Each pair includes exact revision. Not a probabilistic hash.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]struct Seen([u64;10]);
impl Seen{
    fn of(s:&Signature)->Self{
        let mut a=[0;10];
        a[0]=s.center.generation;a[1]=s.center.revision;
        for(i,f)in [0,1,4,5].into_iter().enumerate(){
            if let Some(n)=s.neighbors[f]{a[2+i*2]=n.generation;a[3+i*2]=n.revision;}
        }
        debug_assert_ne!(a[0],0);Self(a)
    }
}
struct Slot{seen:Seen,cached:Option<Box<Cached>>,prev:u16,next:u16}
impl Default for Slot{fn default()->Self{Self{seen:Seen::default(),cached:None,prev:NONE,next:NONE}}}
pub struct Adaptive{
    side:i32,area:usize,mode:Mode,policy:Policy,limits:Limits,slots:Vec<Slot>,scratch:Scratch,
    slot_bytes:usize,quad_bytes:usize,cached:usize,peak:usize,
    head:u16,tail:u16,last:Option<(u64,u64)>,stats:Stats,
}
fn bump(x:&mut u64){*x=x.saturating_add(1)}
impl Adaptive{
    pub fn new(radius:u8,mode:Mode,limits:Limits,policy:Policy)->Result<Self,Error>{
        if radius>super::owner::residency::MAX_RADIUS{return Err(Error::Shape)}
        if limits.max_scratch_quads>MAX_UNIT_FACES||limits.max_cache_bytes>MAX_CACHE_BYTES{return Err(Error::CacheBudget)}
        let side=i32::from(radius)*2+1;let area=(side*side)as usize;assert!(area<usize::from(NONE));
        // If even exact tracking metadata cannot fit the requested cache
        // budget, support a permanent zero-metadata direct-only instance.
        let slots:Vec<Slot>=if area*size_of::<Slot>()<=limits.max_cache_bytes{
            (0..area).map(|_|Slot::default()).collect()
        }else{Vec::new()};
        let slot_bytes=slots.capacity()*size_of::<Slot>();
        if slot_bytes>limits.max_cache_bytes{return Err(Error::CacheBudget)}
        Ok(Self{side,area,mode,policy,limits,slots,scratch:Scratch::new(limits.max_scratch_quads),
            slot_bytes,quad_bytes:0,cached:0,peak:slot_bytes,head:NONE,tail:NONE,last:None,stats:Stats::default()})
    }
    pub fn stats(&self)->Stats{self.stats}
    fn retained(&self)->usize{self.slot_bytes+self.cached*size_of::<Cached>()+self.quad_bytes}
    pub fn memory(&self)->Memory{
        Memory{slots:self.slots.len(),slot_bytes:self.slot_bytes,cached_sections:self.cached,
            cache_entry_bytes:self.cached*size_of::<Cached>(),quad_bytes:self.quad_bytes,retained_bytes:self.retained(),
            peak_retained_bytes:self.peak,scratch_backing_bytes:self.scratch.backing_bytes(),cap_bytes:self.limits.max_cache_bytes}
    }
    fn index(&self,k:Key)->usize{(k.x.rem_euclid(self.side)*self.side+k.z.rem_euclid(self.side))as usize}
    fn detach(&mut self,i:usize){
        let p=self.slots[i].prev;let n=self.slots[i].next;
        if p==NONE{self.head=n}else{self.slots[p as usize].next=n}
        if n==NONE{self.tail=p}else{self.slots[n as usize].prev=p}
        self.slots[i].prev=NONE;self.slots[i].next=NONE;
    }
    fn attach_head(&mut self,i:usize){
        debug_assert!(self.slots[i].cached.is_some()&&self.slots[i].prev==NONE&&self.slots[i].next==NONE);
        let h=self.head;
        self.slots[i].next=h;
        if h==NONE{self.tail=i as u16}else{self.slots[h as usize].prev=i as u16}
        self.head=i as u16;
    }
    fn touch(&mut self,i:usize){
        if self.head!=i as u16{self.detach(i);self.attach_head(i)}
    }
    fn discard(&mut self,i:usize,evict:bool){
        if let Some(old)=self.slots[i].cached.take(){
            self.detach(i);self.quad_bytes-=old.quads.len()*size_of::<Quad>();self.cached-=1;
            // Require fresh reuse evidence after eviction to reduce churn.
            self.slots[i].seen=Seen::default();
            if evict{bump(&mut self.stats.evictions)}else{bump(&mut self.stats.invalidated)}
        }
    }
    fn reset_window(&mut self){
        while self.tail!=NONE{self.discard(self.tail as usize,false)}
        for s in &mut self.slots{s.seen=Seen::default()}
    }
    fn sync<const S:bool>(&mut self,owner:&Owner<S>)->Result<(),Error>{
        let Some(center)=owner.center()else{
            if self.last.is_some(){self.reset_window();self.last=None}
            return Ok(())
        };
        if owner.memory().resident_count!=self.area{return Err(Error::Shape)}
        let window=owner.entry(center).ok_or(Error::Invariant)?.stamp.window;
        let now=(window,owner.epoch());
        if self.last!=Some(now){
            if self.last.is_some_and(|(old,_)|old!=window){self.reset_window()}
            else{
                // Only cached geometry needs pruning. Exact seen keys are
                // checked when requested, no old hint can serve output.
                let mut j=self.head;
                while j!=NONE{
                    let i=j as usize;let next=self.slots[i].next;
                    let old=self.slots[i].cached.as_ref().expect("LRU resident").signature;
                    if signature(owner,old.center.key)!=Some(old){self.discard(i,false)}
                    j=next;
                }
            }
            self.last=Some(now);
        }
        Ok(())
    }
    fn build<const S:bool>(&mut self,owner:&Owner<S>,key:Key)->Result<(),Error>{
        if let Err(e)=self.scratch.build(owner,key,self.mode){bump(&mut self.stats.rejects);return Err(e)}
        bump(&mut self.stats.builds);Ok(())
    }
    fn scratch_ref(&self,s:Signature)->MeshRef<'_>{
        MeshRef{signature:s,quads:&self.scratch.mesh.quads,deferred:&self.scratch.mesh.deferred}
    }
    fn cached_ref(&self,i:usize)->MeshRef<'_>{
        let c=self.slots[i].cached.as_ref().expect("checked cached mesh");
        MeshRef{signature:c.signature,quads:&c.quads,deferred:&c.deferred}
    }
    /// Explicit direct path. Same exact current ownership signature and
    /// preflight; no admission/read-history update, no mesh caching.
    pub fn direct<'a,const S:bool>(&'a mut self,owner:&'a Owner<S>,key:Key)->Result<MeshRef<'a>,Error>{
        self.sync(owner)?;let sig=signature(owner,key).ok_or(Error::Missing)?;
        self.build(owner,key)?;Ok(self.scratch_ref(sig))
    }
    /// Exact hit only on full current signature, independent of admission.
    /// On miss build ONCE, then return scratch if cold, too big or tracking
    /// disabled. After two identical successful requests, may retain a
    /// separate derived copy. Strict caps apply before allocation; evict
    /// valid derived LRU entries only, never owner data or save state.
    pub fn get<'a,const S:bool>(&'a mut self,owner:&'a Owner<S>,key:Key)->Result<MeshRef<'a>,Error>{
        self.sync(owner)?;let sig=signature(owner,key).ok_or(Error::Missing)?;
        if self.slots.is_empty(){
            bump(&mut self.stats.misses);self.build(owner,key)?;
            bump(&mut self.stats.budget_bypasses);return Ok(self.scratch_ref(sig))
        }
        let i=self.index(key);
        if self.slots[i].cached.as_ref().is_some_and(|c|c.signature==sig){
            bump(&mut self.stats.hits);self.touch(i);return Ok(self.cached_ref(i))
        }
        bump(&mut self.stats.misses);self.discard(i,false);
        let seen=Seen::of(&sig);
        let admit=self.policy==Policy::Eager||self.slots[i].seen==seen;
        self.build(owner,key)?;
        self.slots[i].seen=seen;
        if !admit{bump(&mut self.stats.first_touch_bypasses);return Ok(self.scratch_ref(sig))}
        let bytes=self.scratch.mesh.quads.len()*size_of::<Quad>();
        let new_bytes=size_of::<Cached>()+bytes;
        if self.slot_bytes+new_bytes>self.limits.max_cache_bytes{
            bump(&mut self.stats.budget_bypasses);return Ok(self.scratch_ref(sig))
        }
        while self.retained()+new_bytes>self.limits.max_cache_bytes{
            assert_ne!(self.tail,NONE);self.discard(self.tail as usize,true)
        }
        // Scratch is already bounded and remains allocated separately.
        // Allocate only AFTER making room. Cached struct + exact boxed
        // quads are both counted at their backing lengths.
        let quads:Box<[Quad]>=self.scratch.mesh.quads.as_slice().into();
        let deferred=self.scratch.mesh.deferred;
        self.slots[i].cached=Some(Box::new(Cached{signature:sig,quads,deferred}));
        self.cached+=1;self.quad_bytes+=bytes;self.attach_head(i);
        self.peak=self.peak.max(self.retained());bump(&mut self.stats.admissions);
        debug_assert!(self.retained()<=self.limits.max_cache_bytes);
        Ok(self.cached_ref(i))
    }
}

#[cfg(test)]mod tests{
    use super::*;
    use super::super::{Pipeline,MAX_UNIT_FACES};
    use super::super::owner::{Registry,Format,Limits as OwnerLimits,HOT_BYTES,CELLS};
    use super::super::owner::codec::{ColdSection,MAX_BYTES};
    fn k(x:i32,z:i32)->Key{Key{x,z}}
    fn ix(x:usize,y:usize,z:usize)->usize{x+16*z+256*y}
    fn owner(reg:&Registry,r:u8)->Owner<'_,false>{
        let area=(2*usize::from(r)+1).pow(2);
        Owner::new(reg,r,0,OwnerLimits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+MAX_BYTES}).unwrap()
    }
    fn load<const S:bool>(w:&mut Owner<S>,reg:&Registry,center:Key,seed:u64){
        let req=w.begin_move(center,Format::Mcc1).unwrap();
        let keys=w.incoming(req).unwrap().to_vec();
        for key in keys{
            let mut a=[0u16;CELLS];let mut x=seed^((key.x as u64)<<32)^(key.z as u64);
            if seed==0{a[ix(15,8,8)]=3;a[ix(0,8,8)]=9;}
            else{for (i,v) in a.iter_mut().enumerate(){
                x=x.wrapping_mul(6364136223846793005).wrapping_add(1);
                if x>>61>5||i==ix(15,8,8){*v=[3,4,5,6,9,10,11][(x%7)as usize]}
            }}
            let c=ColdSection::encode(reg,reg.fingerprint(),[key.x*16,0,key.z*16],&a).unwrap();
            w.stage(req,key,c.bytes()).unwrap();
        }w.commit(req).unwrap()
    }
    fn lim(cap:usize)->Limits{Limits{max_cache_bytes:cap,max_scratch_quads:MAX_UNIT_FACES}}
    fn assert_list(p:&Adaptive){
        let mut seen=vec![false;p.slots.len()];let mut j=p.head;let mut prev=NONE;let mut total=0;let mut bytes=0usize;
        while j!=NONE{
            let i=j as usize;assert!(!seen[i]);seen[i]=true;total+=1;
            assert_eq!(p.slots[i].prev,prev);bytes+=p.slots[i].cached.as_ref().unwrap().quads.len()*size_of::<Quad>();
            prev=j;j=p.slots[i].next;
        }
        assert_eq!(p.tail,prev);assert_eq!(p.cached,total);assert_eq!(p.quad_bytes,bytes);
        for(i,s)in p.slots.iter().enumerate(){assert_eq!(s.cached.is_some(),seen[i]);if !seen[i]{assert_eq!((s.prev,s.next),(NONE,NONE));}}
        assert!(p.memory().retained_bytes<=p.memory().cap_bytes);assert!(p.peak<=p.limits.max_cache_bytes);
    }
    fn same<const S:bool>(a:&mut Adaptive,d:&mut Pipeline,w:&Owner<S>,key:Key){
        let x=a.get(w,key);let y=d.direct(w,key);
        match (x,y){
            (Ok(x),Ok(y))=>{assert_eq!(x.signature,y.signature);assert_eq!(x.quads,y.quads);assert_eq!(*x.deferred,*y.deferred)}
            (Err(e),Err(f))=>assert_eq!(e,f),
            _=>panic!("adaptive mesh did not match exact direct path"),
        }
        assert_list(a);
    }
    #[test]fn admission_lru_eviction_and_dirty_unchanged(){
        let reg=Registry::builtin_only();let mut w=owner(&reg,1);load(&mut w,&reg,k(0,0),0);
        // Each of these interior sparse sections has exactly ten known faces
        // (two solids joined to the neighboring boundary blocks or not).
        let mut d=Pipeline::new(1,Mode::Unit,lim(MAX_CACHE_BYTES)).unwrap();
        let keys=[k(-1,0),k(0,0),k(1,0)];
        let bytes:Vec<_>=keys.iter().map(|&key|size_of::<Cached>()+d.direct(&w,key).unwrap().quads.len()*size_of::<Quad>()).collect();
        let cap=9*size_of::<Slot>()+*bytes.iter().max().unwrap()*2;
        assert!(bytes.iter().sum::<usize>()>2*bytes.iter().max().unwrap());
        let mut p=Adaptive::new(1,Mode::Unit,lim(cap),Policy::TwoTouch).unwrap();
        for key in keys[..2].iter().copied(){same(&mut p,&mut d,&w,key);assert!(!p.slots[p.index(key)].cached.is_some());same(&mut p,&mut d,&w,key)}
        assert_eq!(p.memory().cached_sections,2);assert_eq!(p.stats.admissions,2);assert_eq!(p.stats.first_touch_bypasses,2);
        same(&mut p,&mut d,&w,keys[0]);assert_eq!(p.stats.hits,1);
        same(&mut p,&mut d,&w,keys[2]);same(&mut p,&mut d,&w,keys[2]);
        assert_eq!(p.stats.evictions,1);assert!(p.slots[p.index(keys[0])].cached.is_some());assert!(p.slots[p.index(keys[1])].cached.is_none());
        // Evicted signature needs two fresh successful requests.
        same(&mut p,&mut d,&w,keys[1]);assert!(p.slots[p.index(keys[1])].cached.is_none());
        same(&mut p,&mut d,&w,keys[1]);assert_eq!(p.stats.evictions,2);
        let e=w.entry(keys[1]).unwrap();let next=w.edit_line(e.stamp,ix(15,8,8),"minecraft:air").unwrap();
        same(&mut p,&mut d,&w,keys[1]);assert!(w.entry(keys[1]).unwrap().dirty);
        assert_eq!(w.entry(keys[1]).unwrap().stamp,next);assert!(!p.slots[p.index(keys[1])].cached.is_some());
        same(&mut p,&mut d,&w,keys[1]);assert!(p.slots[p.index(keys[1])].cached.is_some());
    }
    #[test]fn tiny_budget_oversize_and_invalid_no_stale(){
        let reg=Registry::new(&["native_demo:tile"]).unwrap();let mut w=owner(&reg,0);load(&mut w,&reg,k(0,0),0);
        let mut d=Pipeline::new(0,Mode::Greedy,lim(MAX_CACHE_BYTES)).unwrap();
        for cap in [0,size_of::<Slot>()-1,size_of::<Slot>(),size_of::<Slot>()+size_of::<Cached>()]{
            let mut p=Adaptive::new(0,Mode::Greedy,lim(cap),Policy::TwoTouch).unwrap();
            for _ in 0..3{same(&mut p,&mut d,&w,k(0,0))}
            assert_eq!(p.stats.admissions,0);assert_eq!(p.stats.builds,3);assert_eq!(p.memory().cached_sections,0);
            if cap<size_of::<Slot>(){assert_eq!(p.memory().slot_bytes,0);assert_eq!(p.stats.budget_bypasses,3)}
            assert!(p.stats.budget_bypasses>0);
        }
        let mut p=Adaptive::new(0,Mode::Greedy,lim(MAX_CACHE_BYTES),Policy::TwoTouch).unwrap();
        same(&mut p,&mut d,&w,k(0,0));same(&mut p,&mut d,&w,k(0,0));
        let e=w.entry(k(0,0)).unwrap();let e=w.edit_line(e.stamp,ix(1,1,1),"native_demo:tile").unwrap();
        assert!(matches!(p.get(&w,k(0,0)),Err(Error::Unsupported{state:256,..})));assert_eq!(p.memory().cached_sections,0);
        assert_eq!(p.stats.rejects,1);assert!(w.entry(k(0,0)).unwrap().dirty);assert_list(&p);
        let _=w.edit_line(e,ix(1,1,1),"minecraft:air").unwrap();
        same(&mut p,&mut d,&w,k(0,0));assert_eq!(p.memory().cached_sections,0);
        same(&mut p,&mut d,&w,k(0,0));assert_eq!(p.memory().cached_sections,1);
        let mut scratch=Adaptive::new(0,Mode::Unit,Limits{max_cache_bytes:0,max_scratch_quads:0},Policy::TwoTouch).unwrap();
        assert!(matches!(scratch.get(&w,k(0,0)),Err(Error::ScratchBudget)));
        assert_eq!(scratch.stats.builds,0);assert_eq!(scratch.stats.budget_bypasses,0);
    }
    #[test]fn owner_identity_reset_even_without_cached_entry(){
        let reg=Registry::builtin_only();let mut a=owner(&reg,0);load(&mut a,&reg,k(0,0),0);
        let mut b=owner(&reg,0);load(&mut b,&reg,k(0,0),7);
        let mut p=Adaptive::new(0,Mode::Unit,lim(MAX_CACHE_BYTES),Policy::TwoTouch).unwrap();
        let mut d=Pipeline::new(0,Mode::Unit,lim(MAX_CACHE_BYTES)).unwrap();
        for w in [&a,&b,&a,&b]{same(&mut p,&mut d,w,k(0,0));assert_eq!(p.memory().cached_sections,0)}
        same(&mut p,&mut d,&b,k(0,0));assert_eq!(p.memory().cached_sections,1);
        same(&mut p,&mut d,&a,k(0,0));assert_eq!(p.memory().cached_sections,0);
        let empty=owner(&reg,0);assert!(matches!(p.get(&empty,k(0,0)),Err(Error::Missing)));
        same(&mut p,&mut d,&a,k(0,0));assert_eq!(p.memory().cached_sections,0);
        assert_eq!(p.stats.admissions,1);assert_eq!(p.stats.invalidated,1);
    }
    #[test]fn moving_window_seams_random_lru_and_pin(){
        let reg=Registry::builtin_only();let mut w=owner(&reg,1);let mut rng=0x7b05bfa0d876u64;
        for policy in [Policy::Eager,Policy::TwoTouch]{
            let mut p=Adaptive::new(1,Mode::Unit,lim(128*1024),policy).unwrap();
            let mut d=Pipeline::new(1,Mode::Unit,lim(MAX_CACHE_BYTES)).unwrap();
            for c in [k(0,0),k(1,0),k(1,1),k(500,500),k(501,500),k(0,0)]{
                load(&mut w,&reg,c,7);
                for _ in 0..21{
                    rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let key=k(c.x+(rng%3)as i32-1,c.z+((rng>>8)%3)as i32-1);
                    same(&mut p,&mut d,&w,key);
                }
                let e=w.entry(c).unwrap();
                let e=w.edit_line(e.stamp,ix(15,8,8),"minecraft:air").unwrap();
                same(&mut p,&mut d,&w,c);same(&mut p,&mut d,&w,k(c.x+1,c.z));
                w.set_pinned(e,true).unwrap();same(&mut p,&mut d,&w,c);
                assert!(w.entry(c).unwrap().pinned);
                w.set_pinned(e,false).unwrap();
                let snap=w.snapshot(e).unwrap();w.acknowledge_saved(e,snap.bytes()).unwrap();
                let old=p.stats; // pin/save-only epoch retains same geometry
                same(&mut p,&mut d,&w,c);
                assert!(p.stats.invalidated>=old.invalidated);
            }
            assert!(p.stats.hits>0);assert!(p.stats.evictions>0);
        }
    }
}
