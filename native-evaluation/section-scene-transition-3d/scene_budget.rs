// SPDX-License-Identifier: Apache-2.0
//! Crate-private committed-only immutable owner borrow for reviewed mesh.
use super::*;
impl<'r> BudgetedOwner<'r>{
    pub(crate) fn committed_owner_for_scene(&self)->&PayloadOwner<'r>{&self.owner}
}
