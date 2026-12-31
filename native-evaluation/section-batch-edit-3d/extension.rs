// SPDX-License-Identifier: Apache-2.0
// Isolated generated extension to the frozen actual 3D payload owner.
// All preflight before one infallible commit; no persistent IO.
pub const BATCH_CELLS:usize=64;
pub const BATCH_SECTIONS:usize=16;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct CellChange{pub stamp:Entry,pub index:usize,pub expected:u16,pub new:BoundCode}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum BatchError{Count,Order,SectionCount,Owner(OwnerError)}
impl From<OwnerError>for BatchError{fn from(e:OwnerError)->Self{Self::Owner(e)}}
#[derive(Clone,Copy)]struct Plan{slot:usize,prior:Entry,changed:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct BatchReceipt{pub epoch:u64,pub changed_cells:usize,pub changed_sections:usize,entries:[Option<Entry>;BATCH_SECTIONS]}
impl BatchReceipt{pub fn entries(&self)->impl Iterator<Item=Entry>+'_ {self.entries.iter().copied().flatten()}}
impl<'r> PayloadOwner<'r>{
    /// Sorted unique (key,cell index) input, fully stamped; each affected
    /// section increments once per atomic transaction, epoch once if any
    /// actual edit. Exact no-ops do not dirty or cancel pending. No raw
    /// partial changes or intermediate visible revision.
    pub fn edit_batch(&mut self,changes:&[CellChange])->Result<BatchReceipt,BatchError>{
        if changes.len()>BATCH_CELLS{return Err(BatchError::Count)}
        if changes.windows(2).any(|p|(p[0].stamp.key,p[0].index)>=(p[1].stamp.key,p[1].index)){return Err(BatchError::Order)}
        let mut plans:[Option<Plan>;BATCH_SECTIONS]=[None;BATCH_SECTIONS];
        let(mut count,mut changed_cells,mut changed_sections)=(0usize,0usize,0usize);
        for e in changes{
            if e.index>=HOT_CELLS{return Err(OwnerError::Index.into())}
            let i=self.verified(e.stamp)?;
            if e.new.fingerprint!=self.registry.fingerprint(){return Err(OwnerError::RegistryMismatch.into())}
            if self.registry.from_raw(e.new.raw).is_none(){return Err(OwnerError::UnknownCode.into())}
            let now=self.hot[i].as_ref().ok_or(OwnerError::Invariant)?.cells[e.index];
            if now!=e.expected{return Err(OwnerError::CurrentMismatch.into())}
            if count==0||plans[count-1].unwrap().prior.key!=e.stamp.key{
                if count==BATCH_SECTIONS{return Err(BatchError::SectionCount)}
                plans[count]=Some(Plan{slot:i,prior:e.stamp,changed:false});count+=1;
            }
            if now!=e.new.raw{
                changed_cells+=1;
                let p=plans[count-1].as_mut().unwrap();
                if !p.changed{p.changed=true;changed_sections+=1}
            }
        }
        let epoch=if changed_cells==0{self.window.epoch}else{self.window.epoch.checked_add(1).ok_or(OwnerError::Planner(Error::Overflow))?};
        let mut receipt=BatchReceipt{epoch,changed_cells,changed_sections,entries:[None;BATCH_SECTIONS]};
        for(i,p)in plans[..count].iter().copied().flatten().enumerate(){
            let e=p.prior;
            if !p.changed{receipt.entries[i]=Some(e);continue}
            let revision=e.revision.checked_add(1).ok_or(OwnerError::Planner(Error::Overflow))?;
            let metadata_revision=e.metadata_revision.checked_add(1).ok_or(OwnerError::Planner(Error::Overflow))?;
            // Both actual owner and metadata use the same shape to index the
            // same exact committed key, already checked in verified().
            if self.window.slots.get(p.slot).copied().flatten()!=Some(e){return Err(OwnerError::Invariant.into())}
            receipt.entries[i]=Some(Entry{dirty:true,payload_tag:e.payload_tag.wrapping_add(1),revision,metadata_revision,..e});
        }
        if changed_cells==0{return Ok(receipt)}
        // Exclusive &mut self, all indices and actual current values checked.
        // No allocations, calls which can return errors or shared observers.
        for e in changes{
            if e.expected!=e.new.raw{let i=self.idx(e.stamp.key);self.hot[i].as_mut().expect("validated committed cell").cells[e.index]=e.new.raw;}
        }
        for (i,p)in plans[..count].iter().copied().flatten().enumerate(){
            if p.changed{self.window.slots[p.slot]=receipt.entries[i]}
        }
        self.window.epoch=epoch;self.window.pending=None;self.pending=None;
        Ok(receipt)
    }
}
#[cfg(test)]
mod batch_overflow_tests{
    use super::*;
    fn make(r:&Registry)->PayloadOwner<'_>{
        let f=Frame::new(Shape::new(0,2).unwrap(),0,0,0).unwrap();let a=[0u16;4096];
        let c:Vec<_>=f.keys().map(|k|ColdSection::encode(r,r.fingerprint(),owned_origin(k),&a).unwrap()).collect();let refs:Vec<_>=c.iter().map(|c|c.bytes()).collect();
        PayloadOwner::new(r,f,OwnerLimits{max_payloads:5,max_payload_bytes:4*HOT_BYTES+codec::MAX_BYTES},&refs).unwrap()
    }
    #[test]fn overflow_preflight_cannot_partially_edit(){
        let r=Registry::new(&["native_demo:marker"]).unwrap();let mut o=make(&r);let keys:Vec<_>=o.frame().keys().collect();let value=o.bound_line("native_demo:marker").unwrap();
        for which in 0..3{
            if which==0{o.window.epoch=u64::MAX}
            else {let i=o.idx(keys[1]);let e=o.window.slots[i].as_mut().unwrap();if which==1{e.revision=u64::MAX}else{e.metadata_revision=u64::MAX}}
            let old_0=o.entry(keys[0]).unwrap();let old_1=o.entry(keys[1]).unwrap();let old_epoch=o.epoch();
            let changes=[CellChange{stamp:old_0,index:0,expected:0,new:value},CellChange{stamp:old_1,index:0,expected:0,new:value}];
            assert_eq!(o.edit_batch(&changes),Err(BatchError::Owner(OwnerError::Planner(Error::Overflow))));
            assert_eq!(o.entry(keys[0]),Some(old_0));assert_eq!(o.entry(keys[1]),Some(old_1));assert_eq!(o.epoch(),old_epoch);
            assert_eq!(o.cell(keys[0],0),Ok(Some(0)));assert_eq!(o.cell(keys[1],0),Ok(Some(0)));
            o=make(&r);
        }
    }
}
