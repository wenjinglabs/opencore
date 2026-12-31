// SPDX-License-Identifier: Apache-2.0
//! Actual 3D owner/mesh/diagnostic compile-link proof; no ARM execution.
include!("modules.rs");
mod fixtures;mod diagnostic;
#[unsafe(no_mangle)]
pub extern "C" fn opencore_mesh3_compile_probe(seed:u32)->i32{
 let reg=fixtures::registry(false);
 let Ok(f)=owner::Frame::new(owner::Shape::new(1,2).unwrap(),-1,-1,-1)else{return -1};
 let o=fixtures::load(&reg,f,|x,y,z|fixtures::shape("vertical",seed,x,y,z));
 let Ok(p)=mesh3::Palette::new(&reg)else{return -2};let Ok(a)=mesh3::Anchor::new(f)else{return -3};
 let Ok(mut d)=diagnostic::Diagnostic::new(18,mesh3::MAX_SECTION_VERTICES)else{return -4};
 let m=[1./32.,0.,0.,0.,0.,1./32.,0.,0.,0.,0.,-1./32.,0.,0.,0.,0.,1.];
 let drawn=d.draw(&o,&p,&a,&m,160,120,mesh3::Path::Indexed).is_ok();
 let cleaned=d.destroy().is_ok();i32::from(drawn&&cleaned)
}
