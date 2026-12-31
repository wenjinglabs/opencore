// SPDX-License-Identifier: Apache-2.0
//! Actual non-fault Android ARM64 compile/link probe. Offscreen only.
include!("modules-copy.rs");include!("fixture-copy.rs");
#[unsafe(no_mangle)]pub extern "C" fn opencore_scene_front_copy_probe(cache:u8)->i32{
 let r=fixtures::registry(false);let Ok(c)=CopyContext::new()else{return -1};let sz=Surface{width:160,height:120};let Ok(mut s)=SceneService::new_presentable(&r,41,Center{x:0,layer:0,z:0},initial(),PAYLOAD,sz,budget(sz,if cache==0{0}else{1024*1024}),&c)else{return -2};let Ok(mut d)=s.new_copy_target(&c,sz,153600)else{return -3};let token=d.token();let ok=s.draw().is_ok()&&s.front_copy_token(&c).is_ok_and(|f|s.copy_front(&c,f,&mut d,token).is_ok())&&s.copy_status(&c,&d,token).is_some_and(|v|v.current);let cleaned=d.close(&c,token).is_ok()&&s.close().is_ok();i32::from(ok&&cleaned)
}
