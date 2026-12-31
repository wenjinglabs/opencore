// SPDX-License-Identifier: Apache-2.0
//! A preflighted exclusively borrowed edit, for a future transactional
//! signed-world owner bridge. No mutation until commit; no fallible
//! operation after a successful world-owner edit. Drop aborts.
use super::{Delta,Entry,Key,Identity,Error,known,bytes};
enum Op{Noop,Update(usize,u8),Remove(usize),Insert(usize,Entry),Replace(Vec<Entry>)}
pub struct PreparedEdit<'a>{delta:&'a mut Delta,rev:u64,op:Op}
impl PreparedEdit<'_>{
    pub fn changed(&self)->bool{!matches!(self.op,Op::Noop)}
    /// Only the caller that just applied the exact corresponding checked
    /// owner mutation should commit. Source-only guard; not a CPU/memory
    /// transaction across arbitrary FFI or panic after mutation.
    pub fn commit(self)->bool{
        let changed=self.changed();
        match self.op{
            Op::Noop=>{},
            Op::Update(i,v)=>self.delta.entries[i].value=v,
            Op::Remove(i)=>{self.delta.entries.remove(i);}
            Op::Insert(i,e)=>self.delta.entries.insert(i,e),
            Op::Replace(v)=>self.delta.entries=v,
        }
        self.delta.revision=self.rev;changed
    }
}
impl Delta{
    pub fn prepare_edit(&mut self,expected_rev:u64,key:Key,before:u8,value:u8,generate:&impl Fn(Identity,Key)->u8)->Result<PreparedEdit<'_>,Error>{
        if self.revision!=expected_rev{return Err(Error::Stale)}
        if !known(before)||!known(value){return Err(Error::State)}
        let base=self.read_base(key,generate)?;let at=self.search(key);
        let current=match at{Ok(i)=>{let e=self.entries[i];if e.base!=base{return Err(Error::Base)}e.value},Err(_)=>base};
        if current!=before{return Err(Error::Stale)}
        if value==current{return Ok(PreparedEdit{rev:self.revision,delta:self,op:Op::Noop})}
        let rev=self.revision.checked_add(1).ok_or(Error::Revision)?;
        let op=match at{
            Ok(i)=>if value==base{Op::Remove(i)}else{Op::Update(i,value)},
            Err(i)=>{
                if self.entries.len()>=self.limits.entries{return Err(Error::Budget)}
                let e=Entry{key,base,value};
                if self.entries.capacity()==self.entries.len(){
                    let target=self.entries.capacity().max(4).saturating_mul(2).max(self.entries.len()+1).min(self.limits.entries);
                    if self.backing().checked_add(bytes(target)?).ok_or(Error::Budget)?>self.limits.peak_backing{return Err(Error::Budget)}
                    let mut v=Vec::new();v.try_reserve_exact(target).map_err(|_|Error::Allocation)?;
                    if v.capacity()>self.limits.entries||self.backing().checked_add(bytes(v.capacity())?).ok_or(Error::Budget)?>self.limits.peak_backing{return Err(Error::Budget)}
                    v.extend_from_slice(&self.entries);v.insert(i,e);Op::Replace(v)
                }else{Op::Insert(i,e)}
            }
        };
        Ok(PreparedEdit{delta:self,rev,op})
    }
}
#[cfg(test)]mod tests{
use super::*;use super::super::Limits;
fn id()->Identity{Identity{seed:1,generator:[1;32],registry:[2;32],world:[3;16]}}
fn base_fn(_:Identity,k:Key)->u8{(k.cell%8)as u8}
#[test]fn abort_exact_and_commit_same_as_direct(){
    let lim=Limits{entries:4096,peak_backing:1024*1024};let mut a=Delta::new(id(),lim).unwrap();let mut b=Delta::new(id(),lim).unwrap();
    let mut rand=0x8abf48aeu32;fn r(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
    for t in 0..40000{
        let k=Key{x:(r(&mut rand)%8)as i32-4,z:0,cell:(r(&mut rand)%256)as u16};
        let curr=a.get(k,&base_fn).unwrap();let v=(r(&mut rand)%8)as u8;let rev=a.revision();
        if t%7==0{
            let before=a.encode(&base_fn).unwrap();let cap=a.backing();
            if let Ok(plan)=a.prepare_edit(rev,k,curr,v,&base_fn){drop(plan)}
            assert_eq!(a.encode(&base_fn).unwrap(),before);assert_eq!(a.backing(),cap);
        }else{
            let got=a.prepare_edit(rev,k,curr,v,&base_fn).map(|plan|plan.commit());
            assert_eq!(got,b.edit(rev,k,curr,v,&base_fn));
        }
        assert_eq!(a.revision(),b.revision());assert_eq!(a.entries(),b.entries());
    }
}
}
