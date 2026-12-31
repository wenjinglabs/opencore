// SPDX-License-Identifier: Apache-2.0
// Strict result gate: actual candidate does not swap a frame whose raw
// RGBA8 or NV normalized depth data differ from the independent private
// scene path. Runs un-timed. Fresh lifetime on each attempt after mismatch.
include!("modules-copy.rs");include!("egl_helpers.rs");include!("fixture-copy.rs");include!("capture-copy.rs");include!("pbuffer.rs");include!("fixture-direct.rs");include!("workload-direct.rs");
fn main(){
 let r=fixtures::registry(false);let mut scenarios=0;let mut rejects=0;let mut accepted=0;
 println!("width,height,requested_mode,profile,control_ops,pixels,color_mismatches,depth_mismatches,depth_delta_gt256,max_depth_delta,first_private_depth,first_direct_depth,accepted_swap,private_bytes,default_bytes,direct_private_bytes,color_copy_bytes,sections,draws,upload_bytes");
 for sz in [Surface{width:160,height:120},Surface{width:257,height:193},Surface{width:512,height:512}]{for cache in[0,1024*1024]{for profile in["static","mixed","contact"]{
  // Separate lifetime every parity attempt because a failed direct route
  // never retries or cleans up via stale GL handles.
  let p=Pbuffer::new(sz,D24).unwrap();let ctx=CopyContext::new().unwrap();let bc=CopyContext::new().unwrap();let cap=Capture::new(sz);
  let mut a=original_create(&r,&ctx,sz,cache,center(),start_pose(profile));let mut route=a.acquire_default_surface(&ctx,sz).unwrap();let mut b=direct_create(&r,&bc,sz,cache,center(),start_pose(profile)).unwrap();
  let ops=if profile=="static"{0}else{12};for i in 0..ops{assert_eq!(cpu_scene(&mut a,profile,i),cpu_scene(&mut b,profile,i))}
  same_pose(&a,&b,sz.width as f32/sz.height as f32);let r=a.draw().unwrap();assert_eq!(mode(r.mode),u8::from(cache!=0));let handles=a.front_handles().unwrap();let depth=read_test_depth(sz,handles.0).unwrap();let color=cap.read(handles).color;
  route.capture_color_for_test();let q=base_swap(&mut a,&ctx,&mut route);assert_eq!(route.take_preswap_color().unwrap(),color);let t=b.request().unwrap();b.expect_for_test(presenter::TestPixels{color,depth});
  let result=b.draw_swap(&bc,t);let cmp=b.comparison_for_test().expect("actual comparison");let br=b.work_for_test().unwrap();assert_eq!(FrameWork::from(r),FrameWork::from(br));assert_eq!(a.memory().attachment_logical_bytes,(sz.width*sz.height*16)as usize);assert_eq!(b.memory().attachment_logical_bytes,0);assert_eq!(MemoryWork::from(a.memory()),MemoryWork::from(b.memory()));assert!(b.private_targets_absent());
  let ok=result.is_ok();let different=cmp.color_mismatches!=0||cmp.depth_mismatches!=0;assert_eq!(ok,!different);
  if different{assert_eq!(result,Err(DirectError::Parity));assert!(b.uncertain());assert_eq!(b.counters().accepted,0);assert_eq!(b.counters().swap_attempts,0);assert!(b.take_pixels().is_none());assert_eq!(b.draw_swap(&bc,t),Err(DirectError::Fault));assert_eq!(b.close(&bc),Err(DirectError::Fault));rejects+=1;}
  else{assert_eq!(b.counters().accepted,1);assert_eq!(b.counters().swap_attempts,1);assert_eq!(FrameWork::from(result.unwrap()),FrameWork::from(r));b.close(&bc).unwrap();accepted+=1;}
  let(first_a,first_b)=cmp.first_depth.unwrap_or((0,0));scenarios+=1;
  println!("{},{},{},{profile},{ops},{},{},{},{},{},{first_a},{first_b},{},{},{},{},{},{},{},{}",sz.width,sz.height,if cache==0{"diag"}else{"cache"},cmp.pixels,cmp.color_mismatches,cmp.depth_mismatches,cmp.depth_delta_gt256,cmp.max_depth_delta,u8::from(ok),a.memory().attachment_logical_bytes,b.default_logical_bytes(),b.memory().attachment_logical_bytes,q.copy_color_read_write_bytes,r.sections,r.draws,r.upload_bytes);
  route.retire(&ctx,route.token()).unwrap();a.close().unwrap();cap.destroy();p.destroy();drop(b);
 }}}
 assert_eq!(scenarios,18);assert!(rejects>0);
 eprintln!("REJECT direct-default exact parity: scenarios={scenarios} mismatch_refused_without_swap={rejects} exact_accepted={accepted}; timing NOT run");
}
