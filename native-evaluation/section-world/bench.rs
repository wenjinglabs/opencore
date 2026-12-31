// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code,unused_imports)] #[path="world.rs"] mod world;
use world::*;
use std::{hint::black_box,time::Instant};
#[repr(C)] struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn id(x:u8)->StateId{StateId::from_byte(x).unwrap()}
fn rng(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}

const SECTIONS:usize=512;
type Cells=[StateId;SECTION_CELLS];
struct RefSlot{origin:Origin,cells:Box<Cells>}
struct DenseReference{slots:Vec<RefSlot>}
impl DenseReference{
    fn new()->Self{Self{slots:Vec::with_capacity(SECTIONS)}}
    fn insert(&mut self,o:Origin,v:StateId){assert!(self.slots.last().is_none_or(|s|s.origin<o));self.slots.push(RefSlot{origin:o,cells:Box::new([v;SECTION_CELLS])});}
    #[inline] fn lookup(&self,o:Origin)->Result<usize,usize>{self.slots.binary_search_by_key(&o,|s|s.origin)}
    #[inline] fn get(&self,p:[i32;3])->Option<StateId>{let(o,i)=locate(p).unwrap();self.lookup(o).ok().map(|at|self.slots[at].cells[i])}
    #[inline] fn set(&mut self,p:[i32;3],v:StateId)->bool{
        let(o,i)=locate(p).unwrap();let at=self.lookup(o).unwrap();
        let old=&mut self.slots[at].cells[i];if *old==v{return false}*old=v;true
    }
}
trait Store {
    fn new()->Self;
    fn insert(&mut self,o:Origin,v:StateId);
    fn get(&self,p:[i32;3])->Option<StateId>;
    fn set(&mut self,p:[i32;3],v:StateId)->bool;
    fn memory(&self)->(usize,usize,usize,usize);
}
impl Store for DenseReference{
    fn new()->Self{Self::new()}
    fn insert(&mut self,o:Origin,v:StateId){self.insert(o,v)}
    #[inline] fn get(&self,p:[i32;3])->Option<StateId>{self.get(p)}
    #[inline] fn set(&mut self,p:[i32;3],v:StateId)->bool{self.set(p,v)}
    fn memory(&self)->(usize,usize,usize,usize){
        let data=self.slots.len()*SECTION_CELLS;let metadata=self.slots.capacity()*size_of::<RefSlot>();
        (data,metadata,data,data+metadata)
    }
}
impl Store for SparseWorld{
    fn new()->Self{SparseWorld::new(SECTIONS).unwrap()}
    fn insert(&mut self,o:Origin,v:StateId){self.insert_uniform(o,v).unwrap()}
    #[inline] fn get(&self,p:[i32;3])->Option<StateId>{self.get(p).unwrap()}
    #[inline] fn set(&mut self,p:[i32;3],v:StateId)->bool{self.set(p,v).unwrap()}
    fn memory(&self)->(usize,usize,usize,usize){
        let m=self.memory();(m.payload_bytes,m.metadata_capacity_bytes,m.peak_payload_bytes,m.peak_resident_backing_bytes)
    }
}
fn origins()->Vec<Origin>{
    let mut out=Vec::new();for x in -16..16{for z in -8..8{out.push([x*16,0,z*16]);}}
    out
}
fn setup<S:Store>(o:&[Origin])->S{
    let mut s=S::new();for (i,&p) in o.iter().enumerate(){
        s.insert(p,id((i%72)as u8));
        if i%4==0 {let mut p=p;p[1]+=1;s.set(p,id(((i+1)%72)as u8));}
    }s
}
#[derive(Clone,Copy)]enum Kind{Read,Write}
struct Work{kind:Kind,positions:Vec<[i32;3]>,values:Vec<StateId>}
fn workload(name:&str,o:&[Origin])->Work{
    let mut r=0x7812f_u64;let mut positions=Vec::new();let mut values=Vec::new();
    let kind=if name.ends_with("_lookup"){Kind::Read}else{Kind::Write};
    let count=if name=="uniform_promote_edit"{SECTIONS}else{262144};
    for i in 0..count{
        let at=match name{
            "uniform_lookup"|"uniform_noop_edit"=>((rng(&mut r)as usize%128)*4)+(1+rng(&mut r)as usize%3),
            "dense_lookup"|"dense_edit"=>(rng(&mut r)as usize%128)*4,
            "uniform_promote_edit"=>i,
            _=>rng(&mut r)as usize%SECTIONS
        };
        let mut p=o[at];
        for d in &mut p{*d+=(rng(&mut r)%16) as i32;}
        if name=="mixed_hit_miss_lookup"&&i%8==0{p[1]+=16;}
        positions.push(p);
        values.push(if name=="uniform_noop_edit"{id((at%72)as u8)}
            else if name=="uniform_promote_edit"{id(((at+1)%72)as u8)}
            else{id((rng(&mut r)%72) as u8)});
    }
    Work{kind,positions,values}
}
fn digest(mut h:u64,v:Option<StateId>)->u64{h=h.wrapping_mul(16777619);h^v.map_or(255,|x|x.byte()) as u64}
struct M{cpu:u64,wall:u128,digest:u64,initial:(usize,usize,usize,usize),final_mem:(usize,usize,usize,usize)}
#[inline(never)]
fn run<S:Store>(o:&[Origin],w:&Work)->M{
    let mut s=setup::<S>(o);let initial=s.memory();let mut h=0u64;let t=cpu();let wall=Instant::now();
    match w.kind{
        Kind::Read=>{for &p in black_box(&w.positions){h=digest(h,s.get(p));}}
        Kind::Write=>{for (&p,&v)in black_box(&w.positions).iter().zip(&w.values){h=h.wrapping_add(u64::from(s.set(p,v)));}}
    }
    let ns=cpu()-t;let wall=wall.elapsed().as_nanos();
    // For edits, validate every touched location outside timing; all inputs
    // deterministic. Separate full-world oracle runs once for each workload.
    if matches!(w.kind,Kind::Write){for &p in &w.positions{h=digest(h,s.get(p));}}
    M{cpu:ns,wall,digest:h,initial,final_mem:s.memory()}
}
fn full_oracle(o:&[Origin],w:&Work){
    let mut a=setup::<DenseReference>(o);let mut b=setup::<SparseWorld>(o);
    if matches!(w.kind,Kind::Write){for (&p,&v)in w.positions.iter().zip(&w.values){assert_eq!(a.set(p,v),b.set(p,v).unwrap());}}
    for s in &a.slots{
        let bytes=b.export_mcsr(s.origin).unwrap();let sec=StateSection::load(&bytes).unwrap();assert_eq!(sec.cells(),s.cells.as_slice());
    }
}
fn main(){
    let o=origins();
    println!("case,round,order,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,a_payload_initial,b_payload_initial,a_payload_final,b_payload_final,a_metadata_final,b_metadata_final,a_peak_payload,b_peak_payload,a_peak_backing,b_peak_backing,digest");
    for case in ["uniform_lookup","dense_lookup","mixed_hit_miss_lookup","uniform_noop_edit","dense_edit","uniform_promote_edit"]{
        let w=workload(case,&o);full_oracle(&o,&w);
        for i in 0..18{
            let (a,b)=if i%2==0{(run::<DenseReference>(&o,&w),run::<SparseWorld>(&o,&w))}
                else{let b=run::<SparseWorld>(&o,&w);let a=run::<DenseReference>(&o,&w);(a,b)};
            assert_eq!(a.digest,b.digest);
            println!("{case},{i},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            if i%2==0{"AB"}else{"BA"},a.cpu,b.cpu,a.wall,b.wall,a.initial.0,b.initial.0,a.final_mem.0,b.final_mem.0,
            a.final_mem.1,b.final_mem.1,a.final_mem.2,b.final_mem.2,a.final_mem.3,b.final_mem.3,a.digest);
        }
    }
}
