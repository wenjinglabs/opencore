// SPDX-License-Identifier: Apache-2.0
// Targeted additional exact gate for the shifted/reversed 257x193 movement
// that showed a color mismatch in route controls. No prior candidate swap.
include!("modules-copy.rs");include!("egl_helpers.rs");include!("fixture-copy.rs");include!("capture-copy.rs");include!("pbuffer.rs");include!("fixture-direct.rs");include!("workload-direct.rs");
fn main(){
 let r=fixtures::registry(false);let sz=Surface{width:257,height:193};let p=Pbuffer::new(sz,D24).unwrap();let c=CopyContext::new().unwrap();let bc=CopyContext::new().unwrap();let cap=Capture::new(sz);let cache=1024*1024;let start=[24.5,22.5,28.5];
 let mut a=original_create(&r,&c,sz,cache,center(),start);let mut b=direct_create(&r,&bc,sz,cache,center(),start).unwrap();let mut route=a.acquire_default_surface(&c,sz).unwrap();
 a.look(0.1,-0.05).unwrap();b.look(0.1,-0.05).unwrap();
 for d in[Shift{dx:1,dy:1,dz:-1},Shift{dx:-1,dy:-1,dz:1}]{let x=a.begin_shift(d).unwrap();let y=b.begin_shift(d).unwrap();loop{let n=a.stage_next(x).unwrap();assert_eq!(b.stage_next(y).unwrap(),n);if !n{break}}a.commit(x).unwrap();b.commit(y).unwrap();}
 for i in 0..=6{assert_eq!(cpu_scene(&mut a,"mixed",i),cpu_scene(&mut b,"mixed",i))}
 same_pose(&a,&b,sz.width as f32/sz.height as f32);
 let ra=a.draw().unwrap();let h=a.front_handles().unwrap();let depth=read_test_depth(sz,h.0).unwrap();let color=cap.read(h).color;route.capture_color_for_test();let _=base_swap(&mut a,&c,&mut route);assert_eq!(route.take_preswap_color().unwrap(),color);
 b.expect_for_test(presenter::TestPixels{color,depth});let request=b.request().unwrap();assert_eq!(b.draw_swap(&bc,request),Err(DirectError::Parity));assert_eq!(FrameWork::from(ra),FrameWork::from(b.work_for_test().unwrap()));let cmp=b.comparison_for_test().unwrap();assert!(cmp.depth_mismatches>0);assert_eq!(b.counters().swap_attempts,0);assert_eq!(b.counters().accepted,0);assert!(b.uncertain());
 println!("REJECT shifted/reversed mixed edge fresh strict gate pixels={} color_mismatches={} depth_mismatches={} max_raw_depth_delta={} candidate_swap_attempts=0",cmp.pixels,cmp.color_mismatches,cmp.depth_mismatches,cmp.max_depth_delta);
 route.retire(&c,route.token()).unwrap();a.close().unwrap();cap.destroy();p.destroy();drop(b)
}
