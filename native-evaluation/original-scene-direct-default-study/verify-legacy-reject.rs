// SPDX-License-Identifier: Apache-2.0
// Compile ONLY in an untouched original-scene-egl-present generated tree.
include!("modules-copy.rs");include!("egl_helpers.rs");include!("fixture-copy.rs");include!("pbuffer.rs");
fn main(){let s=Surface{width:160,height:120};let p=Pbuffer::new(s,Want{depth:24,..RGBA8}).unwrap();let r=fixtures::registry(false);let c=CopyContext::new().unwrap();let mut a=create(&r,&c,s,1024*1024);
 assert!(matches!(a.acquire_default_surface(&c,s),Err(presenter::SwapError::Config)));
 a.close().unwrap();p.destroy();println!("PASS untouched default-color route rejects same D24 configuration as expected");}
