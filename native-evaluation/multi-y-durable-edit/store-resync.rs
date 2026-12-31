// SPDX-License-Identifier: Apache-2.0
// Explicit recovery after a possibly published save. No content mutation,
// rename, fallback, stage removal or retry. Re-establish actual sync and
// exact authoritative Ready proof for the caller-selected known byte stream.
impl<G:Fn(Identity,Key)->u8> DeltaStore<G>{
 pub(crate) fn resync_ready_exact(&self,expected:&[u8])->R<Loaded>{
  let before=self.load()?;if before.bytes!=expected{return Err(Error::Conflict)}let info=before.info;drop(before);
  self.guard_live()?;
  let mut f=open(&self.dir,Part::Primary.name(),RDONLY).map_err(|e|ioerr("reconcile-open-primary",e))?;
  self.verify_fd(&mut f,Part::Primary,expected)?;
  f.sync_all().map_err(|e|uncertain("reconcile-primary-sync",e))?;
  self.dir.sync_all().map_err(|e|uncertain("reconcile-dir-sync",e))?;
  self.verify_fd(&mut f,Part::Primary,expected)?;
  drop(f);self.guard_live()?;
  let final_read=self.load()?;
  if final_read.bytes!=expected||final_read.info!=info{return Err(Error::Conflict)}Ok(final_read)
 }
}
