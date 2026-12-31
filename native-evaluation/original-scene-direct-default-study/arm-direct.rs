// SPDX-License-Identifier: Apache-2.0
// Cross-link proof ONLY; never called by Android app or shipped route.
include!("modules-copy.rs");include!("fixture-copy.rs");
#[unsafe(no_mangle)]pub extern "C" fn opencore_rejected_direct_default_probe(cache:u8)->i32{
 let r=fixtures::registry(false);let Ok(ctx)=CopyContext::new()else{return -1};let sz=Surface{width:160,height:120};
 let Ok(mut a)=presenter::DirectScene::new(&r,41,Center{x:0,layer:0,z:0},initial(),PAYLOAD,sz,budget(sz,if cache==0{0}else{1024*1024}),&ctx)else{return -2};
 let Ok(t)=a.request()else{return -3};let accepted=a.draw_swap(&ctx,t).is_ok();let cleaned=a.close(&ctx).is_ok();i32::from(accepted&&cleaned)
}
