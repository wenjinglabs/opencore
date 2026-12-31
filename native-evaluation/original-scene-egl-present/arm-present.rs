// SPDX-License-Identifier: Apache-2.0
//! Real normal Android ARM64 compile/link proof; no Android run/display.
include!("modules-copy.rs");include!("fixture-copy.rs");
#[unsafe(no_mangle)]pub extern "C" fn opencore_scene_default_swap_probe(cache:u8)->i32{
 let r=fixtures::registry(false);let Ok(c)=CopyContext::new()else{return -1};let sz=Surface{width:160,height:120};let Ok(mut s)=SceneService::new_presentable(&r,41,Center{x:0,layer:0,z:0},initial(),PAYLOAD,sz,budget(sz,if cache==0{0}else{1024*1024}),&c)else{return -2};let Ok(mut route)=s.acquire_default_surface(&c,sz)else{return -3};let token=route.token();let ok=s.draw().is_ok()&&s.front_copy_token(&c).is_ok_and(|f|s.present_default(&c,f,&mut route,token).is_ok())&&s.default_status(&c,&route,token).is_some_and(|v|v.current);let cleaned=route.retire(&c,token).is_ok()&&s.close().is_ok();i32::from(ok&&cleaned)
}
