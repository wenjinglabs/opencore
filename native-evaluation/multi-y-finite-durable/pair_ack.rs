// SPDX-License-Identifier: Apache-2.0
// Private extension only in generated durable crate. Called by exact
// complete NWP2 authoritative readback path, never by source-only snapshot.
impl Session<'_>{
 pub(crate) fn ack_after_durable_pair(&mut self,generation:u64,delta_revision:u64)->R<()>{
  if self.generation!=generation||self.game.delta()?.revision()!=delta_revision{return Err(Error::Stale)}
  // Actual frozen owner per-stamp acknowledgment validates all resident
  // cells against SWD2. May fail partially; caller remains blocked and
  // saved pair generation stays old until exact candidate reconciliation.
  self.game.acknowledge_edit_readback(delta_revision)?;
  self.opened_generation=generation;Ok(())
 }
 pub(crate) fn require_clean_pair(&self,h:Horizon)->R<()>{self.clean(h)}
 #[cfg(test)]pub(crate) fn fail_ack_test_only(&mut self,n:usize){self.game.fail_ack_test_only(n);}
}
