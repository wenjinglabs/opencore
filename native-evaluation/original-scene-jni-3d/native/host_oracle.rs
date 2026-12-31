// SPDX-License-Identifier: Apache-2.0
//! Test-only exact host RGBA+quantized D24 snapshot through original
//! approved independent flat reference. Never expose mutable GL names.
use crate::{original::OriginalSession,flat_render::Renderer,reference};
include!("egl_helpers.rs");
pub fn snapshot(s:&OriginalSession<'_>,handles:(u32,u32,u32),reference_only:bool)->Vec<u8>{
 let fb=Offscreen::new();
 let px=if reference_only{
  let scene=s.window().scene_view(W,H).unwrap();
  let(v,_)=reference::flat(scene.owner(),scene.anchor().key());
  let mut flat=Renderer::new().unwrap();flat.resize(W,H);fb.begin();flat.draw(&v,1,scene.matrix()).unwrap();
  let p=fb.snapshot();flat.destroy();p
 }else{
  let(scene,color,depth)=handles;
  let borrowed=Offscreen{scene,capture:fb.capture,tex:[color,depth,fb.tex[2]],program:fb.program,vao:fb.vao,uniform:fb.uniform};
  unsafe{glBindFramebuffer(FB,scene)};borrowed.snapshot()
 };
 fb.destroy();let mut out=px.color;out.extend_from_slice(&px.depth);out
}
