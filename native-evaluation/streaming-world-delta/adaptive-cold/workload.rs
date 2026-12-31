//! Authored explicit cold-boundary lifecycle traces, original data only.
use super::delta::*;
use std::collections::BTreeMap;
pub const LIMITS:Limits=Limits{entries:MAX_ENTRIES,peak_backing:4*1024*1024};
pub const SECTIONS:usize=128;
pub fn id()->Identity{Identity{seed:-271,generator:[53;32],registry:[127;32],world:[19;16]}}
pub fn base(id:Identity,k:Key)->u8{(id.seed.wrapping_add(k.x.wrapping_mul(31)).wrapping_add(k.z.wrapping_mul(7)).wrapping_add(i32::from(k.cell))&7)as u8}
fn key(s:usize,i:usize)->Key{Key{x:s as i32-64,z:(s as i32*7).rem_euclid(11)-5,cell:(i*31)as u16}}
fn keys(from:usize,to:usize)->Vec<Key>{(0..SECTIONS).flat_map(|s|(from..to).map(move|i|key(s,i))).collect()}
fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>29)}
fn shuffle<T>(a:&mut[T],h:&mut u64){for i in (1..a.len()).rev(){a.swap(i,(rng(h)%(i as u64+1))as usize)}}
pub fn fold(h:u64,x:u64)->u64{(h^x).wrapping_mul(0x100000001B3)}
#[derive(Clone,Copy)]pub struct Case{pub label:&'static str,pub mode:u8,pub expected_switches:usize}
pub const CASES:[Case;5]=[
    Case{label:"sparse_dense_revert",mode:0,expected_switches:2},
    Case{label:"hysteresis_band",mode:1,expected_switches:2},
    Case{label:"sparse_only",mode:2,expected_switches:0},
    Case{label:"dense_first_burst",mode:3,expected_switches:1},
    Case{label:"short_wide_cycles",mode:4,expected_switches:8},
];
#[derive(Clone,Copy,Debug)]pub enum Op{Edit{key:Key,rev:u64,before:u8,value:u8,result:bool},Read(Key,u8)}
pub struct Stage{pub label:&'static str,pub ops:Vec<Op>,pub wire:Vec<u8>,pub rev:u64,pub entries:usize,pub sections:usize}
pub struct Scenario{pub stages:Vec<Stage>,pub final_entries:Vec<Entry>,pub edits:usize,pub reads:usize}
struct Build{flat:Delta,model:BTreeMap<Key,u8>,ops:Vec<Op>,stages:Vec<Stage>,rng:u64,edits:usize,reads:usize}
impl Build{
    fn new()->Self{Self{flat:Delta::new(id(),LIMITS).unwrap(),model:BTreeMap::new(),ops:vec![],stages:vec![],rng:0xf45c219805123u64,edits:0,reads:0}}
    fn edit(&mut self,key:Key,value:u8){
        let b=base(id(),key);let old=*self.model.get(&key).unwrap_or(&b);let changed=old!=value;let rev=self.flat.revision();
        assert_eq!(self.flat.edit(rev,key,old,value,&base),Ok(changed));
        self.ops.push(Op::Edit{key,rev,before:old,value,result:changed});self.edits+=1;
        if changed{if value==b{self.model.remove(&key);}else{self.model.insert(key,value);}}
    }
    fn read(&mut self,key:Key){
        let value=*self.model.get(&key).unwrap_or(&base(id(),key));assert_eq!(self.flat.get(key,&base),Ok(value));self.ops.push(Op::Read(key,value));self.reads+=1;
    }
    fn grow(&mut self,from:usize,to:usize){let mut a=keys(from,to);shuffle(&mut a,&mut self.rng);for k in a{self.edit(k,(base(id(),k)+1)%8)}}
    fn revert(&mut self,from:usize,to:usize){let mut a=keys(from,to);shuffle(&mut a,&mut self.rng);for k in a{self.edit(k,base(id(),k))}}
    fn churn(&mut self,density:usize,rounds:usize,revert:bool){
        let a=keys(0,density);for i in 0..rounds{
            let k=a[(rng(&mut self.rng)%a.len()as u64)as usize];let b=base(id(),k);
            if i%5==0{self.read(k)}
            else if revert{self.edit(k,b);self.edit(k,(b+1)%8)}
            else{let old=*self.model.get(&k).unwrap_or(&b);self.edit(k,if old==(b+1)%8{(b+2)%8}else{(b+1)%8})}
        }
    }
    fn boundary(&mut self,label:&'static str){
        let exact:Vec<_>=self.model.iter().map(|(&key,&value)|Entry{key,base:base(id(),key),value}).collect();
        assert_eq!(self.flat.entries(),exact);
        let sections=exact.iter().enumerate().filter(|&(i,e)|i==0||(e.key.x,e.key.z)!=(exact[i-1].key.x,exact[i-1].key.z)).count();
        let wire=self.flat.encode(&base).unwrap();
        self.stages.push(Stage{label,ops:std::mem::take(&mut self.ops),wire,rev:self.flat.revision(),entries:exact.len(),sections});
    }
}
pub fn scenario(c:Case)->Scenario{
    let mut b=Build::new();
    match c.mode{
        0=>{
            b.grow(0,1);b.boundary("sparse1");
            b.grow(1,8);b.boundary("density8");
            b.grow(8,128);b.boundary("random_dense128");
            b.churn(128,16384,true);b.boundary("dense_revert_reinsert");
            b.revert(4,128);b.boundary("revert4");
            b.revert(1,4);b.boundary("revert1");
            b.churn(1,4096,true);b.boundary("sparse_churn");
        },
        1=>{
            b.grow(0,1);b.boundary("sparse1");
            b.grow(1,8);b.boundary("enter8");
            b.revert(5,8);b.boundary("band5");
            b.grow(5,7);b.boundary("band7");
            b.revert(5,7);b.boundary("band5again");
            b.grow(5,8);b.boundary("band8already");
            b.revert(4,8);b.boundary("exit4_no_gain");
            b.revert(1,4);b.boundary("exit1");
            for _ in 0..4{b.boundary("unchanged_sparse");}
            b.grow(1,7);b.boundary("grow7_no_enter");b.revert(5,7);b.boundary("band5_flat");
        },
        2=>{
            for s in 0..SECTIONS{
                let k=key(s,0);b.edit(k,(base(id(),k)+1)%8);
                if s%32==31{b.boundary("sparse_section_batch");}
            }
            for _ in 0..10{b.churn(1,2000,true);b.boundary("sparse_churn");}
        },
        3=>{
            b.grow(0,128);b.boundary("initial_dense");
            b.churn(128,20000,true);b.boundary("dense_reverts");
            b.churn(128,20000,false);b.boundary("dense_updates");
        },
        4=>{
            b.grow(0,1);b.boundary("initial_sparse");
            for _ in 0..4{b.grow(1,8);b.boundary("short_enter8");b.revert(1,8);b.boundary("short_exit1");}
        },
        _=>unreachable!(),
    }
    Scenario{stages:b.stages,final_entries:b.model.into_iter().map(|(key,value)|Entry{key,base:base(id(),key),value}).collect(),edits:b.edits,reads:b.reads}
}
pub trait Store:Sized{
    fn new()->Self;fn edit(&mut self,rev:u64,k:Key,b:u8,v:u8)->Result<bool,Error>;fn get(&self,k:Key)->Result<u8,Error>;
    fn encode(&self)->Vec<u8>;fn rev(&self)->u64;fn len(&self)->usize;fn backing(&self)->usize;fn rep(&self)->Representation;
    fn materialize(&self,x:i32,z:i32)->[u8;CELLS];
    fn select(self,reserved:usize)->(Self,Option<BoundaryReport>);
    fn is_adaptive()->bool{false}
}
impl Store for Delta{
    fn new()->Self{Self::new(id(),LIMITS).unwrap()}
    #[inline]fn edit(&mut self,r:u64,k:Key,b:u8,v:u8)->Result<bool,Error>{self.prepare_edit(r,k,b,v,&base).map(PreparedEdit::commit)}
    #[inline]fn get(&self,k:Key)->Result<u8,Error>{self.get(k,&base)}
    fn encode(&self)->Vec<u8>{self.encode(&base).unwrap()}fn rev(&self)->u64{self.revision()}fn len(&self)->usize{self.entries().len()}
    fn backing(&self)->usize{self.backing()}fn rep(&self)->Representation{Representation::Flat}
    fn materialize(&self,x:i32,z:i32)->[u8;CELLS]{self.materialize(x,z,&base).unwrap()}
    fn select(self,_:usize)->(Self,Option<BoundaryReport>){(self,None)}
}
impl Store for MutableGrouped{
    fn new()->Self{Self::new(id(),LIMITS).unwrap()}
    #[inline]fn edit(&mut self,r:u64,k:Key,b:u8,v:u8)->Result<bool,Error>{self.prepare_edit(r,k,b,v,&base).map(PreparedGroupedEdit::commit)}
    #[inline]fn get(&self,k:Key)->Result<u8,Error>{self.get(k,&base)}
    fn encode(&self)->Vec<u8>{self.encode(&base).unwrap()}fn rev(&self)->u64{self.revision()}fn len(&self)->usize{self.len()}
    fn backing(&self)->usize{self.backing()}fn rep(&self)->Representation{Representation::Grouped}
    fn materialize(&self,x:i32,z:i32)->[u8;CELLS]{self.materialize(x,z,&base).unwrap()}
    fn select(self,_:usize)->(Self,Option<BoundaryReport>){(self,None)}
}
impl Store for AdaptiveDelta{
    fn new()->Self{Self::new_flat(id(),LIMITS).unwrap()}
    #[inline]fn edit(&mut self,r:u64,k:Key,b:u8,v:u8)->Result<bool,Error>{self.prepare_edit(r,k,b,v,&base).map(AdaptivePrepared::commit)}
    #[inline]fn get(&self,k:Key)->Result<u8,Error>{self.get(k,&base)}
    fn encode(&self)->Vec<u8>{self.encode(&base).unwrap()}fn rev(&self)->u64{self.revision()}fn len(&self)->usize{self.len()}
    fn backing(&self)->usize{self.backing()}fn rep(&self)->Representation{self.representation()}
    fn materialize(&self,x:i32,z:i32)->[u8;CELLS]{self.materialize(x,z,&base).unwrap()}
    fn select(self,reserved:usize)->(Self,Option<BoundaryReport>){let (d,r)=self.select_at_boundary(BoundaryPolicy::default(),reserved);(d,Some(r))}
    fn is_adaptive()->bool{true}
}
pub fn ops<S:Store>(d:&mut S,stage:&Stage)->u64{
    let mut h=0xCBF29CE484222325u64;
    for &op in &stage.ops{match std::hint::black_box(op){
        Op::Read(k,v)=>{let x=d.get(k).unwrap();assert_eq!(x,v);h=fold(h,u64::from(x))},
        Op::Edit{key,rev,before,value,result}=>{let x=d.edit(rev,key,before,value);assert_eq!(x,Ok(result));h=fold(h,result as u64)}
    }}h
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Counts{pub switches:usize,pub density:usize,pub no_gain:usize,pub refused:usize}
impl Counts{
    pub fn observe(&mut self,r:Option<BoundaryReport>){if let Some(r)=r{match r.reason{
        BoundaryReason::Switched=>self.switches+=1,BoundaryReason::DensityGate=>self.density+=1,BoundaryReason::NoGain=>self.no_gain+=1,
        BoundaryReason::Refused(_)|BoundaryReason::InvalidPolicy=>self.refused+=1,
    }}}
}
pub fn check_end<S:Store>(d:&S,s:&Scenario){
    assert_eq!(d.encode(),s.stages.last().unwrap().wire);assert_eq!(d.rev(),s.stages.last().unwrap().rev);
    let m:BTreeMap<_,_>=s.final_entries.iter().map(|e|(e.key,e.value)).collect();
    for s in 0..128{let k=key(s,0);let raw=d.materialize(k.x,k.z);
        for (i,&v)in raw.iter().enumerate(){let k=Key{cell:i as u16,..k};assert_eq!(v,*m.get(&k).unwrap_or(&base(id(),k)))}
    }
}
