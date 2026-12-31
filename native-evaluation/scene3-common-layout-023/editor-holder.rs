// SPDX-License-Identifier: Apache-2.0
// Private one-element owning box, no additional representation for reader.
// Fallible exact allocation before handing an editable world to Game.
struct EditBox(Box<[EditState;1]>);
impl EditBox{
 fn try_new(state:EditState)->Result<Self,BudgetError>{
  let mut v=Vec::new();
  v.try_reserve_exact(1).map_err(|_|BudgetError::Allocation)?;
  if v.capacity()!=1{return Err(BudgetError::Allocation)}
  v.push(state);
  // len==capacity: no shrinking/reallocation needed. Exact array has one
  // element by construction; conversion neither clones nor reallocates.
  let a:Box<[EditState;1]>=v.into_boxed_slice().try_into().map_err(|_|BudgetError::Invariant)?;
  Ok(Self(a))
 }
}
impl std::ops::Deref for EditBox{type Target=EditState;fn deref(&self)->&EditState{&self.0[0]}}
impl std::ops::DerefMut for EditBox{fn deref_mut(&mut self)->&mut EditState{&mut self.0[0]}}
