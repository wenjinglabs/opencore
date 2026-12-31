include!("modules-copy.rs");include!("egl_helpers.rs");include!("fixture-copy.rs");include!("capture-copy.rs");include!("pbuffer.rs");include!("fixture-direct.rs");include!("workload-direct.rs");
unsafe extern "C"{fn glGetIntegerv(p:u32,v:*mut i32);fn glReadBuffer(src:u32);fn glDrawBuffers(n:i32,buf:*const u32);fn glBindBuffer(t:u32,b:u32);fn glClearDepthf(v:f32);fn glDepthMask(v:u8);fn glClear(mask:u32);}
fn distinct_depth(s:Surface,fb:u32)->Vec<u32>{
 // Verify actual D24 readback distinguishes adjacent authored clear values
 // around minimum, midpoint, maximum and other values. Equal attachment
 // types may still render differently; full pair observations follow.
 let mut last=0;let mut got=Vec::new();
 for code in [0,1,2,3,65535,65536,65537,8388606,8388607,8388608,8388609,16777212,16777213,16777214,16777215]{
  let value=code as f32/16777215.0;
  unsafe{glBindFramebuffer(FB,fb);glDepthMask(1);glDisable(0x0c11);glClearDepthf(value);glClear(0x0100);glFinish()}check("depth clear");
  let v=read_test_depth(s,fb).unwrap();let d=v[0];assert!(v.iter().all(|&v|v==d));if code!=0{assert!(d>last,"depth read alias {code}: {d} <= {last}")}last=d;got.push(d)
 }
 assert_eq!(got[0],0);assert_eq!(*got.last().unwrap(),u32::MAX);got
}
fn main(){
 let r=fixtures::registry(false);let mut frames=0usize;let mut pixels=0usize;let mut rays=0usize;let mut moves=0usize;let mut refuses=0usize;let mut checks=0usize;
 for(sz,cache)in[(Surface{width:160,height:120},0),(Surface{width:257,height:193},1024*1024),(Surface{width:512,height:512},1024*1024)]{
  let p=Pbuffer::new(sz,D24).expect("exact D24 pbuffer unsupported");let ctx=CopyContext::new().unwrap();let bc=CopyContext::new().unwrap();let cap=Capture::new(sz);
  let start=[24.5,22.5,28.5];let mut a=original_create(&r,&ctx,sz,cache,center(),start);let mut route=a.acquire_default_surface(&ctx,sz).unwrap();assert_eq!(route.config().depth_bits,24);
  let mut b=direct_create(&r,&bc,sz,cache,center(),start).unwrap();
  // Adjacent D24 clear exact raw depth on both physical attachment types.
  a.draw().unwrap();let f=a.front_handles().unwrap().0;let raw=distinct_depth(sz,f);assert_eq!(raw,distinct_depth(sz,0));checks+=raw.len(); // no receipt/copy of tampered control frame
  // Restore paired sequences: both draw same number of accepted frames;
  // calibration must not enter main service/receipt history.
  route.retire(&ctx,route.token()).unwrap();a.close().unwrap();b.close(&bc).unwrap();
  let mut a=original_create(&r,&ctx,sz,cache,center(),start);let mut route=a.acquire_default_surface(&ctx,sz).unwrap();let mut b=direct_create(&r,&bc,sz,cache,center(),start).unwrap();
  let old=b.request().unwrap();route_pair(&mut a,&mut b,&ctx,&bc,&mut route,&cap);frames+=1;pixels+=(sz.width*sz.height)as usize;
  let ct=b.counters();assert_eq!(b.draw_swap(&bc,old),Err(DirectError::Stale));assert_eq!(b.counters().swap_attempts,ct.swap_attempts);refuses+=1;
  // Stale due to actual motion and foreign token/context (same live EGL).
  let old=b.request().unwrap();a.look(0.1,-0.05).unwrap();b.look(0.1,-0.05).unwrap();assert_eq!(b.draw_swap(&bc,old),Err(DirectError::Stale));refuses+=1;
  let now=b.request().unwrap();assert_eq!(b.draw_swap(&ctx,now),Err(DirectError::Context));refuses+=1;
  let mut foreign=direct_create(&r,&bc,sz,cache,center(),start).unwrap();assert_eq!(b.draw_swap(&bc,foreign.request().unwrap()),Err(DirectError::Stale));assert_eq!(foreign.draw_swap(&bc,now),Err(DirectError::Stale));foreign.close(&bc).unwrap();refuses+=2;
  // Actual context/size/draw-read surface mismatch refuses *before*
  // rendering or swapping, not treating another valid surface as ours.
  let other=p.surface(sz);p.make(other,other,p.c);assert_eq!(b.draw_swap(&bc,now),Err(DirectError::Surface));p.make(p.s,other,p.c);assert_eq!(b.draw_swap(&bc,now),Err(DirectError::Surface));p.restore();p.destroy_surface(other);refuses+=2;
  let resized=p.surface(Surface{width:sz.width+1,height:sz.height});p.make(resized,resized,p.c);assert_eq!(b.draw_swap(&bc,now),Err(DirectError::Surface));assert!(matches!(direct_create(&r,&bc,sz,cache,center(),start),Err(DirectError::Swap(SwapError::Size))));p.restore();p.destroy_surface(resized);refuses+=2;
  let c=p.other_context();p.make(p.s,p.s,c);assert_eq!(b.draw_swap(&bc,now),Err(DirectError::Context));p.restore();p.destroy_context(c);refuses+=1;
  unsafe{glBindFramebuffer(FB,0);glDrawBuffers(1,&0)}check("default NONE route");assert_eq!(b.draw_swap(&bc,now),Err(DirectError::Surface));assert!(!b.uncertain());unsafe{glDrawBuffers(1,&0x0405);glReadBuffer(0)}check("default read NONE");assert_eq!(b.draw_swap(&bc,now),Err(DirectError::Surface));unsafe{glReadBuffer(0x0405)}check("restore route");refuses+=2;
  assert_eq!(b.counters().render_attempts,ct.render_attempts);assert_eq!(b.counters().swap_attempts,ct.swap_attempts);
  route_pair(&mut a,&mut b,&ctx,&bc,&mut route,&cap);frames+=1;pixels+=(sz.width*sz.height)as usize;
  for d in [Shift{dx:1,dy:1,dz:-1},Shift{dx:-1,dy:-1,dz:1}]{
   let before=a.session().unwrap().global_position().map(f64::to_bits);let old=b.request().unwrap();let x=a.begin_shift(d).unwrap();let y=b.begin_shift(d).unwrap();assert_eq!(b.request(),Err(DirectError::Pending));assert_eq!(b.draw_swap(&bc,old),Err(DirectError::Pending));assert!(a.commit(x).is_err());assert!(b.commit(y).is_err());assert_eq!(b.close(&bc),Err(DirectError::Pending));refuses+=5;
   loop{let n=a.stage_next(x).unwrap();assert_eq!(b.stage_next(y).unwrap(),n);if !n{break}}
   a.commit(x).unwrap();b.commit(y).unwrap();assert_eq!(a.session().unwrap().global_position().map(f64::to_bits),before);assert_eq!(b.session().unwrap().global_position().map(f64::to_bits),before);assert_eq!(b.draw_swap(&bc,old),Err(DirectError::Stale));refuses+=1;moves+=1;route_pair(&mut a,&mut b,&ctx,&bc,&mut route,&cap);frames+=1;pixels+=(sz.width*sz.height)as usize;
  }
  for i in 0..12{let wa=cpu_scene(&mut a,"mixed",i);let wb=cpu_scene(&mut b,"mixed",i);assert_eq!(wa,wb);rays+=wa.rays as usize;if i%3==0{route_pair(&mut a,&mut b,&ctx,&bc,&mut route,&cap);frames+=1;pixels+=(sz.width*sz.height)as usize;}}
  let far=Center{x:1874999,layer:-64,z:-1874999};let x=a.begin_teleport(far,[24.5,25.5,28.5]).unwrap();let y=b.begin_teleport(far,[24.5,25.5,28.5]).unwrap();loop{let n=a.stage_next(x).unwrap();assert_eq!(b.stage_next(y).unwrap(),n);if !n{break}}a.commit(x).unwrap();b.commit(y).unwrap();moves+=1;
  route_pair(&mut a,&mut b,&ctx,&bc,&mut route,&cap);frames+=1;pixels+=(sz.width*sz.height)as usize;
  let old=b.request().unwrap();b.close(&bc).unwrap();assert_eq!(b.draw_swap(&bc,old),Err(DirectError::Closed));refuses+=1;
  route.retire(&ctx,route.token()).unwrap();a.close().unwrap();cap.destroy();p.destroy();
 }
 // Incompatible actual configurations. No depth/stencil/sample downgrade.
 let sz=Surface{width:160,height:120};let mut configs=0;
 for want in [RGBA8,Want{depth:16,..RGBA8},Want{depth:24,stencil:8,..RGBA8},Want{depth:24,sample_buffers:1,samples:4,..RGBA8},Want{r:5,g:6,b:5,a:0,depth:24,..RGBA8}]{
  if let Some(p)=Pbuffer::new(sz,want){let c=CopyContext::new().unwrap();assert!(matches!(direct_create(&r,&c,sz,0,center(),start_pose("mixed")),Err(DirectError::Swap(SwapError::Config))));configs+=1;refuses+=1;p.destroy()}
 }
 assert!(configs>=4);
 // Actual GL/EGL error entry, before/inside renderer, after render and at
 // actual swap; all fail closed and leave no accepted receipt or takeover.
 for fault in 0..5{let p=Pbuffer::new(sz,D24).unwrap();let c=CopyContext::new().unwrap();let mut b=direct_create(&r,&c,sz,0,center(),start_pose("mixed")).unwrap();let t=b.request().unwrap();b.draw_swap(&c,t).unwrap();let before=b.counters();let t=b.request().unwrap();
  match fault{0=>unsafe{glBindBuffer(0xdead,0)},1=>b.inject_inside_renderer(),2=>b.inject_after_render(),3=>b.inject_actual_swap_error(),_=>{let mut v=0;assert_eq!(unsafe{eglQuerySurface(p.d,ptr::null_mut(),0x3057,&mut v)},0);}}
  let e=b.draw_swap(&c,t).unwrap_err();assert!(b.uncertain());assert_eq!(b.counters().accepted,before.accepted);assert_eq!(b.counters().swap_attempts-before.swap_attempts,u64::from(fault==3));assert_eq!(b.request(),Err(DirectError::Fault));assert_eq!(b.draw_swap(&c,t),Err(DirectError::Fault));assert_eq!(b.close(&c),Err(DirectError::Fault));assert!(b.take_pixels().is_none());assert!(b.private_targets_absent());eprintln!("FAULT,{fault},{e:?}");refuses+=4;p.destroy();drop(b);
 }
 // Caller-known context destroy then fresh generation. Raw EGL handles
 // may be recycled; old request and ctx cannot authorize new scene.
 let p=Pbuffer::new(sz,D24).unwrap();let c=CopyContext::new().unwrap();let mut old=direct_create(&r,&c,sz,0,center(),start_pose("mixed")).unwrap();let t=old.request().unwrap();p.destroy();
 let p=Pbuffer::new(sz,D24).unwrap();let c2=CopyContext::new().unwrap();let mut b=direct_create(&r,&c2,sz,0,center(),start_pose("mixed")).unwrap();assert_eq!(old.draw_swap(&c2,t),Err(DirectError::Context));assert_eq!(b.draw_swap(&c2,t),Err(DirectError::Stale));assert_eq!(b.draw_swap(&c,b.request().unwrap()),Err(DirectError::Context));assert_eq!(b.counters().swap_attempts,0);b.draw_swap(&c2,b.request().unwrap()).unwrap();b.close(&c2).unwrap();p.destroy();drop(old);refuses+=3;
 println!("PASS route_control_pairs={frames} accepted_paired_swaps={} route_control_readback_pixels={pixels} distinct_adjacent_depth_clear_levels={checks} rays={rays} signed_commits={moves} refusal_fault_checks={refuses} incompatible_configs={configs}; no private direct front or rollback",frames*2);
}
