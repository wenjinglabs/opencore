// SPDX-License-Identifier: Apache-2.0
//! Actual ARM64 Android compile/link probe. Not executed on device.
include!("modules.rs");mod fixtures;mod diagnostic;mod packed_gl;
#[unsafe(no_mangle)]pub extern "C" fn opencore_mesh3_compact_probe(seed:u32,face:u8)->i32{
 let r=fixtures::registry(false);let f=owner::Frame::new(owner::Shape::new(1,2).unwrap(),-1,-1,-1).unwrap();let o=fixtures::load(&r,f,|x,y,z|fixtures::shape("vertical",seed,x,y,z));let p=mesh3::Palette::new(&r).unwrap();let a=mesh3::Anchor::new(f).unwrap();let m=[1./32.,0.,0.,0.,0.,1./32.,0.,0.,0.,0.,-1./32.,0.,0.,0.,0.,1.];
 if face==1{let Ok(mut d)=packed_gl::PackedDiagnostic::<true>::new(&p,18,mesh3::MAX_SECTION_VERTICES)else{return -1};let ok=d.draw(&o,&p,&a,&m,160,120).is_ok();let cleaned=d.destroy().is_ok();i32::from(ok&&cleaned)}else if face==0{let Ok(mut d)=packed_gl::PackedDiagnostic::<false>::new(&p,18,mesh3::MAX_SECTION_VERTICES)else{return -2};let ok=d.draw(&o,&p,&a,&m,160,120).is_ok();let cleaned=d.destroy().is_ok();i32::from(ok&&cleaned)}else{-3}
}
