// Narrow crate-private adapter: immutable committed payloads only.
use super::*;
impl BudgetedOwner<'_>{
    pub(crate) fn ring_for_pose(&self)->super::super::LocalRing{self.owner.local_ring()}
    #[inline]pub(crate) fn committed_local_for_pose(&self,map:&super::super::LocalRing,c:[i32;3])->Option<u16>{self.owner.block_local_ring(map,c)}
}
