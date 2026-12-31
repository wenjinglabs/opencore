// SPDX-License-Identifier: Apache-2.0
// Inserted inside Presenter::prove after its original bounded scratch
// allocation and before the current immutable Frame::keys traversal.
// Only already complete same-owner earlier proofs may supply a row.
  if o.epoch()!=key.epoch||o.frame().keys().next().and_then(|k|o.entry(k)).is_none_or(|e|e.owner_id!=key.owner_id){return Err(RenderError::Mesh)}
  let previous=self.proof.as_ref().filter(|p|p.key.owner_id==key.owner_id&&p.key.epoch<key.epoch);
