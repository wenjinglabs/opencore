// SPDX-License-Identifier: Apache-2.0
//! Actual Android ARM64 compile/link proof only; no Android execution.
include!("modules.rs");mod fixtures;mod diagnostic;mod packed_gl;
use packed_gl::{SelectiveCache,ContextToken,Admission,SelectLimits};
#[unsafe(no_mangle)]pub extern "C" fn opencore_mesh3_selective_probe(seed:u32,packed:u8,hot:u8)->i32{
 let r=fixtures::registry(false);let f=owner::Frame::new(owner::Shape::new(1,2).unwrap(),-1,-1,-1).unwrap();let o=fixtures::load(&r,f,|x,y,z|fixtures::shape("vertical",seed,x,y,z));let p=mesh3::Palette::new(&r).unwrap();let a=mesh3::Anchor::new(f).unwrap();let m=[1./32.,0.,0.,0.,0.,1./32.,0.,0.,0.,0.,-1./32.,0.,0.,0.,0.,1.];let Ok(t)=ContextToken::new()else{return -1};let mode=match hot{0=>Admission::Immediate,1=>Admission::SecondSight,_=>return -2};
 fn test<const P:bool>(t:&ContextToken,p:&mesh3::Palette,o:&owner::PayloadOwner<'_>,a:&mesh3::Anchor,m:&[f32;16],mode:Admission)->i32{let v=mesh3::MAX_SECTION_VERTICES;let probe=if mode==Admission::SecondSight{4}else{0};let stride=if P{4}else{24};let resident=1024*1024;let stream=2*v*stride;let Ok(mut c)=SelectiveCache::<P>::new(p,t,mode,SelectLimits{max_sections:18,entries:4,probation_entries:probe,expanded_vertices:v,cpu_backing_bytes:SelectiveCache::<P>::cpu_required(4,probe,v).unwrap(),resident_gpu_bytes:resident,stream_gpu_bytes:stream,total_gpu_bytes:resident+stream})else{return -3};let mut ok=true;for _ in 0..3{ok&=c.draw(t,o,p,a,m,160,120).is_ok_and(|w|w.work.sections==18);}let cleaned=c.destroy(t).is_ok();i32::from(ok&&cleaned)}
 match packed{0=>test::<false>(&t,&p,&o,&a,&m,mode),1=>test::<true>(&t,&p,&o,&a,&m,mode),_=>-4}
}
