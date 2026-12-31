// SPDX-License-Identifier: Apache-2.0
//! Android ARM64 compile/link gate only. Actual source; no device execution.
include!("modules.rs");mod fixtures;mod diagnostic;mod packed_gl;
use packed_gl::{MeshCache,ContextToken,Limits};
#[unsafe(no_mangle)]pub extern "C" fn opencore_mesh3_cache_probe(seed:u32,packed:u8)->i32{
 let r=fixtures::registry(false);let f=owner::Frame::new(owner::Shape::new(1,2).unwrap(),-1,-1,-1).unwrap();let o=fixtures::load(&r,f,|x,y,z|fixtures::shape("vertical",seed,x,y,z));let p=mesh3::Palette::new(&r).unwrap();let a=mesh3::Anchor::new(f).unwrap();let m=[1./32.,0.,0.,0.,0.,1./32.,0.,0.,0.,0.,-1./32.,0.,0.,0.,0.,1.];let Ok(t)=ContextToken::new()else{return -1};
 fn test<const P:bool>(t:&ContextToken,p:&mesh3::Palette,o:&owner::PayloadOwner<'_>,a:&mesh3::Anchor,m:&[f32;16])->i32{let v=mesh3::MAX_SECTION_VERTICES;let Ok(mut c)=MeshCache::<P>::new(p,t,Limits{entries:18,expanded_vertices:v,cpu_backing_bytes:MeshCache::<P>::cpu_required(18,v).unwrap(),gpu_logical_bytes:32*1024*1024})else{return -2};let first=c.draw(t,o,p,a,m,160,120);let second=c.draw(t,o,p,a,m,160,120);let cleaned=c.destroy(t).is_ok();i32::from(first.is_ok()&&second.is_ok_and(|w|w.hits==18&&w.upload_bytes==0)&&cleaned)}
 match packed{0=>test::<false>(&t,&p,&o,&a,&m),1=>test::<true>(&t,&p,&o,&a,&m),_=>-3}
}
