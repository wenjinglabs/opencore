// SPDX-License-Identifier: Apache-2.0
//! Android ARM64 actual WindowSession/min anchor + draw-only cull compile/link.
include!("modules-frustum.rs");include!("scene-fixture.rs");
use mesh3::{Palette,Path,MAX_SECTION_VERTICES};use packed_gl::{MeshCache,ContextToken,Limits};
#[unsafe(no_mangle)]pub extern "C" fn opencore_mesh3_frustum_probe(seed:u32,cache:u8)->i32{
 let r=fixtures::registry(false);let f=frame(1,2,-1,-1,-1);let src=Source::new(&r,f,"sparse",2);let mut s=session(&r,f,src,pose(1,2));camera_step(&mut s,(seed%7)as usize);let p=Palette::new(&r).unwrap();let Ok(v)=s.scene_view(160,120)else{return -1};
 if cache==0{let Ok(mut d)=crate::diagnostic::Diagnostic::new(18,MAX_SECTION_VERTICES)else{return -2};let drawn=d.draw_frustum(v.owner(),&p,v.anchor(),v.matrix(),160,120,Path::Indexed).is_ok();let cleaned=d.destroy().is_ok();i32::from(drawn&&cleaned)}else if cache==1{let Ok(t)=ContextToken::new()else{return -3};let l=Limits{entries:18,expanded_vertices:MAX_SECTION_VERTICES,cpu_backing_bytes:MeshCache::<true>::cpu_required(18,MAX_SECTION_VERTICES).unwrap(),gpu_logical_bytes:32*1024*1024};let Ok(mut d)=MeshCache::<true>::new(&p,&t,l)else{return -4};let drawn=d.draw_frustum(&t,v.owner(),&p,v.anchor(),v.matrix(),160,120).is_ok();let cleaned=d.destroy(&t).is_ok();i32::from(drawn&&cleaned)}else{-5}
}
