//! Original metadata-only camera residency planner for one section layer.
//! Same square window and exact ordered delta; full scan vs disjoint strips.
//! No disk/world payload/cache durability or implicit discard. Explicit
//! caller acknowledgements and generation/revision guards only.
use std::sync::atomic::{AtomicU64,Ordering};
static NEXT_WINDOW_ID:AtomicU64=AtomicU64::new(1);
pub const MAX_RADIUS:u8=31;
const ADAPTIVE_MIN_RADIUS:u8=16;
pub const MAX_COORD:i32=1_875_000; // section indices matching +/-30,000,000 aligned block origins
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]pub struct Key{pub x:i32,pub z:i32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Radius,Coordinate,Dirty,Pin,Missing,Stale,Incomplete,Exhausted}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Stamp{pub window:u64,pub key:Key,pub generation:u64,pub revision:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Entry{pub stamp:Stamp,pub dirty:bool,pub pinned:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct LoadAck{pub window:u64,pub request:u64,pub key:Key}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Rect{x0:i32,x1:i32,z0:i32,z1:i32}
impl Rect{
    fn around(c:Key,r:u8)->Result<Self,Error>{
        // Validate center before arithmetic; bounded +/-1,875,000 plus <=31
        // cannot overflow. Require full window within supported section indices.
        if !(-MAX_COORD..=MAX_COORD).contains(&c.x)||!(-MAX_COORD..=MAX_COORD).contains(&c.z){return Err(Error::Coordinate)}
        let r=i32::from(r);let a=Self{x0:c.x-r,x1:c.x+r,z0:c.z-r,z1:c.z+r};
        if [a.x0,a.x1,a.z0,a.z1].into_iter().any(|v|!(-MAX_COORD..=MAX_COORD).contains(&v)){return Err(Error::Coordinate)}Ok(a)
    }
    fn contains(self,k:Key)->bool{(self.x0..=self.x1).contains(&k.x)&&(self.z0..=self.z1).contains(&k.z)}
    fn inter(self,b:Self)->Option<Self>{
        let a=Self{x0:self.x0.max(b.x0),x1:self.x1.min(b.x1),z0:self.z0.max(b.z0),z1:self.z1.min(b.z1)};
        (a.x0<=a.x1&&a.z0<=a.z1).then_some(a)
    }
    fn area(self)->usize{((self.x1-self.x0+1)*(self.z1-self.z0+1))as usize}
}
fn append(out:&mut Vec<Key>,x0:i32,x1:i32,z0:i32,z1:i32){
    for x in x0..=x1{for z in z0..=z1{out.push(Key{x,z})}}
}
/// Exact ordered rect delta a\b. Incremental strips disjoint and lex x,z;
/// if the z overlap spans all of a, skip even the middle x iteration.
fn delta<const STRIPS:bool>(a:Rect,b:Option<Rect>)->(Vec<Key>,usize){
    let overlap=b.and_then(|b|a.inter(b));let expected=a.area()-overlap.map(Rect::area).unwrap_or(0);
    if expected==0{return (Vec::new(),0)}
    let mut out=Vec::with_capacity(expected);
    if !STRIPS{
        for x in a.x0..=a.x1{for z in a.z0..=a.z1{
            let k=Key{x,z};if !b.is_some_and(|b|b.contains(k)){out.push(k)}
        }}
        return(out,a.area())
    }
    if let Some(i)=overlap{
        append(&mut out,a.x0,i.x0-1,a.z0,a.z1);
        if a.z0<i.z0||i.z1<a.z1{
            for x in i.x0..=i.x1{
                append(&mut out,x,x,a.z0,i.z0-1);
                append(&mut out,x,x,i.z1+1,a.z1);
            }
        }
        append(&mut out,i.x1+1,a.x1,a.z0,a.z1);
    }else{append(&mut out,a.x0,a.x1,a.z0,a.z1);}
    assert_eq!(out.len(),expected);(out,expected)
}
/// Private plan state binds request to exact center and metadata epoch.
/// Acks are caller declarations, not proof of loaded bytes or durability.
pub struct Plan{window:u64,request:u64,epoch:u64,from:Option<Key>,to:Key,enter:Vec<Key>,leave:Vec<Key>,examined:usize}
impl Plan{
    pub fn window(&self)->u64{self.window}
    pub fn request(&self)->u64{self.request}
    pub fn from(&self)->Option<Key>{self.from}
    pub fn to(&self)->Key{self.to}
    pub fn enter(&self)->&[Key]{&self.enter}
    pub fn leave(&self)->&[Key]{&self.leave}
    pub fn examined(&self)->usize{self.examined}
    pub fn capacity_bytes(&self)->usize{(self.enter.capacity()+self.leave.capacity())*std::mem::size_of::<Key>()}
}
/// Fixed square slots. Any consecutive side-wide coordinate range has
/// unique Euclidean modular index; overlap retains the same physical slot.
/// One Y layer; payload ownership intentionally outside this planner.
pub struct Window<const STRIPS:bool>{
    id:u64,radius:u8,side:i32,layer:i32,center:Option<Key>,slots:Vec<Option<Entry>>,
    epoch:u64,next_request:u64,next_generation:u64,
}
impl<const STRIPS:bool> Window<STRIPS>{
    pub fn new(radius:u8,layer:i32)->Result<Self,Error>{
        if radius>MAX_RADIUS{return Err(Error::Radius)}
        if !(-MAX_COORD..=MAX_COORD).contains(&layer){return Err(Error::Coordinate)}
        let side=i32::from(radius)*2+1;
        let id=NEXT_WINDOW_ID.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|x|x.checked_add(1)).map_err(|_|Error::Exhausted)?;
        Ok(Self{id,radius,side,layer,center:None,slots:vec![None;(side*side)as usize],epoch:0,next_request:0,next_generation:0})
    }
    pub fn center(&self)->Option<Key>{self.center}
    pub fn layer(&self)->i32{self.layer}
    pub fn epoch(&self)->u64{self.epoch}
    pub fn capacity_bytes(&self)->usize{std::mem::size_of::<Self>()+self.slots.capacity()*std::mem::size_of::<Option<Entry>>()}
    fn idx(&self,k:Key)->usize{(k.x.rem_euclid(self.side)*self.side+k.z.rem_euclid(self.side))as usize}
    pub fn entry(&self,k:Key)->Option<Entry>{self.slots[self.idx(k)].filter(|e|e.stamp.key==k)}
    fn current(&self,s:Stamp)->Result<(usize,Entry),Error>{
        if s.window!=self.id{return Err(Error::Stale)}
        let i=self.idx(s.key);let e=self.slots[i].filter(|e|e.stamp.key==s.key).ok_or(Error::Missing)?;
        if e.stamp!=s{return Err(Error::Stale)}Ok((i,e))
    }
    fn bump(&self)->Result<u64,Error>{self.epoch.checked_add(1).ok_or(Error::Exhausted)}
    /// Each successful prepare supersedes prior request (even same center).
    /// Failing prepare changes no metadata/epoch/id. Dirty or pinned leaves
    /// reject; caller must explicitly save/unpin then prepare again.
    pub fn prepare(&mut self,to:Key)->Result<Plan,Error>{self.prepare_impl::<STRIPS>(to)}
    #[inline(never)]
    fn prepare_impl<const USE_STRIPS:bool>(&mut self,to:Key)->Result<Plan,Error>{
        // Already validated resident center; preserve request supersession
        // semantics without rebuilding/overlap-testing an identical square.
        if self.center==Some(to){
            let next=self.next_request.checked_add(1).ok_or(Error::Exhausted)?;
            self.next_request=next;return Ok(Plan{window:self.id,request:next,epoch:self.epoch,
                from:self.center,to,enter:Vec::new(),leave:Vec::new(),examined:0});
        }
        let target=Rect::around(to,self.radius)?;
        let from=self.center.map(|c|Rect::around(c,self.radius).expect("validated current rect"));
        let (leave,l)=from.map(|r|delta::<USE_STRIPS>(r,Some(target))).unwrap_or_default();
        let (enter,e)=delta::<USE_STRIPS>(target,from);
        for &k in &leave{
            let v=self.entry(k).expect("resident rectangle invariant");
            if v.dirty{return Err(Error::Dirty)}if v.pinned{return Err(Error::Pin)}
        }
        let next=self.next_request.checked_add(1).ok_or(Error::Exhausted)?;
        self.next_generation.checked_add(enter.len()as u64).ok_or(Error::Exhausted)?;
        if self.center!=Some(to){self.bump()?;}
        self.next_request=next;
        Ok(Plan{window:self.id,request:next,epoch:self.epoch,from:self.center,to,enter,leave,examined:l+e})
    }
    /// All incoming load acknowledgements must match exact ordered keys
    /// and current request, and any metadata mutation invalidates plan epoch.
    /// No bytes loaded or evicted here. Physical data ownership, save/write
    /// barriers and I/O durability must be supplied by future integration.
    pub fn commit(&mut self,p:Plan,acks:&[LoadAck])->Result<(),Error>{
        if p.window!=self.id||p.request!=self.next_request||p.epoch!=self.epoch||p.from!=self.center{return Err(Error::Stale)}
        if acks.len()!=p.enter.len()||acks.iter().zip(&p.enter).any(|(a,k)|a.window!=p.window||a.request!=p.request||a.key!=*k){return Err(Error::Incomplete)}
        if p.from==Some(p.to){return Ok(())}
        let epoch=self.bump()?;
        let generation=self.next_generation.checked_add(p.enter.len()as u64).ok_or(Error::Exhausted)?;
        let target=Rect::around(p.to,self.radius)?;
        for &k in &p.leave{
            let e=self.entry(k).ok_or(Error::Stale)?;
            if e.dirty{return Err(Error::Dirty)}if e.pinned{return Err(Error::Pin)}
        }
        for &k in &p.enter{
            if self.slots[self.idx(k)].is_some_and(|e|target.contains(e.stamp.key)){return Err(Error::Stale)}
        }
        // All fallible checks complete; old/outside slots cleared first.
        for k in p.leave{let i=self.idx(k);self.slots[i]=None;}
        let mut g=self.next_generation;
        for k in p.enter{g+=1;let i=self.idx(k);self.slots[i]=Some(Entry{stamp:Stamp{window:self.id,key:k,generation:g,revision:0},dirty:false,pinned:false});}
        debug_assert_eq!(g,generation);
        self.next_generation=generation;self.center=Some(p.to);self.epoch=epoch;Ok(())
    }
    /// Explicit semantic edit marker. Exact current stamp required. No-op
    /// determination belongs to actual caller/stored section byte mutation.
    pub fn mark_dirty(&mut self,s:Stamp)->Result<Stamp,Error>{
        let (i,mut e)=self.current(s)?;
        e.stamp.revision=e.stamp.revision.checked_add(1).ok_or(Error::Exhausted)?;
        let epoch=self.bump()?;e.dirty=true;self.slots[i]=Some(e);self.epoch=epoch;Ok(e.stamp)
    }
    /// Exact revision acknowledgment only; old revisions cannot clear dirty
    /// state. Caller must ensure data is saved (this is not a durable API).
    pub fn acknowledge_saved(&mut self,s:Stamp)->Result<(),Error>{
        let(i,mut e)=self.current(s)?;if !e.dirty{return Ok(())}
        let epoch=self.bump()?;e.dirty=false;self.slots[i]=Some(e);self.epoch=epoch;Ok(())
    }
    pub fn set_pinned(&mut self,s:Stamp,pinned:bool)->Result<(),Error>{
        let(i,mut e)=self.current(s)?;if e.pinned==pinned{return Ok(())}
        let epoch=self.bump()?;e.pinned=pinned;self.slots[i]=Some(e);self.epoch=epoch;Ok(())
    }
}
impl Window<false>{
    /// Conservative measured geometry gate, no added state or capacity.
    /// abs_diff is defined even for i32 extremes; invalid centers still go
    /// through the same validating baseline. Overlap uses exact integers.
    fn adaptive_gate(&self,to:Key)->bool{
        if self.radius<ADAPTIVE_MIN_RADIUS{return false}
        let Some(from)=self.center else{return false};
        if from==to{return false}
        let side=self.side as u32;let dx=from.x.abs_diff(to.x);let dz=from.z.abs_diff(to.z);
        if dx>=side||dz>=side{return false}
        (side-dx)*(side-dz)*4>=side*side*3
    }
    pub fn prepare_adaptive(&mut self,to:Key)->Result<Plan,Error>{
        if self.adaptive_gate(to){self.prepare_impl::<true>(to)}else{self.prepare(to)}
    }
}
#[cfg(test)]mod tests{
    use super::*;use std::collections::BTreeSet;
    fn k(x:i32,z:i32)->Key{Key{x,z}}
    fn keys(c:Key,r:u8)->BTreeSet<Key>{
        let mut s=BTreeSet::new();let r=i32::from(r);for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{s.insert(k(x,z));}}s
    }
    fn ack(p:&Plan)->Vec<LoadAck>{p.enter().iter().map(|&key|LoadAck{window:p.window(),request:p.request(),key}).collect()}
    fn move_to<const S:bool>(w:&mut Window<S>,c:Key){let p=w.prepare(c).unwrap();let a=ack(&p);w.commit(p,&a).unwrap();}
    #[test]fn random_exact_delta_and_preserved_generations(){
        let mut rng=0x1aa12f876345d3u64;
        for r in [0,1,2,7,16,31]{
            let(mut a,mut b)=(Window::<false>::new(r,-1).unwrap(),Window::<true>::new(r,-1).unwrap());
            let mut prior=BTreeSet::new();let mut c=k(-7,11);
            for t in 0..300{
                rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
                c=if t%15==0{k((rng%200)as i32-100,((rng>>16)%200)as i32-100)}
                  else{k(c.x+(rng%3)as i32-1,c.z+((rng>>9)%3)as i32-1)};
                let target=keys(c,r);
                let expected_enter=target.difference(&prior).copied().collect::<Vec<_>>();
                let expected_leave=prior.difference(&target).copied().collect::<Vec<_>>();
                let keep=prior.intersection(&target).map(|&k|(k,b.entry(k))).collect::<Vec<_>>();
                let p=a.prepare(c).unwrap();let q=b.prepare(c).unwrap();
                assert_eq!(p.enter(),expected_enter);assert_eq!(p.leave(),expected_leave);assert_eq!(q.enter(),p.enter());assert_eq!(q.leave(),p.leave());
                let x=ack(&p);let y=ack(&q);a.commit(p,&x).unwrap();b.commit(q,&y).unwrap();
                for k in &target{let mut x=a.entry(*k).unwrap();let y=b.entry(*k).unwrap();x.stamp.window=y.stamp.window;assert_eq!(x,y);}
                for(k,e)in keep{assert_eq!(b.entry(k),e);}
                for k in expected_leave{assert_eq!(b.entry(k),None);}
                prior=target;
            }
        }
    }
    #[test]fn dirty_pin_stale_plan_and_reload(){
        let mut w=Window::<true>::new(1,0).unwrap();move_to(&mut w,k(0,0));let old=w.entry(k(-1,0)).unwrap().stamp;
        let p=w.prepare(k(1,0)).unwrap();let ack0=ack(&p);let cur=w.mark_dirty(old).unwrap();
        assert_eq!(w.commit(p,&ack0),Err(Error::Stale));assert_eq!(w.center(),Some(k(0,0)));
        assert!(matches!(w.prepare(k(1,0)),Err(Error::Dirty)));assert_eq!(w.acknowledge_saved(old),Err(Error::Stale));
        w.acknowledge_saved(cur).unwrap();w.set_pinned(cur,true).unwrap();assert!(matches!(w.prepare(k(1,0)),Err(Error::Pin)));
        w.set_pinned(cur,false).unwrap();let p=w.prepare(k(1,0)).unwrap();let ack0=ack(&p);let q=w.prepare(k(1,0)).unwrap();
        assert_eq!(w.commit(p,&ack0),Err(Error::Stale));let mut x=ack(&q);x[0].request-=1;assert_eq!(w.commit(q,&x),Err(Error::Incomplete));
        move_to(&mut w,k(1,0));assert_eq!(w.entry(k(-1,0)),None);move_to(&mut w,k(0,0));
        let new=w.entry(k(-1,0)).unwrap().stamp;assert_ne!(cur.generation,new.generation);assert_eq!(w.mark_dirty(cur),Err(Error::Stale));
    }
    #[test]fn overlap_dirty_pinned_and_incomplete_commit(){
        let mut w=Window::<true>::new(2,0).unwrap();move_to(&mut w,k(0,0));
        let s=w.entry(k(0,0)).unwrap().stamp;let s=w.mark_dirty(s).unwrap();w.set_pinned(s,true).unwrap();
        let before=w.entry(s.key);let epoch=w.epoch();let p=w.prepare(k(1,0)).unwrap();let mut a=ack(&p);a[0]=a[1];
        assert_eq!(w.commit(p,&a),Err(Error::Incomplete));assert_eq!(w.epoch(),epoch);assert_eq!(w.center(),Some(k(0,0)));assert_eq!(w.entry(s.key),before);
        move_to(&mut w,k(1,0));assert_eq!(w.entry(s.key),before);
        assert!(matches!(w.prepare(k(3,0)),Err(Error::Dirty)));
        w.acknowledge_saved(s).unwrap();assert!(matches!(w.prepare(k(3,0)),Err(Error::Pin)));
        w.set_pinned(s,false).unwrap();move_to(&mut w,k(3,0));assert_eq!(w.entry(s.key),None);
    }
    #[test]fn cross_window_plans_stamps_acks_rejected(){
        let(mut a,mut b)=(Window::<true>::new(0,0).unwrap(),Window::<true>::new(1,0).unwrap());
        let p=a.prepare(k(0,0)).unwrap();let q=b.prepare(k(0,0)).unwrap();let x=ack(&p);
        assert_eq!(b.commit(p,&x),Err(Error::Stale));assert_eq!(b.center(),None);
        let mut y=ack(&q);y[0].window=x[0].window;assert_eq!(b.commit(q,&y),Err(Error::Incomplete));
        move_to(&mut a,k(0,0));move_to(&mut b,k(0,0));
        let stamp=a.entry(k(0,0)).unwrap().stamp;assert_eq!(b.mark_dirty(stamp),Err(Error::Stale));
        assert_eq!(b.set_pinned(stamp,true),Err(Error::Stale));
    }
    #[test]fn adaptive_policy_mixed_and_threshold_exact(){
        for r in [0,2,7,15,16,31]{
            let mut a=Window::<false>::new(r,-3).unwrap();let mut b=Window::<false>::new(r,-3).unwrap();
            let mut rng=0x23852fc0876u64;let mut c=k(0,0);
            for t in 0..1000{
                rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
                c=match t%9{0=>c,1=>k(-1000,1000),2=>k(1000,-1000),3=>k(c.x+1,c.z),4=>k(c.x-1,c.z+1),
                           5=>k(c.x+i32::from(r)/2,c.z),6=>k(c.x-i32::from(r),c.z),_=>k(c.x+(rng%3)as i32-1,c.z+((rng>>16)%3)as i32-1)};
                let gate=b.adaptive_gate(c);let p=a.prepare(c).unwrap();let q=b.prepare_adaptive(c).unwrap();
                assert_eq!(p.enter(),q.enter());assert_eq!(p.leave(),q.leave());
                let v=q.enter().len()+q.leave().len();assert_eq!(q.examined(),if gate{v}else{p.examined()});
                assert_eq!(p.capacity_bytes(),q.capacity_bytes());let x=ack(&p);let y=ack(&q);a.commit(p,&x).unwrap();b.commit(q,&y).unwrap();
                assert_eq!(a.capacity_bytes(),b.capacity_bytes());
                for key in keys(c,r){
                    let mut x=a.entry(key).unwrap();let y=b.entry(key).unwrap();x.stamp.window=y.stamp.window;assert_eq!(x,y);
                }
            }
        }
        let mut w=Window::<false>::new(31,0).unwrap();move_to(&mut w,k(0,0));
        assert!(w.adaptive_gate(k(15,0)));assert!(!w.adaptive_gate(k(16,0)));
        assert!(matches!(w.prepare_adaptive(k(i32::MIN,i32::MAX)),Err(Error::Coordinate)));
    }
    #[test]fn boundaries_and_counter_exhaustion_atomic(){
        assert!(matches!(Window::<true>::new(32,0),Err(Error::Radius)));assert!(matches!(Window::<true>::new(1,i32::MAX),Err(Error::Coordinate)));
        let mut w=Window::<true>::new(31,-MAX_COORD).unwrap();
        assert!(matches!(w.prepare(k(MAX_COORD,0)),Err(Error::Coordinate)));assert!(matches!(w.prepare(k(i32::MIN,i32::MAX)),Err(Error::Coordinate)));
        move_to(&mut w,k(MAX_COORD-31,-MAX_COORD+31));assert!(w.entry(k(MAX_COORD,-MAX_COORD)).is_some());
        w.next_request=u64::MAX;let e=w.epoch();assert!(matches!(w.prepare(k(0,0)),Err(Error::Exhausted)));assert_eq!(w.epoch(),e);
        w.next_request=0;w.next_generation=u64::MAX;assert!(matches!(w.prepare(k(0,0)),Err(Error::Exhausted)));assert_eq!(w.epoch(),e);
        let s=w.entry(k(MAX_COORD,-MAX_COORD)).unwrap().stamp;w.epoch=u64::MAX;
        assert_eq!(w.mark_dirty(s),Err(Error::Exhausted));assert!(!w.entry(s.key).unwrap().dirty);
    }
}
