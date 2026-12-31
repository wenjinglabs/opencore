// SPDX-License-Identifier: Apache-2.0
//! Narrow crate-private proof + owner commit. No staged cell/slice escapes.
use super::*;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum BodyError{Budget(BudgetError),Target,Outside,Blocked,Policy,Incomplete,Invariant}
impl From<BudgetError> for BodyError{fn from(e:BudgetError)->Self{Self::Budget(e)}}
impl From<OwnerError> for BodyError{fn from(e:OwnerError)->Self{Self::Budget(e.into())}}
impl<'r> BudgetedOwner<'r>{
    pub(crate) fn registry_for_pose(&self)->&Registry{self.owner.registry()}
    #[inline]pub(crate) fn committed_block_for_pose(&self,x:i32,y:i32,z:i32)->Option<u16>{self.owner.block_cell(x,y,z)}
    /// Recompute finite wall and exact shared controller body bounds from
    /// the chosen target-local pose in the gate itself. Checks exact
    /// canonical air, target and full plan; tests at most 12 cells without
    /// exposing a pending view, then calls actual owner commit.
    /// No fallible operation after owner publication on caller's side.
    pub(crate) fn commit_clear_pose(
        &mut self,t:Ticket,target:Frame,pose:[f32;3],air:BoundCode
    )->Result<(),BodyError>{
        self.pending_check(t)?;
        let plan=self.owner.window.pending.as_ref().ok_or(BodyError::Invariant)?;
        let pending=self.owner.checked_pending(t)?;
        if plan.ticket!=t||plan.target!=target{return Err(BodyError::Target)}
        if pending.count!=pending.staged.len()||pending.staged.iter().any(Option::is_none)
            ||plan.staged.iter().any(Option::is_none){return Err(BodyError::Incomplete)}
        if plan.enter.len()!=pending.staged.len(){return Err(BodyError::Invariant)}
        // Explicit original canonical air only; even builtin raw code zero
        // is unsupported collision barrier on this route.
        let r=self.owner.registry();
        if air.fingerprint!=r.fingerprint()||r.from_raw(air.raw).and_then(|v|r.canonical(v))!=Some("opencore:air"){
            return Err(BodyError::Policy)
        }
        let frame=crate::adapter::LocalFrame::from_frame(target);
        if frame.wall(pose){return Err(BodyError::Outside)}
        let (lo,hi)=crate::controller::body_cells(pose);
        let min=frame.global_cell(lo).ok_or(BodyError::Outside)?;
        let max=frame.global_cell(hi).ok_or(BodyError::Outside)?;
        for(axis,limit)in [2i64,3,2].into_iter().enumerate(){
            let width=i64::from(max[axis])-i64::from(min[axis])+1;
            if !(1..=limit).contains(&width){return Err(BodyError::Outside)}
        }
        let old=self.owner.frame();
        for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{
            let key=Key{x:x.div_euclid(16),y:y.div_euclid(16),z:z.div_euclid(16)};
            if !target.contains(key){return Err(BodyError::Outside)}
            let index=(x.rem_euclid(16)+16*z.rem_euclid(16)+256*y.rem_euclid(16))as usize;
            let raw=if old.contains(key){
                self.owner.view_cells(key).ok_or(BodyError::Invariant)?[index]
            }else{
                let i=plan.enter.binary_search(&key).map_err(|_|BodyError::Invariant)?;
                let h=pending.staged.get(i).and_then(Option::as_ref).ok_or(BodyError::Incomplete)?;
                if h.key!=key{return Err(BodyError::Invariant)}
                h.cells[index]
            };
            if raw!=air.raw{return Err(BodyError::Blocked)}
        }}}
        // Actual owner checks complete exact metadata/stamps and slot
        // association before publication; actual budget pending lease
        // released after owner drops/replaces old hot objects.
        self.commit(t)?;
        Ok(())
    }
}
