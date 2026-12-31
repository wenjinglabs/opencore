use super::*;
fn truth(code:u16,r:&Registry)->CellKind{if code==air(r){CellKind::KnownAir}else if ORIGINAL[1..].iter().any(|s|r.parse_line(s).unwrap().raw()==code){CellKind::KnownSolid}else{CellKind::Barrier}}
fn raw_sample(c:[i32;3],codes:[u16;4])->u16{let [x,y,z]=c;let v=(x as u32).wrapping_mul(0x9e3779b1)^(y as u32).wrapping_mul(0x85ebca77)^(z as u32).wrapping_mul(0xc2b2ae3d);codes[(v^(v>>13))as usize%4]}
#[test]fn every_shape_all_live_cells_and_extremes(){
 let r=registry();let codes=[air(&r),rock(&r),0,r.parse_line("native_demo:unsupported").unwrap().raw()];let mut checked=0usize;let mut rejected=0usize;
 for radius in 0..=3{for height in 1..=8{
    let (cx,cy,cz)=if height%2==0{(-1_875_000+radius as i32,-64,1_875_000-radius as i32)}else{(1_875_000-radius as i32,64-height as i32,-1_875_000+radius as i32)};
    let f=frame(radius,height,cx,cy,cz);let o=init(&r,f,|p|raw_sample(p,codes));let local=LocalFrame::from_frame(f);let lookup=LocalLookup::new(&o);
    // Independent coordinate bounds & reference generated raw cells, not
    // only self-comparison with direct ring indexing.
    let base=[(cx-radius as i32)*16,cy*16,(cz-radius as i32)*16];let dims=[i32::from(radius*2+1)*16,i32::from(height)*16,i32::from(radius*2+1)*16];
    assert_eq!(local.anchor(),base);assert_eq!(local.extent(),dims);
    for x in 0..dims[0]{for y in 0..dims[1]{for z in 0..dims[2]{
        let c=[x,y,z];let t=Some(raw_sample([base[0]+x,base[1]+y,base[2]+z],codes));
        assert_eq!(lookup.raw(&o,c),t);assert_eq!(direct(&o,local,c),t);checked+=1;
    }}}
    for axis in 0..3{for val in [i32::MIN,-16,-1,dims[axis],dims[axis]+15,i32::MAX]{let mut c=[0;3];c[axis]=val;assert_eq!(lookup.raw(&o,c),None);assert_eq!(direct(&o,local,c),None);rejected+=1}}
    let o2=init(&r,f,|_|codes[0]);assert_eq!(lookup.raw(&o2,[0;3]),None);rejected+=1;
 }}
 assert_eq!(checked,3024*4096);assert_eq!(rejected,32*19);
}
#[test]fn actual_edit_commit_cancel_stage_and_foreign_map(){
 let r=registry();let a=air(&r);let b=rock(&r);let f=frame(1,2,-3,-4,-5);let target=frame(1,2,-2,-3,-6);let mut o=init(&r,f,|_|a);let lookup=LocalLookup::new(&o);let old_local=LocalFrame::from_frame(f);let base=old_local.anchor();
 // Exact retained cells both sides of X/Z/Y section seams; change raw live,
 // not cached geometry. Raw0 unsupported distinct from missing None.
 let cells=[[15,16,31],[16,16,32],[31,17,16],[32,16,15]];
 for (i,c) in cells.into_iter().enumerate(){
   let g=old_local.global_cell(c).unwrap();let k=Key{x:g[0].div_euclid(16),y:g[1].div_euclid(16),z:g[2].div_euclid(16)};
   assert!(f.contains(k));assert_eq!(lookup.raw(&o,c),Some(a));
   let ix=(g[0].rem_euclid(16)+16*g[2].rem_euclid(16)+256*g[1].rem_euclid(16))as usize;
   let stamp=o.entry(k).unwrap();let new=if i%2==0{o.bound_line(ORIGINAL[3]).unwrap()}else{o.bound_line("minecraft:air").unwrap()};
   let after=o.edit(stamp,ix,a,new).unwrap();assert_eq!(lookup.raw(&o,c),Some(new.raw));assert_eq!(direct(&o,old_local,c),Some(new.raw));assert!(o.edit(stamp,ix,a,new).is_err());
   // Explicit exact readback acknowledgment is not a disk promise.
   let bytes=o.snapshot(after).unwrap();o.acknowledge_saved(after,&bytes).unwrap();
 }
 let before=lookup.raw(&o,[0;3]);let t=o.begin(target).unwrap();
 let k=o.incoming(t).unwrap()[0];let mut bad=o.reserve_job(t,k).unwrap();let exact=owner::codec::ColdSection::encode(&r,r.fingerprint(),[k.x*16,k.y*16,k.z*16],&[b;HOT_CELLS]).unwrap();let mut corrupt=exact.bytes().to_vec();*corrupt.last_mut().unwrap()^=1;bad.fill_bytes(&corrupt).unwrap();assert!(o.stage(&bad).is_err());assert_eq!(lookup.raw(&o,[0;3]),before);assert!(o.commit(t).is_err());o.cancel(t).unwrap();drop(bad);assert_eq!(lookup.raw(&o,[0;3]),before);
 let t=o.begin(target).unwrap();for i in 0..o.incoming(t).unwrap().len(){
   let k=o.incoming(t).unwrap()[i];let mut job=o.reserve_job(t,k).unwrap();job.encode(&r,&[b;HOT_CELLS]).unwrap();o.stage(&job).unwrap();assert_eq!(lookup.raw(&o,[0;3]),before);
 }
 assert_eq!(lookup.raw(&o,[48,0,0]),None);o.commit(t).unwrap();
 // Old map rejected, even if its old global cell physically retained; new
 // map reads current owner exactly and sees retained edits or incoming.
 assert_eq!(lookup.raw(&o,[0;3]),None);let fresh=LocalLookup::new(&o);let f2=LocalFrame::from_frame(target);let ext=f2.extent();for x in 0..ext[0]{for y in 0..ext[1]{for z in 0..ext[2]{let c=[x,y,z];assert_eq!(fresh.raw(&o,c),direct(&o,f2,c));let global=f2.global_cell(c).unwrap();let key=Key{x:global[0].div_euclid(16),y:global[1].div_euclid(16),z:global[2].div_euclid(16)};if !f.contains(key){assert_eq!(fresh.raw(&o,c),Some(b));}}}}
 // Rebase back to identical geometry, no cached bytes; old map can safely
 // be reused on exact same owner+frame after real committed data changed.
 let t=o.begin(f).unwrap();for i in 0..o.incoming(t).unwrap().len(){let k=o.incoming(t).unwrap()[i];let mut job=o.reserve_job(t,k).unwrap();job.encode(&r,&[b;HOT_CELLS]).unwrap();o.stage(&job).unwrap();}o.commit(t).unwrap();assert_eq!(lookup.raw(&o,[0;3]),direct(&o,old_local,[0;3]));assert_eq!(old_local.anchor(),base);
}
fn check_session(a:&OriginalSession<'_>,b:&RingOriginalSession<'_>){
 assert_eq!(a.pose().map(f32::to_bits),b.pose().map(f32::to_bits));assert_eq!(a.global_position().map(f64::to_bits),b.global_position().map(f64::to_bits));assert_eq!(a.frame(),b.frame());assert_eq!(a.epoch(),b.epoch());assert_eq!(a.revision(),b.revision());assert_eq!(format!("{:?}",a.counters()),format!("{:?}",b.counters()));assert_eq!(format!("{:?}",a.phase()),format!("{:?}",b.phase()));
}
#[test]fn actual_original_motion_shift_and_ray_exact(){
 let r=registry();let center=Center{x:-2,layer:-4,z:0};let f=frame(1,2,center.x,center.layer,center.z);
 let mut a=OriginalSession::new(&r,71,center,[24.5,22.5,28.5],limits(f)).unwrap();let mut b=RingOriginalSession::new(&r,71,ring_center(center),[24.5,22.5,28.5],limits(f)).unwrap();
 let d=Shift{dx:1,dy:1,dz:-1};let x=a.begin_shift(d).unwrap();let y=b.begin_shift(ring_shift(d)).unwrap();assert!(a.step(0.1,1.,1.).is_err());assert!(b.step(0.1,1.,1.).is_err());assert!(a.commit(x).is_err());assert!(b.commit(y).is_err());check_session(&a,&b);
 loop{let p=a.stage_next(x).unwrap();let q=b.stage_next(y).unwrap();assert_eq!(p,q);if !p{break}check_session(&a,&b)}a.commit(x).unwrap();b.commit(y).unwrap();check_session(&a,&b);
 let d=Shift{dx:-1,dy:-1,dz:1};let x=a.begin_shift(d).unwrap();let y=b.begin_shift(ring_shift(d)).unwrap();while a.stage_next(x).unwrap(){assert!(b.stage_next(y).unwrap())}assert!(!b.stage_next(y).unwrap());a.commit(x).unwrap();b.commit(y).unwrap();check_session(&a,&b);
 // Source terrain exact independent raw classification on all local cells,
 // negative positions, unsupported builtin raw0 handled as barrier below.
 let terrain=Terrain::new(&r,71).unwrap();let local=a.local_frame();let ext=local.extent();for x in 0..ext[0]{for yy in 0..ext[1]{for z in 0..ext[2]{let c=[x,yy,z];let[gx,gy,gz]=local.global_cell(c).unwrap();let raw=terrain.raw(gx,gy,gz);let expected=if raw==air(&r){CellKind::KnownAir}else{CellKind::KnownSolid};assert_eq!(a.cell(c),expected);assert_eq!(b.cell(c),expected);}}}
 let mut h=0x3456123abu64;
 for i in 0..20000{h=h.wrapping_mul(6364136223846793005).wrapping_add(1);let s=((h>>32)%5)as f32/2.-1.;let f=((h>>40)%5)as f32/2.-1.;let dt=(i%5+1)as f32/100.;if i%37==0{a.jump(dt,s,f).unwrap();b.jump(dt,s,f).unwrap()}else{a.step(dt,s,f).unwrap();b.step(dt,s,f).unwrap()}
   if i%17==0{let v=((h>>32)%17)as f32/32.-0.25;a.look(v,-v).unwrap();b.look(v,-v).unwrap();}
   assert_eq!(a.pose().map(f32::to_bits),b.pose().map(f32::to_bits));
   if i%4==0{let p=a.pose();let origin=[p[0],p[1]+1.62,p[2]];let d=match i%6{0=>[1.,0.,0.],1=>[-1.,0.,0.],2=>[0.,1.,0.],3=>[0.,-1.,0.],4=>[0.,0.,1.],_=>[0.,0.,-1.]};assert_eq!(ray_a(&a,origin,d,5.),ray_b(&b,origin,d,5.));}
 }check_session(&a,&b);
 // Same supported pose after real far teleport, stale map must be replaced.
 let target=Center{x:1_874_999,layer:-64,z:-1_874_999};let t=a.begin_teleport(target,[24.5,25.5,28.5]).unwrap();let u=b.begin_teleport(ring_center(target),[24.5,25.5,28.5]).unwrap();while a.stage_next(t).unwrap(){assert!(b.stage_next(u).unwrap())}assert!(!b.stage_next(u).unwrap());a.commit(t).unwrap();b.commit(u).unwrap();check_session(&a,&b);a.step(0.1,1.,-1.).unwrap();b.step(0.1,1.,-1.).unwrap();check_session(&a,&b);
}
#[test]fn exact_read_only_barrier_and_axis_ray_oracle(){
 let r=registry();let a=air(&r);let b=rock(&r);let f=frame(1,3,-3,-4,-5);let base=LocalFrame::from_frame(f).anchor();
 let field=|g:[i32;3]|{let c=std::array::from_fn::<_,3,_>(|i|g[i]-base[i]);if c==[16,16,16]{b}else if c==[32,32,32]{0}else{a}};
 let x=WindowSession::new(init(&r,f,field),[8.5,8.5,8.5]).unwrap();let y=RingWindowSession::new(init(&r,f,field),[8.5,8.5,8.5]).unwrap();
 for c in [[16,16,16],[32,32,32],[-1,0,0],[0,0,0],[48,32,32],[0,48,0]]{
   let exp=LocalFrame::from_frame(f).global_cell(c).map_or(CellKind::Barrier,|g|truth(field(g),&r));assert_eq!(x.cell(c),exp);assert_eq!(y.cell(c),exp);
 }
 // Axis steps known exact world cells, includes all three seams with
 // positive/negative traversal and an unsupported raw code as blocker.
 for target in [[16,16,16],[32,32,32]]{for axis in 0..3{for sign in [-1,1]{
   let mut start=target.map(|v|v as f32+0.5);start[axis]-=sign as f32*2.;let mut dir=[0.;3];dir[axis]=sign as f32;
   let mut before=target;before[axis]-=sign;let exp=if target==[16,16,16]{Some((target,Some(before)))}else{None};
   assert_eq!(x.diagnostic_ray(start,dir,5.),exp);assert_eq!(y.diagnostic_ray(start,dir,5.),exp);
 }}}
}
