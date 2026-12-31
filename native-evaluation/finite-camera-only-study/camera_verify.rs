#![allow(dead_code)]
include!("modules.rs");
include!("math_routes.rs");
use std::io::{self,Write};
fn u64w(w:&mut impl Write,x:u64){w.write_all(&x.to_le_bytes()).unwrap()}
fn u32w(w:&mut impl Write,x:u32){w.write_all(&x.to_le_bytes()).unwrap()}
fn pose(o:&original::OriginalSession)->[u32;6]{o.pose().map(f32::to_bits)}
fn raw_digest(o:&original::OriginalSession)->u64{
 let mut d=0u64;for k in o.frame().keys(){let v=o.view(k).unwrap();for &c in v.cells{d=mix(d,c as u64)}for n in [v.stamp.generation,v.stamp.revision,v.stamp.metadata_revision,v.stamp.payload_tag as u64]{d=mix(d,n)}}d
}
fn record(w:&mut impl Write,o:&original::OriginalSession){
 for x in pose(o){u32w(w,x)}for x in [o.revision(),o.epoch(),raw_digest(o)]{u64w(w,x)}
 w.write_all(format!("{:?}/{:?}/{:?}",o.center(),o.phase(),o.counters()).as_bytes()).unwrap();w.write_all(&[0]).unwrap();
}
fn expected_look(o:&mut original::OriginalSession,lx:f32,ly:f32){
 let before=pose(o);let rev=o.revision();let raw=raw_digest(o);let epoch=o.epoch();let center=o.center();let mut c=o.counters();
 o.look(lx,ly).unwrap();let after=pose(o);assert_eq!(after[..3],before[..3]);assert_eq!(after[5],before[5]);
 let finite=|v:f32|if v.is_finite(){v}else{0.0};
 let yaw=(f32::from_bits(before[3])+finite(lx).clamp(-3.142,3.142)).rem_euclid(std::f32::consts::TAU);
 let pitch=(f32::from_bits(before[4])-finite(ly).clamp(-3.142,3.142)).clamp(-1.54,1.54);
 // NaN payloads are unspecified in Rust generally; whole raw output is
 // still compared exactly on tested A/Q same host. Assert class here.
 for (x,y) in [(after[3],yaw),(after[4],pitch)]{if y.is_nan(){assert!(f32::from_bits(x).is_nan())}else{assert_eq!(x,y.to_bits())}}
 assert_eq!(o.revision(),rev+1);assert_eq!(o.epoch(),epoch);assert_eq!(o.center(),center);assert_eq!(raw_digest(o),raw);
 c.steps=c.steps.saturating_add(1);c.look_requests=c.look_requests.saturating_add(1);assert_eq!(o.counters(),c);
}
fn refused(o:&mut original::OriginalSession,e:original::SessionError){
 let p=pose(o);let r=o.revision();let raw=raw_digest(o);let ph=o.phase();let epoch=o.epoch();let mut c=o.counters();
 assert_eq!(o.look(f32::NAN,f32::INFINITY),Err(e));assert_eq!(pose(o),p);assert_eq!(o.revision(),r);assert_eq!(raw_digest(o),raw);assert_eq!(o.epoch(),epoch);assert_eq!(o.phase(),ph);
 c.refusals=c.refusals.saturating_add(1);assert_eq!(o.counters(),c);
}
fn main(){
 let r=registry();let p=pack();let out=io::stdout();let mut w=io::BufWriter::new(out.lock());
 // Actual direct OriginalSession, settled ground then zero-dt jump.
 let mut o=original::OriginalSession::new(&r,u32::try_from(SEED).unwrap(),CENTER,FEET,BUDGET).unwrap();
 for _ in 0..60{o.step(0.016,0.,0.).unwrap()}
 // Exactly representable X/Z quarter-cell coordinates for checked
 // signed rebase (the original 8.2 can correctly refuse Precision).
 o.teleport_current([8.25,o.pose()[1],12.25]).unwrap();
 o.jump(0.,0.,0.).unwrap();
 assert_eq!(o.pose()[5].to_bits(),7.6f32.to_bits());record(&mut w,&o);
 // Camera-only does not alter any ground/vertical velocity, resident
 // raw content, owner epoch, dirty/metadata stamps or counters except
 // original step/look. Raw float and signed-zero angle delta cases.
 for i in 0..512{expected_look(&mut o,sample_input(i),sample_input(i*7+1));record(&mut w,&o)}
 let t=o.begin_shift(original::Shift{dx:-1,dy:0,dz:0}).unwrap();
 refused(&mut o,original::SessionError::Pending);record(&mut w,&o);
 assert!(o.stage_next(t).unwrap());refused(&mut o,original::SessionError::Pending);record(&mut w,&o);
 o.cancel(t).unwrap();expected_look(&mut o,0.01,-0.02);record(&mut w,&o);
 let t=o.begin_shift(original::Shift{dx:-1,dy:0,dz:0}).unwrap();let global=o.global_position().map(f64::to_bits);
 while o.stage_next(t).unwrap(){}o.commit(t).unwrap();assert_eq!(o.global_position().map(f64::to_bits),global);
 expected_look(&mut o,0.,-0.);record(&mut w,&o);
 // Pending refusal wins revision exhaustion, no camera/state mutation.
 let t=o.begin_shift(original::Shift{dx:1,dy:0,dz:0}).unwrap();o.camera_oracle_revision(u64::MAX);
 refused(&mut o,original::SessionError::Pending);record(&mut w,&o);o.cancel(t).unwrap();
 o.camera_oracle_revision(u64::MAX-1);let mut c=o.counters();c.steps=u64::MAX;c.look_requests=u64::MAX;c.refusals=u64::MAX-1;o.camera_oracle_counters(c);
 expected_look(&mut o,0.5,-0.2);assert_eq!(o.revision(),u64::MAX);
 refused(&mut o,original::SessionError::Revision);assert_eq!(o.counters().refusals,u64::MAX);record(&mut w,&o);
 // Test-only invalid raw position/yaw/pitch (production owner pose is
 // valid). The original zero-dt action0 look never queried world,
 // ground, moved or normalized position; Q must preserve raw bits.
 let mut o=original::OriginalSession::new(&r,u32::try_from(SEED).unwrap(),CENTER,FEET,BUDGET).unwrap();let mut invalid=0;
 for &a in &INPUTS{for &b in &INPUTS{
  let p0=[f32::from_bits(a),f32::from_bits(b),-0.0];
  o.camera_oracle_pose(p0,f32::from_bits(b),f32::from_bits(a));
  expected_look(&mut o,sample_input(invalid*7),sample_input(invalid*11+1));record(&mut w,&o);invalid+=1;
 }}
 // Actual finite authority: successful look increments only scene,
 // stale/pending leave even inner counters exact, no NWP2 byte change.
 let mut s=new(&p,&r);s.teleport_current(s.horizon(),[8.25,s.game().pose()[1],12.25]).unwrap();let h=s.horizon();let wire=s.snapshot(h).unwrap().0;let stock=s.inventory().clone();let raw=raw_digest(s.game());let before=pose(s.game());let mut c=s.game().counters();
 s.look(h,0.4,-0.2).unwrap();let next=s.horizon();assert_eq!(next.scene_revision,h.scene_revision+1);
 assert_eq!((next.owner,next.owner_epoch,next.delta_revision,next.generation),(h.owner,h.owner_epoch,h.delta_revision,h.generation));
 c.steps+=1;c.look_requests+=1;assert_eq!(s.game().counters(),c);
 assert_eq!(pose(s.game())[..3],before[..3]);assert_eq!(pose(s.game())[5],before[5]);assert_eq!(raw_digest(s.game()),raw);assert_eq!(s.inventory(),&stock);assert_eq!(s.snapshot(next).unwrap().0,wire);
 let after=pose(s.game());assert_eq!(s.look(h,1.,1.),Err(finite::Error::Stale));assert_eq!(pose(s.game()),after);assert_eq!(s.game().counters(),c);record(&mut w,s.game());
 let t=s.begin_shift(next,original::Shift{dx:-1,dy:0,dz:0}).unwrap();let c=s.game().counters();let ph=s.info();let pos=pose(s.game());
 assert_eq!(s.look(s.horizon(),f32::NAN,f32::INFINITY),Err(finite::Error::Pending));assert_eq!(s.info(),ph);assert_eq!(s.game().counters(),c);assert_eq!(pose(s.game()),pos);
 s.cancel(s.horizon(),t).unwrap();assert_eq!(s.snapshot(s.horizon()).unwrap().0,wire);record(&mut w,s.game());
 let t=s.begin_shift(s.horizon(),original::Shift{dx:-1,dy:0,dz:0}).unwrap();while s.stage_next(s.horizon(),t).unwrap(){}
 s.commit(s.horizon(),t).unwrap();assert_eq!(s.snapshot(s.horizon()).unwrap().0,wire);
 assert_eq!(s.inventory(),&stock);s.look(s.horizon(),-0.0,0.0).unwrap();record(&mut w,s.game());
 assert_eq!(s.snapshot(s.horizon()).unwrap().0,wire);w.flush().unwrap();
 eprintln!("PASS 512 direct original raw-control looks, {invalid} test-only invalid raw poses/angles, exact pending/partial/cancel/commit/revision-max/saturation/ground/vertical; finite stale and pending exact counters, current scene-only and NWP2/stock unchanged");
}
