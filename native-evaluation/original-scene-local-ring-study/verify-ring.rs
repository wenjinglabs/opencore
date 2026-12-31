include!("modules-ring.rs");include!("egl_helpers.rs");include!("fixture-copy.rs");include!("capture-copy.rs");include!("pbuffer.rs");include!("fixture-ring.rs");
fn draw_equal(a:&mut Base<'_,'_>,b:&mut Ring<'_,'_>,cap:&Capture){
 same_pose(a,b,cap.s.width as f32/cap.s.height as f32);assert_eq!(a.draw(),b.draw());assert_eq!(a.owner_memory(),b.owner_memory());assert_eq!(a.memory(),b.memory());equal_capture(a,b,cap);
}
fn main(){
 let r=fixtures::registry(false);let mut frames=0usize;let mut pixels=0usize;let mut rays=0usize;let mut transitions=0;let mut refuses=0;
 for (sz,cache)in[(Surface{width:160,height:120},0),(Surface{width:257,height:193},1024*1024),(Surface{width:512,height:512},1024*1024)]{
  let p=Pbuffer::new(sz,RGBA8).unwrap();let ctx=CopyContext::new().unwrap();let rc=rp::CopyContext::new().unwrap();let cap=Capture::new(sz);
  let center=Center{x:-2,layer:-4,z:0};let mut a=Base::new(&r,&ctx,sz,cache,center,[24.5,22.5,28.5]);let mut b=Ring::new(&r,&rc,sz,cache,center,[24.5,22.5,28.5]);
  draw_equal(&mut a,&mut b,&cap);frames+=1;pixels+=(sz.width*sz.height)as usize;
  // Actual positive/negative signed 3-axis shifts, all previous front
  // receipt/staged payload/pose gates remain exact.
  for shift in [Shift{dx:1,dy:1,dz:-1},Shift{dx:-1,dy:-1,dz:1}]{
    let before=a.global().map(f64::to_bits);let old_a=a.s.front_copy_token(&ctx).unwrap();let old_b=b.s.front_copy_token(&rc).unwrap();
    let x=a.s.begin_shift(shift).unwrap();let y=b.s.begin_shift(ring_shift(shift)).unwrap();assert!(a.s.step(0.1,1.,1.).is_err());assert!(b.s.step(0.1,1.,1.).is_err());assert!(a.s.commit(x).is_err());assert!(b.s.commit(y).is_err());refuses+=4;
    loop{let t=a.s.stage_next(x).unwrap();assert_eq!(b.s.stage_next(y).unwrap(),t);assert_eq!(a.global().map(f64::to_bits),before);same_pose(&a,&b,sz.width as f32/sz.height as f32);assert_eq!(a.s.front_copy_token(&ctx).unwrap(),old_a);assert_eq!(b.s.front_copy_token(&rc).unwrap(),old_b);if !t{break}}
    a.s.commit(x).unwrap();b.s.commit(y).unwrap();transitions+=1;assert_eq!(a.global().map(f64::to_bits),before);assert_eq!(b.global().map(f64::to_bits),before);assert!(a.s.front_copy_token(&ctx).is_err());assert!(b.s.front_copy_token(&rc).is_err());refuses+=2;
    draw_equal(&mut a,&mut b,&cap);frames+=1;pixels+=(sz.width*sz.height)as usize;
  }
  // Actual camera/step/jump sequence, rays use the exact existing read-only
  // DDA, never edit. Render/camera equality after each selected command.
  for i in 0..20{let s=if i%2==0{1.}else{-0.4};let f=if i%3==0{0.7}else{-0.3};if i%5==0{a.jump(0.06,s,f);b.jump(0.06,s,f)}else{a.step(0.05,s,f);b.step(0.05,s,f)}a.look(0.013,-0.009);b.look(0.013,-0.009);same_pose(&a,&b,sz.width as f32/sz.height as f32);let q=a.pose();let origin=[q[0],q[1]+1.62,q[2]];for d in [[1.,0.,0.],[-1.,0.,0.],[0.,1.,0.],[0.,-1.,0.],[0.,0.,1.],[0.,0.,-1.]]{assert_eq!(a.ray(origin,d,5.),b.ray(origin,d,5.));rays+=1;}if i%4==0{draw_equal(&mut a,&mut b,&cap);frames+=1;pixels+=(sz.width*sz.height)as usize;}}
  let target=Center{x:1_874_999,layer:-64,z:-1_874_999};let x=a.s.begin_teleport(target,[24.5,25.5,28.5]).unwrap();let y=b.s.begin_teleport(ring_center(target),[24.5,25.5,28.5]).unwrap();while a.s.stage_next(x).unwrap(){assert!(b.s.stage_next(y).unwrap());}assert!(!b.s.stage_next(y).unwrap());a.s.commit(x).unwrap();b.s.commit(y).unwrap();transitions+=1;
  a.step(0.1,1.,-1.);b.step(0.1,1.,-1.);draw_equal(&mut a,&mut b,&cap);frames+=1;pixels+=(sz.width*sz.height)as usize;
  assert_eq!(a.complete(),b.complete());assert_eq!(a.swaps(),b.swaps());assert_eq!(a.s.session().unwrap().frame(),b.s.session().unwrap().frame());assert_ne!(a.s.session().unwrap().owner_id(),b.s.session().unwrap().owner_id());
  a.close();b.close();cap.destroy();p.destroy();
 }
 let(m,s,full)=storage_sizes();assert_eq!(m,96);assert_eq!(s,96);assert!(full>=96);
 println!("PASS paired full frames={frames} accepted actual swaps={} RGBA8_D24_preswap_equal_pixels={pixels} rays={rays} committed_signed_transitions={transitions} stale_or_pending_refusals={refuses} map_inline={m} session_extra={s} service_extra={full}; actual software pbuffer only",frames*2);
}
