#![allow(dead_code)]
include!("modules.rs");
use std::io::{self,Write};
fn u64w(w:&mut impl Write,x:u64){w.write_all(&x.to_le_bytes()).unwrap()}
fn i32w(w:&mut impl Write,x:i32){w.write_all(&x.to_le_bytes()).unwrap()}
fn record_key(w:&mut impl Write,k:Key){for x in [k.x,k.y,k.z]{i32w(w,x)}}
fn first(frame:owner::Frame,expect:Key)->Key{
 let a=frame.keys().next().unwrap();let c=frame.first_key_oracle().unwrap();assert_eq!(a,expect);assert_eq!(c,expect);assert!(frame.contains(c));c
}
fn authority(s:&Session,generation:u64)->finite::Horizon{
 let h=s.horizon();let g=s.game();let k=g.frame().keys().next().unwrap();let owner=g.entry(k).unwrap().owner_id;
 assert_eq!(g.owner_id(),owner);assert_eq!((h.owner,h.owner_epoch,h.scene_revision,h.delta_revision,h.generation),(owner,g.epoch(),g.revision(),g.delta().unwrap().revision(),generation));h
}
fn finite_record(w:&mut impl Write,s:&Session){
 let h=s.horizon();let g=s.game();assert_eq!(h.owner,g.entry(g.frame().keys().next().unwrap()).unwrap().owner_id);
 for x in [h.owner_epoch,h.scene_revision,h.delta_revision,h.generation]{u64w(w,x)}
 for x in g.pose(){u64w(w,x.to_bits()as u64)}for x in g.global_position(){u64w(w,x.to_bits())}
 w.write_all(format!("{:?}/{:?}",g.phase(),g.counters()).as_bytes()).unwrap();w.write_all(&[0]).unwrap();
 for k in g.frame().keys(){record_key(w,k);let v=g.view(k).unwrap();assert_eq!(v.stamp.owner_id,h.owner);for x in [v.stamp.generation,v.stamp.revision,v.stamp.metadata_revision,v.stamp.payload_tag as u64]{u64w(w,x)}w.write_all(&[u8::from(v.stamp.dirty),u8::from(v.stamp.pinned)]).unwrap();for &x in v.cells{w.write_all(&x.to_le_bytes()).unwrap()}}
 if g.phase()==Phase::Ready{let wire=s.snapshot(h).unwrap().0;u64w(w,wire.len()as u64);w.write_all(&wire).unwrap();}
}
fn main(){
 let out=io::stdout();let mut w=io::BufWriter::new(out.lock());let mut shape_frames=0;let mut random_frames=0;let mut invalid=0;let mut transitions=0;let mut foreign=0;
 let mut rng=0x6af10023198ce7d2u64;let mut rand=||{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;rng};
 for rr in 0..=3u8{for hh in 1..=8u8{
  let shape=owner::Shape::new(rr,hh).unwrap();let rad=i32::from(rr);let lo=-1_875_000+rad;let hi=1_875_000-rad;let ymax=64-i32::from(hh);
  for (&x,&z) in [(&lo,&lo),(&lo,&hi),(&hi,&lo),(&hi,&hi)]{for y in [-64,ymax]{
   let f=owner::Frame::new(shape,x,z,y).unwrap();let k=first(f,Key{x:x-rad,y,z:z-rad});record_key(&mut w,k);shape_frames+=1;
   // Real checked Window metadata planner, not an imagined map.
   let tags=vec![7u32;shape.count()];let mut m=owner::Window::new(f,&tags,2*shape.count()).unwrap();assert!(m.invariant());
   let e=m.get(k).unwrap();assert_eq!(e.key,k);let id=e.owner_id;let epoch=m.epoch();assert!(id>0);
   let tx=if x==lo{x+1}else{x-1};let target=owner::Frame::new(shape,tx,z,y).unwrap();let target_first=first(target,Key{x:tx-rad,y,z:z-rad});
   let t=m.begin(target).unwrap();assert_eq!(m.frame(),f);assert_eq!(m.get(k),Some(e));assert_eq!(m.epoch(),epoch);
   let enters=m.incoming(t).unwrap().to_vec();assert!(!enters.is_empty());
   // Foreign actual planner ticket/entry with same key cannot authorize.
   let mut other=owner::Window::new(f,&tags,2*shape.count()).unwrap();let oe=other.get(k).unwrap();assert_ne!(oe.owner_id,id);
   let ft=other.begin(target).unwrap();assert_eq!(m.incoming(ft),Err(owner::Error::Stale));assert_eq!(m.stage(ft,enters[0],1),Err(owner::Error::Stale));assert_eq!(m.commit(ft),Err(owner::Error::Stale));assert_eq!(m.cancel(ft),Err(owner::Error::Stale));assert_eq!(m.edit_payload(oe,99),Err(owner::Error::Stale));foreign+=5;
   m.stage(t,enters[0],19).unwrap();assert_eq!(m.frame(),f);assert_eq!(m.get(k),Some(e));m.cancel(t).unwrap();assert_eq!(m.get(k),Some(e));assert!(m.invariant());
   let t=m.begin(target).unwrap();let enters=m.incoming(t).unwrap().to_vec();for k in enters{m.stage(t,k,21).unwrap()}m.commit(t).unwrap();
   assert_eq!(m.frame(),target);assert_eq!(m.epoch(),epoch+1);assert!(m.invariant());
   let tfirst=m.get(target_first).unwrap();assert_eq!(tfirst.owner_id,id);assert_eq!(tfirst.key,target_first);
   let n=m.edit_payload(tfirst,123).unwrap();assert_eq!(m.get(target_first),Some(n));assert_eq!(n.owner_id,id);assert!(n.dirty);assert_eq!(m.edit_payload(tfirst,99),Err(owner::Error::Stale));
   let n=m.acknowledge(n,123).unwrap();assert!(!n.dirty);assert_eq!(m.get(target_first),Some(n));assert!(m.invariant());record_key(&mut w,target_first);u64w(&mut w,m.epoch()-epoch);transitions+=1;
  }}
  for (x,z,y) in [(i32::MIN,0,0),(i32::MAX,0,0),(0,i32::MIN,0),(0,i32::MAX,0),(0,0,i32::MIN),(0,0,i32::MAX),(lo-1,0,0),(hi+1,0,0),(0,lo-1,0),(0,hi+1,0),(0,0,-65),(0,0,ymax+1)]{assert_eq!(owner::Frame::new(shape,x,z,y),Err(owner::Error::Bounds));invalid+=1}
  for _ in 0..4096{let span=(hi-lo+1)as u64;let x=lo+(rand()%span)as i32;let z=lo+(rand()%span)as i32;let y=-64+(rand()%((ymax+65)as u64))as i32;let f=owner::Frame::new(shape,x,z,y).unwrap();record_key(&mut w,first(f,Key{x:x-rad,y,z:z-rad}));random_frames+=1;}
 }}
 // Actual finite authority on real owner, not only metadata.
 let r=registry();let p=pack();let mut s=new(&p,&r);
 s.teleport_current(s.horizon(),[8.25,s.game().pose()[1],12.25]).unwrap();let h=authority(&s,1);let wire=s.snapshot(h).unwrap().0;let initial=state_digest(&s);let c=s.game().counters();let phase=s.info();
 let mut stale_checks=0;
 for i in 0..5{
  let mut bad=h;match i{0=>bad.owner^=u64::MAX,1=>bad.owner_epoch^=u64::MAX,2=>bad.scene_revision^=u64::MAX,3=>bad.delta_revision^=u64::MAX,_=>bad.generation^=u64::MAX}
  assert_eq!(s.step(bad,0.016,1.,0.),Err(finite::Error::Stale));assert_eq!(s.look(bad,0.1,-0.2),Err(finite::Error::Stale));assert_eq!(s.jump(bad,0.,0.,0.),Err(finite::Error::Stale));assert_eq!(s.craft_named(bad,RECIPE),Err(finite::Error::Stale));assert_eq!(s.snapshot(bad),Err(finite::Error::Stale));stale_checks+=5;
  assert_eq!(state_digest(&s),initial);assert_eq!(s.info(),phase);assert_eq!(s.game().counters(),c);assert_eq!(s.snapshot(h).unwrap().0,wire);
 }
 let other=new(&p,&r);let oh=other.horizon();assert_ne!(oh.owner,h.owner);assert_eq!(s.step(oh,0.016,1.,0.),Err(finite::Error::Stale));assert_eq!(state_digest(&s),initial);foreign+=1;finite_record(&mut w,&s);
 let t=s.begin_shift(h,original::Shift{dx:-1,dy:0,dz:0}).unwrap();let hp=authority(&s,1);assert_eq!(hp.owner,h.owner);let p0=s.game().pose().map(f32::to_bits);let c=s.game().counters();
 assert_eq!(s.step(hp,0.016,1.,0.),Err(finite::Error::Pending));assert_eq!(s.look(hp,1.,1.),Err(finite::Error::Pending));assert_eq!(s.game().pose().map(f32::to_bits),p0);assert_eq!(s.game().counters(),c);
 assert!(s.stage_next(hp,t).unwrap());assert_eq!(authority(&s,1),hp);finite_record(&mut w,&s);
 s.cancel(hp,t).unwrap();assert_eq!(s.snapshot(s.horizon()).unwrap().0,wire);
 let t=s.begin_shift(s.horizon(),original::Shift{dx:-1,dy:0,dz:0}).unwrap();while s.stage_next(s.horizon(),t).unwrap(){}s.commit(s.horizon(),t).unwrap();
 let hn=authority(&s,1);assert_eq!(hn.owner,h.owner);assert_ne!(hn.owner_epoch,h.owner_epoch);assert_eq!(s.step(h,0.016,1.,0.),Err(finite::Error::Stale));assert_eq!(s.snapshot(hn).unwrap().0,wire);finite_record(&mut w,&s);
 s.craft_named(hn,RECIPE).unwrap();let hc=authority(&s,2);assert_eq!(hc.owner,h.owner);assert_eq!(s.look(hn,0.,0.),Err(finite::Error::Stale));finite_record(&mut w,&s);
 let mut e=new(&p,&r);let eh=authority(&e,1);edited(&mut e,&p);let en=authority(&e,3);assert_eq!(eh.owner,en.owner);assert_eq!(e.step(eh,0.016,1.,0.),Err(finite::Error::Stale));finite_record(&mut w,&e);
 w.flush().unwrap();
 eprintln!("PASS all32 shapes, {shape_frames} extreme valid frame/checked Window transitions {transitions}, {random_frames} random signed frames, {invalid} invalid i32/domain refusals, {foreign} foreign ticket/entry/horizon refusals, {stale_checks} field-by-field stale checks, actual finite pending/commit/cancel/craft/place owner authority and exact state");
}
