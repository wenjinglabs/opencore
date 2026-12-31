// SPDX-License-Identifier: Apache-2.0
// Appended only to generated copy of exact budget.rs.
impl<'r> BudgetedOwner<'r>{
    /// Exact actual owner preflight/commit; drop the old pending hot
    /// reservation only after owner has actually dropped staged payloads.
    /// Independently retained EncodedJob leases remain charged until Drop.
    pub fn edit_batch(&mut self,changes:&[CellChange])->Result<BatchReceipt,BatchError>{
        let receipt=self.owner.edit_batch(changes)?;
        self.sync_canceled();Ok(receipt)
    }
}
