use std::collections::{HashMap,HashSet};
use std::hash::{DefaultHasher,BuildHasherDefault};
use std::cell::Cell;
type FxHashMap<K,V>=HashMap<K,V,BuildHasherDefault<DefaultHasher>>;
type FxHashSet<K>=HashSet<K,BuildHasherDefault<DefaultHasher>>;
type Key=(i32,i32);
type Proto=();
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Sections(u32);
impl Sections{fn iter(self)->impl Iterator<Item=u32>{(0..32).filter(move|i|self.0&(1<<*i)!=0)}}
struct Chunk{dynamic_pending:bool}
struct Dirty(FxHashMap<Key,Sections>);
impl Dirty{fn columns(&self)->impl Iterator<Item=(Key,Sections)>+'_ {self.0.iter().map(|(k,v)|(*k,*v))} fn take_column(&mut self,x:i32,z:i32){self.0.remove(&(x,z));}}
struct World{chunks:FxHashMap<Key,Chunk>,dirty_light:FxHashSet<Key>,dirty_sections:Dirty}
struct Len(usize);impl Len{fn len(&self)->usize{self.0}}
struct Lights{items:FxHashMap<Key,u64>,checks:Cell<usize>}
impl Lights{fn len(&self)->usize{self.items.len()}fn contains_key(&self,k:&Key)->bool{if cfg!(probe_counts){self.checks.set(self.checks.get()+1);}self.items.contains_key(k)}}
struct Lit{items:FxHashSet<Key>,checks:Cell<usize>}
impl Lit{fn contains(&self,k:&Key)->bool{if cfg!(probe_counts){self.checks.set(self.checks.get()+1);}self.items.contains(k)}}
struct Sched{workers:usize,lighting:Lights,meshing:Len,upload_backlog:usize,waiting:FxHashSet<(i32,i32,i32)>,lit:Lit,
 decorated:FxHashSet<Key>,protos:FxHashMap<Key,Option<Proto>>,center:Key,dist:Cell<usize>,lr:Cell<usize>}
struct Clock;impl Clock{fn lap(&mut self,_:&str){}}
struct Scratch{light:Vec<(i64,i32,i32)>,gone:Vec<Key>,candidates:Vec<(i64,i32,i32,Sections)>,columns:Vec<(Key,Sections)>}
#[derive(Copy,Clone)] struct Policy{center:Key}
impl Policy{fn in_view(&self,x:i32,z:i32)->bool{(x-self.center.0).abs().max((z-self.center.1).abs())<=128}}
impl Sched{
 fn ranges(&self)->Policy{Policy{center:self.center}}
 fn distance(&self,x:i32,z:i32)->i64{if cfg!(probe_counts){self.dist.set(self.dist.get()+1);}let a=i64::from(x-self.center.0);let b=i64::from(z-self.center.1);a*a+b*b}
 fn light_region_ready(&self,world:&World,x:i32,z:i32)->bool{if cfg!(probe_counts){self.lr.set(self.lr.get()+1);}light_region_ready(world,|x,z|self.ranges().in_view(x,z),&self.decorated,&self.protos,x,z)}
 fn pass(&mut self,world:&mut World,s:&mut Scratch){
    let mut hz_laps=Clock; let mut light=std::mem::take(&mut s.light);let mut gone=std::mem::take(&mut s.gone);let mut candidates=std::mem::take(&mut s.candidates);let mut columns=std::mem::take(&mut s.columns);
    light.clear();gone.clear();candidates.clear();columns.clear();
// INSERT_LIGHT
// INSERT_MESH
    s.light=light;s.gone=gone;s.candidates=candidates;s.columns=columns;
 }
}
