//! Deterministic original 128 signed section delta workload; no disk/game.
use super::delta::*;
use std::collections::BTreeMap;
pub const SECTIONS:usize=128;
pub const LIMITS:Limits=Limits{entries:MAX_ENTRIES,peak_backing:4*1024*1024};
pub fn id()->Identity{Identity{seed:-271,generator:[53;32],registry:[127;32],world:[19;16]}}
pub fn base(id:Identity,k:Key)->u8{(id.seed.wrapping_add(k.x.wrapping_mul(31)).wrapping_add(k.z.wrapping_mul(7)).wrapping_add(i32::from(k.cell))&7)as u8}
fn section(s:usize)->(i32,i32){(s as i32-64,(s as i32*7).rem_euclid(11)-5)}
pub fn key(s:usize,i:usize)->Key{let(x,z)=section(s);Key{x,z,cell:(i*31%CELLS)as u16}}
fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*h^(*h>>29)}
fn shuffled<T>(a:&mut[T],h:&mut u64){for i in (1..a.len()).rev(){a.swap(i,(rng(h)%(i as u64+1))as usize)}}
pub fn records(m:usize)->Vec<Key>{(0..SECTIONS).flat_map(|s|(0..m).map(move|i|key(s,i))).collect()}
#[derive(Clone,Copy,Debug)]pub struct Case{pub label:&'static str,pub m:usize,pub mode:u8,pub rounds:usize}
pub const CASES:[Case;15]=[
    Case{label:"ordered_append1",m:1,mode:0,rounds:0},Case{label:"ordered_append8",m:8,mode:0,rounds:0},
    Case{label:"ordered_append32",m:32,mode:0,rounds:0},Case{label:"ordered_append128",m:128,mode:0,rounds:0},
    Case{label:"random_insert1",m:1,mode:1,rounds:0},Case{label:"random_insert8",m:8,mode:1,rounds:0},
    Case{label:"random_insert32",m:32,mode:1,rounds:0},Case{label:"random_insert128",m:128,mode:1,rounds:0},
    Case{label:"random_update8",m:8,mode:2,rounds:50000},Case{label:"random_update128",m:128,mode:2,rounds:50000},
    Case{label:"revert_reinsert1",m:1,mode:3,rounds:20000},Case{label:"revert_reinsert128",m:128,mode:3,rounds:20000},
    Case{label:"mixed_prepared8",m:8,mode:4,rounds:50000},Case{label:"materialize128",m:128,mode:5,rounds:4},
    Case{label:"wire_roundtrip128",m:128,mode:6,rounds:8},
];
#[derive(Clone,Copy,Debug)]pub enum Op{Read(Key,u8),Edit{key:Key,rev:u64,before:u8,value:u8,result:Result<bool,Error>}}
pub struct Scenario{pub initial:Vec<Key>,pub ops:Vec<Op>,pub expected:Vec<Entry>,pub revision:u64,pub changes:usize,pub noops:usize,pub rejects:usize,pub reads:usize}
fn push_edit(ops:&mut Vec<Op>,m:&mut BTreeMap<Key,u8>,rev:&mut u64,key:Key,value:u8)->Result<bool,Error>{
    let b=base(id(),key);let before=*m.get(&key).unwrap_or(&b);
    let result=if value==before{Ok(false)}else if value!=b&&!m.contains_key(&key)&&m.len()==MAX_ENTRIES{Err(Error::Budget)}else{Ok(true)};
    ops.push(Op::Edit{key,rev:*rev,before,value,result});
    if result==Ok(true){*rev+=1;if value==b{m.remove(&key);}else{m.insert(key,value);}}
    result
}
pub fn scenario(c:Case)->Scenario{
    let keys=records(c.m);let initial=if c.mode<2{Vec::new()}else{keys.clone()};
    let mut m:BTreeMap<_,_>=initial.iter().map(|&key|(key,(base(id(),key)+1)%8)).collect();
    let mut rev=1+initial.len()as u64;let mut ops=Vec::new();let mut h=0x83e12f47a95u64;
    match c.mode{
        0|1=>{
            let mut order=keys;if c.mode==1{shuffled(&mut order,&mut h)}
            for key in order{push_edit(&mut ops,&mut m,&mut rev,key,(base(id(),key)+1)%8).unwrap();}
        },
        2=>for _ in 0..c.rounds{
            let key=keys[(rng(&mut h)%keys.len()as u64)as usize];let b=base(id(),key);let old=m[&key];
            push_edit(&mut ops,&mut m,&mut rev,key,if old==(b+1)%8{(b+2)%8}else{(b+1)%8}).unwrap();
        },
        3=>for _ in 0..c.rounds{
            let key=keys[(rng(&mut h)%keys.len()as u64)as usize];let b=base(id(),key);
            push_edit(&mut ops,&mut m,&mut rev,key,b).unwrap();push_edit(&mut ops,&mut m,&mut rev,key,(b+1)%8).unwrap();
        },
        4=>for t in 0..c.rounds{
            let s=(rng(&mut h)%128)as usize;let key=if t%4==0{keys[(rng(&mut h)%keys.len()as u64)as usize]}else{key(s,(rng(&mut h)%256)as usize)};
            let b=base(id(),key);let old=*m.get(&key).unwrap_or(&b);
            if t%3==0{ops.push(Op::Read(key,old))}
            else{let v=if t%7==0{b}else if t%11==0{old}else{(rng(&mut h)%8)as u8};let _=push_edit(&mut ops,&mut m,&mut rev,key,v);}
        },
        5|6=>{},
        _=>unreachable!(),
    }
    let mut changes=0;let mut noops=0;let mut rejects=0;let mut reads=0;
    for op in &ops{match op{Op::Read(..)=>reads+=1,Op::Edit{result,..}=>match result{Ok(true)=>changes+=1,Ok(false)=>noops+=1,Err(_)=>rejects+=1}}}
    let expected=m.into_iter().map(|(key,value)|Entry{key,base:base(id(),key),value}).collect();
    Scenario{initial,ops,expected,revision:rev,changes,noops,rejects,reads}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Mem{pub entries:usize,pub bytes:usize,pub metadata:usize,pub local:usize,pub local_capacity:usize,pub section_capacity:usize}
pub trait Store:Sized{
    fn new(l:Limits)->Self;
    fn rev(&self)->u64;fn len(&self)->usize;fn bytes(&self)->usize;
    fn get(&self,k:Key)->Result<u8,Error>;
    fn edit(&mut self,r:u64,k:Key,b:u8,v:u8,prepared:bool)->Result<bool,Error>;
    fn encode(&self)->Result<Vec<u8>,Error>;
    fn decode(bytes:&[u8],limits:Limits)->Result<Self,Error>;
    fn materialize(&self,x:i32,z:i32)->Result<[u8;CELLS],Error>;
    fn entries(&self)->Vec<Entry>;
    fn memory(&self)->Mem;
}
impl Store for Delta{
    fn new(l:Limits)->Self{Self::new(id(),l).unwrap()}
    fn rev(&self)->u64{self.revision()}fn len(&self)->usize{self.entries().len()}fn bytes(&self)->usize{self.backing()}
    #[inline]fn get(&self,k:Key)->Result<u8,Error>{self.get(k,&base)}
    #[inline]fn edit(&mut self,r:u64,k:Key,b:u8,v:u8,p:bool)->Result<bool,Error>{
        if p{self.prepare_edit(r,k,b,v,&base).map(|p|p.commit())}else{self.edit(r,k,b,v,&base)}
    }
    fn encode(&self)->Result<Vec<u8>,Error>{self.encode(&base)}fn decode(bytes:&[u8],l:Limits)->Result<Self,Error>{Self::decode(bytes,id(),l,&base)}
    fn materialize(&self,x:i32,z:i32)->Result<[u8;CELLS],Error>{self.materialize(x,z,&base)}
    fn entries(&self)->Vec<Entry>{self.entries().to_vec()}
    fn memory(&self)->Mem{Mem{entries:self.entries().len(),bytes:self.backing(),metadata:0,local:self.backing(),local_capacity:self.backing()/size_of::<Entry>(),section_capacity:0}}
}
impl Store for MutableGrouped{
    fn new(l:Limits)->Self{Self::new(id(),l).unwrap()}
    fn rev(&self)->u64{self.revision()}fn len(&self)->usize{self.len()}fn bytes(&self)->usize{self.backing()}
    #[inline]fn get(&self,k:Key)->Result<u8,Error>{self.get(k,&base)}
    #[inline]fn edit(&mut self,r:u64,k:Key,b:u8,v:u8,p:bool)->Result<bool,Error>{
        if p{self.prepare_edit(r,k,b,v,&base).map(|p|p.commit())}else{self.edit(r,k,b,v,&base)}
    }
    fn encode(&self)->Result<Vec<u8>,Error>{self.encode(&base)}fn decode(bytes:&[u8],l:Limits)->Result<Self,Error>{Self::decode(bytes,id(),l,&base)}
    fn materialize(&self,x:i32,z:i32)->Result<[u8;CELLS],Error>{self.materialize(x,z,&base)}
    fn entries(&self)->Vec<Entry>{self.iter_entries().collect()}
    fn memory(&self)->Mem{let m=self.memory();Mem{entries:m.entries,bytes:m.total_bytes,metadata:m.metadata_bytes,local:m.local_bytes,local_capacity:m.local_capacity_entries,section_capacity:m.metadata_capacity_sections}}
}
pub fn setup<S:Store>(c:&Scenario)->S{
    let mut d=S::new(LIMITS);
    for &k in &c.initial{let b=base(id(),k);assert_eq!(d.edit(d.rev(),k,b,(b+1)%8,false),Ok(true))}
    d
}
fn fold(h:u64,x:u64)->u64{(h^x).wrapping_mul(0x100000001B3)}
pub fn entry_digest(entries:&[Entry],rev:u64)->u64{
    let mut h=fold(0xCBF29CE484222325,rev);
    for e in entries{for x in [e.key.x as i64 as u64,e.key.z as i64 as u64,u64::from(e.key.cell),u64::from(e.base),u64::from(e.value)]{h=fold(h,x)}}h
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Work{pub digest:u64,pub operations:usize}
pub fn work<S:Store>(d:&mut S,c:Case,s:&Scenario)->Work{
    let mut h=0xCBF29CE484222325;let mut operations=0;
    if c.mode<5{
        for &op in &s.ops{match std::hint::black_box(op){
            Op::Read(key,v)=>{let x=d.get(key).unwrap();assert_eq!(x,v);h=fold(h,u64::from(x))},
            Op::Edit{key,rev,before,value,result}=>{let x=d.edit(rev,key,before,value,c.mode==4);assert_eq!(x,result);h=fold(h,match x{Ok(true)=>1,Ok(false)=>0,Err(Error::Budget)=>2,_=>panic!("unexpected status")})}
        }operations+=1;}
    }else if c.mode==5{
        for _ in 0..c.rounds{for s in 0..SECTIONS{let(x,z)=section(s);
            let raw=d.materialize(x,z).unwrap();for &v in &raw{h=fold(h,u64::from(v))}std::hint::black_box(raw);operations+=1;
        }}
    }else{
        for _ in 0..c.rounds{
            let raw=d.encode().unwrap();let crc=u32::from_le_bytes(raw[raw.len()-4..].try_into().unwrap());
            let decoded=S::decode(std::hint::black_box(&raw),LIMITS).unwrap();assert_eq!(decoded.rev(),d.rev());assert_eq!(decoded.len(),d.len());
            h=fold(h,u64::from(crc));h=fold(h,raw.len()as u64);std::hint::black_box(decoded);operations+=1;
        }
    }
    Work{digest:h,operations}
}
pub fn verify<S:Store>(d:&S,s:&Scenario)->(u64,Vec<u8>){
    assert_eq!(d.rev(),s.revision);let entries=d.entries();assert_eq!(entries,s.expected);let digest=entry_digest(&entries,d.rev());
    let wire=d.encode().unwrap();
    // Every reconstructed cell across every signed section, exact base
    // plus independent expected overlay, outside timed loop.
    let expected:BTreeMap<_,_>=entries.iter().map(|e|(e.key,e.value)).collect();
    for s in 0..SECTIONS{let(x,z)=section(s);let cells=d.materialize(x,z).unwrap();
        for (i,&v)in cells.iter().enumerate(){let k=Key{x,z,cell:i as u16};assert_eq!(v,*expected.get(&k).unwrap_or(&base(id(),k)))}
    }
    (digest,wire)
}
