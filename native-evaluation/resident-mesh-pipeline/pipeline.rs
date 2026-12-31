//! Original resident typed-u16 mesh cache adapter. Uses existing exact
//! v1 opaque-cube mesh builder for its limited supported state subset.
//! No GPU, gameplay, texture, unknown-as-air or actual world renderer.
#[allow(dead_code)]#[path="../section-payload-owner/owner.rs"]pub mod owner;
#[allow(dead_code,unused_imports)]#[path="../section-world/world.rs"]pub(crate) mod world;
#[path="../typed-section-mesh/mesh.rs"]pub mod mesh;
use owner::{Owner,Key,Stamp};
use world::{Neighborhood,SectionView,StateId};
pub use mesh::Quad;
pub const MAX_UNIT_FACES:usize=4096*6;
pub const MAX_CACHE_BYTES:usize=32*1024*1024;
const CELLS:usize=4096;
const HALOS:[usize;4]=[0,1,4,5];
const DEFERRED_BYTES:usize=size_of::<[[u16;16];6]>();
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{
    Shape,Missing,Unsupported{state:u16,local:[i32;3]},ScratchBudget,CacheBudget,Invariant,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Mode{Unit,Greedy}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Limits{pub max_cache_bytes:usize,pub max_scratch_quads:usize}
/// Complete content/neighbor generation and revision identity. Presence
/// versus absence itself is part of signature; Y neighbors always unknown
/// in the current single-layer owner, not fabricated air.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Signature{pub center:Stamp,pub neighbors:[Option<Stamp>;6]}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Counts{pub hits:u64,pub misses:u64,pub rebuilds:u64,pub invalidated:u64,pub rejects:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Memory{
    pub cached_sections:usize,pub cached_quad_bytes:usize,pub cache_metadata_bytes:usize,
    pub cache_total_bytes:usize,pub peak_cache_bytes:usize,pub scratch_backing_bytes:usize,
    pub limits:Limits,
}
pub struct MeshRef<'a>{pub signature:Signature,pub quads:&'a [Quad],pub deferred:&'a [[u16;16];6]}
struct Cached{signature:Signature,quads:Box<[Quad]>,deferred:[[u16;16];6]}
fn classify(raw:u16,local:[i32;3])->Result<StateId,Error>{
    if !matches!(raw,0..=6|9..=11){return Err(Error::Unsupported{state:raw,local})}
    Ok(StateId::from_byte(raw as u8).expect("whitelisted v1 exact state code"))
}
fn occupied(raw:u16)->bool{raw>=3}
fn nh(key:Key,f:usize)->Option<Key>{
    match f{
        0=>Some(Key{x:key.x.checked_add(1)?,z:key.z}),
        1=>Some(Key{x:key.x.checked_sub(1)?,z:key.z}),
        4=>Some(Key{x:key.x,z:key.z.checked_add(1)?}),
        5=>Some(Key{x:key.x,z:key.z.checked_sub(1)?}),
        _=>None,
    }
}
fn signature<const S:bool>(owner:&Owner<S>,key:Key)->Option<Signature>{
    let e=owner.entry(key)?;
    Some(Signature{center:e.stamp,neighbors:std::array::from_fn(|f|nh(key,f).and_then(|k|owner.entry(k)).map(|e|e.stamp))})
}
fn axes(face:usize)->(usize,usize){match face/2{0=>(2,1),1=>(0,2),2=>(0,1),_=>unreachable!()}}
fn pos(face:usize,s:usize,u:usize,v:usize)->[usize;3]{let(a,b)=axes(face);let mut p=[0;3];p[face/2]=s;p[a]=u;p[b]=v;p}
fn idx(p:[usize;3])->usize{p[0]+16*p[2]+256*p[1]}
fn boundary(face:usize)->usize{if face%2==0{15}else{0}}
fn opposite(face:usize)->usize{15-boundary(face)}
/// Fixed, reusable v1 adapter buffers. Neighbor arrays contain only
/// relevant opposite-face samples; remaining positions are placeholders
/// NEVER read by the existing opaque mesh because the center face is empty
/// or interior. No unsupported relevant state is substituted.
struct Adapter{center:Box<[StateId;CELLS]>,halo:[Box<[StateId;CELLS]>;4]}
impl Adapter{
    fn new()->Self{let a=StateId::from_byte(0).unwrap();Self{center:Box::new([a;CELLS]),halo:std::array::from_fn(|_|Box::new([a;CELLS]))}}
    fn prepare<'a,const S:bool>(&'a mut self,owner:&Owner<S>,key:Key)->Result<(Neighborhood<'a>,usize),Error>{
        let view=owner.view(key).ok_or(Error::Missing)?;
        let raw=view.cells;let first=raw[0];let mut uniform=true;
        for(i,&r)in raw.iter().enumerate(){
            self.center[i]=classify(r,[(i%16)as i32,(i/256)as i32,((i/16)%16)as i32])?;uniform&=r==first;
        }
        let center=if uniform{SectionView::Uniform(self.center[0])}else{SectionView::Dense(&self.center)};
        let air=StateId::from_byte(0).unwrap();
        // Uniform empty center: all faces irrelevant, existing builder
        // returns empty before sampling neighbors. Preserve signatures
        // separately even if these view references are all absent here.
        if uniform&&!occupied(first){return Ok((Neighborhood{origin:view.origin,center,neighbors:[None;6]},0))}
        let mut neighbors=[None;6];let mut known=0usize;
        // Convert only required neighbor face cells. If all relevant face
        // states identical, use a face-local uniform representation; not
        // claiming neighbor interior is uniform. For nonuniform required
        // halo, pad unaccessed positions with air, never sampled by builder.
        for (f,pad) in HALOS.into_iter().zip(self.halo.iter_mut()){
            let Some(k)=nh(key,f)else{continue};
            let Some(n)=owner.view(k)else{continue};
            let mut first_val=None;let mut same=true;
            for v in 0..16{for u in 0..16{
                let cp=pos(f,boundary(f),u,v);
                let ni=idx(pos(f,opposite(f),u,v));
                if !occupied(raw[idx(cp)]){pad[ni]=air;continue}
                let mut local=cp.map(|x|x as i32);local[f/2]=if f%2==0{16}else{-1};
                let r=n.cells[ni];let value=classify(r,local)?;
                pad[ni]=value;
                if let Some(x)=first_val{same&=x==value}else{first_val=Some(value);}
                known+=usize::from(!occupied(r));
            }}
            neighbors[f]=Some(if same{SectionView::Uniform(first_val.unwrap_or(air))}else{SectionView::Dense(pad)});
        }
        // Internal known solid-air interface contributes one oriented own
        // face exactly once (the solid side). Scan positive axes only.
        if !uniform{
            for y in 0..16{for z in 0..16{for x in 0..16{
                let i=x+16*z+256*y;let a=occupied(raw[i]);
                if x<15{known+=usize::from(a!=occupied(raw[i+1]));}
                if z<15{known+=usize::from(a!=occupied(raw[i+16]));}
                if y<15{known+=usize::from(a!=occupied(raw[i+256]));}
            }}}
        }
        Ok((Neighborhood{origin:view.origin,center,neighbors},known))
    }
}
struct Scratch{adapter:Adapter,mesh:mesh::Mesh,max_quads:usize}
impl Scratch{
    fn new(max_quads:usize)->Self{
        Self{adapter:Adapter::new(),mesh:mesh::Mesh{quads:Vec::with_capacity(max_quads),deferred:[[0;16];6]},max_quads}
    }
    fn backing_bytes(&self)->usize{5*CELLS*size_of::<StateId>()+self.mesh.quads.capacity()*size_of::<Quad>()+DEFERRED_BYTES}
    fn build<const S:bool>(&mut self,owner:&Owner<S>,key:Key,mode:Mode)->Result<(),Error>{
        let (n,known)=self.adapter.prepare(owner,key)?;
        // Unit face count is exact; greedy cannot create more quads. A
        // conservative cap may reject greedy even when merged would fit.
        if known>self.max_quads{return Err(Error::ScratchBudget)}
        let cap=self.mesh.quads.capacity();
        mesh::build(&n,&mut self.mesh,mode==Mode::Greedy).map_err(|e|Error::Unsupported{state:u16::from(e.state),local:e.local})?;
        debug_assert_eq!(self.mesh.quads.capacity(),cap);
        debug_assert!(self.mesh.quads.len()<=known);
        if mode==Mode::Unit{debug_assert_eq!(self.mesh.quads.len(),known);}
        Ok(())
    }
}
/// Fixed ring of derived caches; budget includes exact slot metadata
/// backing plus boxed quad bytes. Scratch fixed separately. No data owner
/// modification or dirty ack; stale cache entries are derived and dropped.
pub struct Pipeline{
    side:i32,mode:Mode,limits:Limits,slots:Vec<Option<Cached>>,scratch:Scratch,
    metadata_bytes:usize,quad_bytes:usize,cached:usize,peak_cache:usize,last:Option<(u64,u64)>,counts:Counts,
}
impl Pipeline{
    pub fn new(radius:u8,mode:Mode,limits:Limits)->Result<Self,Error>{
        if radius>owner::residency::MAX_RADIUS{return Err(Error::Shape)}
        if limits.max_scratch_quads>MAX_UNIT_FACES||limits.max_cache_bytes>MAX_CACHE_BYTES{return Err(Error::CacheBudget)}
        let side=i32::from(radius)*2+1;let area=(side*side)as usize;
        let metadata=area*size_of::<Option<Cached>>();
        if metadata>limits.max_cache_bytes{return Err(Error::CacheBudget)}
        let slots:Vec<Option<Cached>>=(0..area).map(|_|None).collect();
        let metadata=slots.capacity()*size_of::<Option<Cached>>();
        if metadata>limits.max_cache_bytes{return Err(Error::CacheBudget)}
        Ok(Self{side,mode,limits,slots,scratch:Scratch::new(limits.max_scratch_quads),
            metadata_bytes:metadata,quad_bytes:0,cached:0,peak_cache:metadata,last:None,counts:Counts::default()})
    }
    fn index(&self,k:Key)->usize{(k.x.rem_euclid(self.side)*self.side+k.z.rem_euclid(self.side))as usize}
    pub fn counts(&self)->Counts{self.counts}
    pub fn memory(&self)->Memory{Memory{cached_sections:self.cached,cached_quad_bytes:self.quad_bytes,
        cache_metadata_bytes:self.metadata_bytes,cache_total_bytes:self.metadata_bytes+self.quad_bytes,
        peak_cache_bytes:self.peak_cache,scratch_backing_bytes:self.scratch.backing_bytes(),limits:self.limits}}
    fn discard(&mut self,i:usize){
        if let Some(c)=self.slots[i].take(){
            self.quad_bytes-=c.quads.len()*size_of::<Quad>();self.cached-=1;
            self.counts.invalidated=self.counts.invalidated.saturating_add(1);
        }
    }
    /// Prune every stale signature on owner epoch/window change. Pin/save
    /// epoch-only changes preserve entries if content signatures unchanged.
    /// Called before any public mesh request; no stale data returned.
    fn sync<const S:bool>(&mut self,owner:&Owner<S>)->Result<(),Error>{
        if let Some(c)=owner.center(){
            if owner.memory().resident_count!=self.slots.len(){return Err(Error::Shape)}
            let w=owner.entry(c).ok_or(Error::Invariant)?.stamp.window;
            let next=Some((w,owner.epoch()));
            if self.last!=next{
                for i in 0..self.slots.len(){
                    if let Some(old)=&self.slots[i]{
                        if signature(owner,old.signature.center.key)!=Some(old.signature){self.discard(i);}
                    }
                }
                self.last=next;
            }
        }else{
            if self.last.is_some(){for i in 0..self.slots.len(){self.discard(i)}self.last=None;}
        }
        Ok(())
    }
    /// Direct rebuild baseline, same adapter/preflight/bounds/geometry.
    /// Scratch reference is tied to both owner and pipeline lifetimes.
    pub fn direct<'a,const S:bool>(&'a mut self,owner:&'a Owner<S>,key:Key)->Result<MeshRef<'a>,Error>{
        self.sync(owner)?;let sig=signature(owner,key).ok_or(Error::Missing)?;
        self.scratch.build(owner,key,self.mode)?;
        Ok(MeshRef{signature:sig,quads:&self.scratch.mesh.quads,deferred:&self.scratch.mesh.deferred})
    }
    /// Cached exact mesh borrow, tied to immutable owner and cache lifetime
    /// so caller cannot mutate owner while holding it. Stale/unsupported/
    /// budget failures never return an old mesh. Cache-only derived data
    /// may be discarded, never payload edits or save state.
    pub fn get<'a,const S:bool>(&'a mut self,owner:&'a Owner<S>,key:Key)->Result<MeshRef<'a>,Error>{
        self.sync(owner)?;let sig=signature(owner,key).ok_or(Error::Missing)?;let i=self.index(key);
        if self.slots[i].as_ref().is_some_and(|c|c.signature==sig){
            self.counts.hits=self.counts.hits.saturating_add(1);
        }else{
            self.counts.misses=self.counts.misses.saturating_add(1);
            self.discard(i);
            if let Err(e)=self.scratch.build(owner,key,self.mode){self.counts.rejects=self.counts.rejects.saturating_add(1);return Err(e)}
            let bytes=self.scratch.mesh.quads.len()*size_of::<Quad>();
            if self.metadata_bytes+self.quad_bytes+bytes>self.limits.max_cache_bytes{
                self.counts.rejects=self.counts.rejects.saturating_add(1);return Err(Error::CacheBudget);
            }
            let quads:Box<[Quad]>=self.scratch.mesh.quads.as_slice().into();
            let deferred=self.scratch.mesh.deferred;
            self.slots[i]=Some(Cached{signature:sig,quads,deferred});
            self.quad_bytes+=bytes;self.cached+=1;self.peak_cache=self.peak_cache.max(self.metadata_bytes+self.quad_bytes);
            self.counts.rebuilds=self.counts.rebuilds.saturating_add(1);
        }
        let c=self.slots[i].as_ref().expect("checked cache entry");
        Ok(MeshRef{signature:c.signature,quads:&c.quads,deferred:&c.deferred})
    }
}
#[cfg(test)]mod tests{
    use super::*;use std::collections::{BTreeMap,BTreeSet};
    use owner::{Registry,Format,Limits as OwnerLimits,HOT_BYTES};use owner::codec::ColdSection;
    const DIRS:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
    fn k(x:i32,z:i32)->Key{Key{x,z}}
    fn ix(x:usize,y:usize,z:usize)->usize{x+16*z+256*y}
    fn olim(r:u8)->OwnerLimits{
        let side=usize::from(r)*2+1;let area=side*side;
        OwnerLimits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+owner::codec::MAX_BYTES.max(HOT_BYTES)}
    }
    fn plim()->Limits{Limits{max_cache_bytes:MAX_CACHE_BYTES,max_scratch_quads:MAX_UNIT_FACES}}
    fn load<const S:bool>(w:&mut Owner<S>,reg:&Registry,target:Key,data:&BTreeMap<Key,[u16;CELLS]>){
        let req=w.begin_move(target,Format::Mcc1).unwrap();let keys=w.incoming(req).unwrap().to_vec();
        let air=[0;CELLS];
        for key in keys{let a=data.get(&key).unwrap_or(&air);let origin=[key.x*16,0,key.z*16];
            let c=ColdSection::encode(reg,reg.fingerprint(),origin,a).unwrap();w.stage(req,key,c.bytes()).unwrap();}
        w.commit(req).unwrap();
    }
    fn supported(x:u16)->bool{matches!(x,0..=6|9..=11)}
    // Independent oracle directly samples actual resident u16 arrays, no
    // v1 adapter or existing mesh helper. Unit faces represented by
    // [face, plane x/y/z, exact state, role], deferred own masks.
    fn oracle<const S:bool>(w:&Owner<S>,key:Key)->Result<(BTreeSet<[u8;6]>,[[u16;16];6]),Error>{
        let v=w.view(key).ok_or(Error::Missing)?;let a=v.cells;
        for (i,&s) in a.iter().enumerate(){if !supported(s){return Err(Error::Unsupported{state:s,local:[(i%16)as i32,(i/256)as i32,((i/16)%16)as i32]})}}
        let mut out=BTreeSet::new();let mut deferred=[[0;16];6];
        let ns=[w.view(k(key.x+1,key.z)),w.view(k(key.x-1,key.z)),None,None,w.view(k(key.x,key.z+1)),w.view(k(key.x,key.z-1))];
        for y in 0..16{for z in 0..16{for x in 0..16{
            let raw=a[ix(x,y,z)];if raw<3{continue}
            let p=[x as i32,y as i32,z as i32];
            for (f,d) in DIRS.iter().enumerate(){
                let q=[p[0]+d[0],p[1]+d[1],p[2]+d[2]];
                let uv=match f{0|1=>[z,y],2|3=>[x,z],_=>[x,y]};
                let found=if q.iter().all(|&x|(0..16).contains(&x)){Some(a[ix(q[0]as usize,q[1]as usize,q[2]as usize)])}else{
                    ns[f].as_ref().map(|n|n.cells[ix(q[0].rem_euclid(16)as usize,q[1].rem_euclid(16)as usize,q[2].rem_euclid(16)as usize)])
                };
                match found{
                    None=>deferred[f][uv[1]]|=1<<uv[0],
                    Some(b)=>{
                        if !supported(b){return Err(Error::Unsupported{state:b,local:q})}
                        if b<3{
                            let plane=[p[0]+d[0].max(0),p[1]+d[1].max(0),p[2]+d[2].max(0)];
                            let r=if (9..=11).contains(&raw){if (raw-9)as usize==f/2{2}else{1}}else{0};
                            assert!(out.insert([f as u8,plane[0]as u8,plane[1]as u8,plane[2]as u8,raw as u8,r]));
                        }
                    }
                }
            }
        }}}
        Ok((out,deferred))
    }
    fn expanded(q:&[Quad])->BTreeSet<[u8;6]>{
        let mut out=BTreeSet::new();
        for q in q{
            let p=q.origin();let [w,h]=q.extents();let f=q.face();let(a,b)=match f{0|1=>(2,1),2|3=>(0,2),_=>(0,1)};
            assert!(w>0&&h>0);
            for y in 0..h{for x in 0..w{
                let mut o=p;o[a]+=x;o[b]+=y;
                assert!(out.insert([f,o[0],o[1],o[2],q.state(),q.role()]));
            }}
        }out
    }
    fn compare<const S:bool>(p:&mut Pipeline,w:&Owner<S>,key:Key,mode:Mode){
        let(e,d)=oracle(w,key).unwrap();
        let m=p.get(w,key).unwrap();
        assert_eq!(expanded(m.quads),e);assert_eq!(*m.deferred,d);
        if mode==Mode::Unit{assert_eq!(m.quads.len(),e.len())}
    }
    #[test]fn seam_edit_invalidates_and_unsupported_never_substituted(){
        let reg=Registry::new(&["native_demo:tile"]).unwrap();let mut w=Owner::<false>::new(&reg,1,0,olim(1)).unwrap();
        let mut data=BTreeMap::new();let mut c=[0;CELLS];c[ix(15,8,8)]=9;data.insert(k(0,0),c);
        load(&mut w,&reg,k(0,0),&data);
        let mut p=Pipeline::new(1,Mode::Unit,plim()).unwrap();
        compare(&mut p,&w,k(0,0),Mode::Unit);
        let first=p.counts();compare(&mut p,&w,k(0,0),Mode::Unit);assert_eq!(p.counts().hits,first.hits+1);
        let east=w.entry(k(1,0)).unwrap().stamp;
        let e=w.edit_line(east,ix(0,8,8),"minecraft:stone").unwrap();
        compare(&mut p,&w,k(0,0),Mode::Unit);assert_eq!(p.counts().rebuilds,first.rebuilds+1);
        // Irrelevant neighbor interior unsupported v2 extension: center
        // mesh is still valid, its neighboring section as center rejects.
        let e=w.edit_line(e,ix(4,4,4),"native_demo:tile").unwrap();
        compare(&mut p,&w,k(0,0),Mode::Unit);
        assert!(matches!(p.get(&w,k(1,0)),Err(Error::Unsupported{state:256,local:[4,4,4]})));
        let e=w.edit_line(e,ix(0,8,8),"native_demo:tile").unwrap();
        assert!(matches!(p.get(&w,k(0,0)),Err(Error::Unsupported{state:256,local:[16,8,8]})));
        assert!(w.entry(k(1,0)).unwrap().dirty);
        let _=w.edit_line(e,ix(0,8,8),"minecraft:air").unwrap();compare(&mut p,&w,k(0,0),Mode::Unit);
        assert!(w.entry(k(1,0)).unwrap().dirty); // mesh never acknowledges save
    }
    #[test]fn window_neighbor_absence_reentry_generation_and_instance(){
        let reg=Registry::builtin_only();let mut a=Owner::<true>::new(&reg,1,0,olim(1)).unwrap();
        let mut data=BTreeMap::new();let mut c=[0;CELLS];c[ix(15,8,8)]=3;data.insert(k(1,0),c);
        load(&mut a,&reg,k(0,0),&data);
        let mut p=Pipeline::new(1,Mode::Greedy,plim()).unwrap();
        compare(&mut p,&a,k(1,0),Mode::Greedy);
        let stamp=a.entry(k(1,0)).unwrap().stamp;
        {let m=p.get(&a,k(1,0)).unwrap();assert_eq!(m.deferred[0][8],1<<8);assert_eq!(m.signature.neighbors[0],None);}
        load(&mut a,&reg,k(1,0),&data);assert_eq!(a.entry(k(1,0)).unwrap().stamp,stamp);
        compare(&mut p,&a,k(1,0),Mode::Greedy);
        {let m=p.get(&a,k(1,0)).unwrap();assert_eq!(m.deferred[0][8],0);assert!(m.signature.neighbors[0].is_some());}
        load(&mut a,&reg,k(0,0),&data);compare(&mut p,&a,k(1,0),Mode::Greedy);
        assert_eq!(p.get(&a,k(1,0)).unwrap().deferred[0][8],1<<8);
        // New instance with same center and all-air data cannot reuse old
        // cache even if numeric generation/revision coincidentally equal.
        let mut b=Owner::<true>::new(&reg,1,0,olim(1)).unwrap();
        load(&mut b,&reg,k(0,0),&BTreeMap::new());compare(&mut p,&b,k(1,0),Mode::Greedy);
        assert!(p.get(&b,k(1,0)).unwrap().quads.is_empty());
    }
    #[test]fn cap_failures_keep_owner_and_no_stale_output(){
        let reg=Registry::builtin_only();let mut w=Owner::<false>::new(&reg,0,0,olim(0)).unwrap();
        let mut data=BTreeMap::new();let mut c=[0;CELLS];c[ix(7,8,9)]=3;data.insert(k(0,0),c);load(&mut w,&reg,k(0,0),&data);
        let e=w.entry(k(0,0)).unwrap();let m=w.memory();
        let mut scratch=Pipeline::new(0,Mode::Unit,Limits{max_cache_bytes:MAX_CACHE_BYTES,max_scratch_quads:5}).unwrap();
        assert!(matches!(scratch.get(&w,k(0,0)),Err(Error::ScratchBudget)));
        let baseline=Pipeline::new(0,Mode::Unit,plim()).unwrap().memory().cache_metadata_bytes;
        let mut cache=Pipeline::new(0,Mode::Unit,Limits{max_cache_bytes:baseline,max_scratch_quads:MAX_UNIT_FACES}).unwrap();
        assert!(matches!(cache.get(&w,k(0,0)),Err(Error::CacheBudget)));
        assert_eq!(cache.direct(&w,k(0,0)).unwrap().quads.len(),6);assert_eq!(w.entry(k(0,0)).unwrap(),e);assert_eq!(w.memory(),m);
        assert_eq!(cache.memory().cached_sections,0);
        let mut p=Pipeline::new(0,Mode::Unit,plim()).unwrap();p.get(&w,k(0,0)).unwrap();
        let s=w.entry(k(0,0)).unwrap().stamp;w.edit_line(s,ix(1,1,1),"minecraft:water\tlevel=0").unwrap();
        assert!(matches!(p.get(&w,k(0,0)),Err(Error::Unsupported{state:72,..})));assert_eq!(p.memory().cached_sections,0);
        assert!(w.entry(k(0,0)).unwrap().dirty);
    }
    #[test]fn randomized_direct_cache_raw_oracle_and_deferred(){
        let reg=Registry::builtin_only();let mut w=Owner::<false>::new(&reg,1,0,olim(1)).unwrap();
        let ids=[0,1,2,3,4,5,6,9,10,11];let mut rng=0xf8c1de63a91u64;let mut data=BTreeMap::new();
        for x in -3..=3{for z in -3..=3{
            let mut a=[0;CELLS];
            if (x+z)%3==0{
                for q in &mut a{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;*q=ids[(rng%10)as usize];}
            }else{for i in [0,15,255,256,2048,4095]{a[i]=3}}
            data.insert(k(x,z),a);
        }}
        let mut p=Pipeline::new(1,Mode::Unit,plim()).unwrap();let mut g=Pipeline::new(1,Mode::Greedy,plim()).unwrap();
        for c in [k(0,0),k(1,0),k(1,1),k(0,1),k(-1,0),k(-1,-1),k(0,0)]{
            load(&mut w,&reg,c,&data);
            for x in c.x-1..=c.x+1{for z in c.z-1..=c.z+1{let key=k(x,z);
                compare(&mut p,&w,key,Mode::Unit);compare(&mut g,&w,key,Mode::Greedy);
                let (a,b)={let m=p.get(&w,key).unwrap();(m.quads.to_vec(),*m.deferred)};
                let d=p.direct(&w,key).unwrap();assert_eq!(d.quads,&a);assert_eq!(*d.deferred,b);
            }}
            assert!(p.memory().cache_total_bytes<=p.memory().limits.max_cache_bytes);
            assert!(g.memory().cache_total_bytes<=g.memory().limits.max_cache_bytes);
        }
    }
}

/// Optional bounded admission/LRU policy sharing exact original mesh builder.
#[path="adaptive.rs"]pub mod adaptive;
