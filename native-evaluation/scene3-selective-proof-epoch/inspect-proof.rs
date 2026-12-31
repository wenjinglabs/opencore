// SPDX-License-Identifier: Apache-2.0
// Test-only append to the generated same Presenter module, no normal export.
// Makes actual private CPU proof stage independently measurable without
// changing its implementation, or calling new renderer/GL algorithms.
impl Presenter{
 pub(crate) fn preflight_probe(&mut self,s:&OriginalSession<'_>)->R<usize>{
  let surface=self.targets.surface;
  let scene=s.window().scene_view(surface.width,surface.height).map_err(|_|RenderError::Mesh)?;
  let key=ProofKey{owner_id:s.owner_id(),epoch:s.epoch(),frame:s.frame()};
  self.prove(scene.owner(),key)?;
  let p=self.proof.as_ref().ok_or(RenderError::Mesh)?;
  if p.key!=key{return Err(RenderError::Mesh)}
  Ok(p.total)
 }
 pub(crate) fn independent_proof(&self,s:&OriginalSession<'_>)->usize{
  let scene=s.window().scene_view(self.targets.surface.width,self.targets.surface.height).unwrap();let o=scene.owner();
  let p=self.proof.as_ref().unwrap();assert_eq!(p.key,ProofKey{owner_id:s.owner_id(),epoch:s.epoch(),frame:s.frame()});
  let mut total=0usize;
  for (i,k)in o.frame().keys().enumerate(){
   let row=p.rows[i].as_ref().unwrap();assert_eq!(row.key,k);
   assert_eq!(row.sig,mesh3::signature(o,&self.palette,k).unwrap());
   let(v,stats,_)=crate::reference::section(o,k);assert_eq!(v.len(),stats.known_faces as usize*6);
   assert_eq!(row.bytes,v.len()*24);total+=row.bytes;
  }
  assert_eq!(total,p.total);total
 }
}
