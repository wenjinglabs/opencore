#![allow(dead_code)]
include!("modules.rs");
include!("math_routes.rs");
use std::io::{self,Write};
fn u64w(w:&mut impl Write,x:u64){w.write_all(&x.to_le_bytes()).unwrap()}
fn u32w(w:&mut impl Write,x:u32){w.write_all(&x.to_le_bytes()).unwrap()}
fn bits(w:&mut impl Write,x:f32){u32w(w,x.to_bits())}
fn actual_state(w:&mut impl Write,s:&Session,full:bool){
 let g=s.game();let h=s.horizon();assert_eq!(h.owner,g.owner_id());
 for x in [h.owner_epoch,h.scene_revision,h.delta_revision,h.generation]{u64w(w,x)}
 for x in g.pose(){bits(w,x)}for x in g.global_position(){u64w(w,x.to_bits())}
 let inf=s.info();u64w(w,inf.opened_generation);w.write_all(&[u8::from(inf.dirty)]).unwrap();u64w(w,inf.inventory_revision);
 if full{
  let c=g.center();for x in [c.x,c.layer,c.z]{u32w(w,x as u32)}
  let counts=g.counters();
  w.write_all(format!("{counts:?}").as_bytes()).unwrap();w.write_all(&[0]).unwrap();
  for k in g.frame().keys(){let v=g.view(k).unwrap();assert_eq!(v.stamp.owner_id,h.owner);for x in [k.x,k.y,k.z]{u32w(w,x as u32)}
   for x in [v.stamp.generation,v.stamp.revision,v.stamp.metadata_revision]{u64w(w,x)}
   w.write_all(&[u8::from(v.stamp.dirty),u8::from(v.stamp.pinned)]).unwrap();u32w(w,v.stamp.payload_tag);
   for &x in v.cells{w.write_all(&x.to_le_bytes()).unwrap();}
  }
  let wire=s.snapshot(h).unwrap().0;u64w(w,wire.len()as u64);w.write_all(&wire).unwrap();
  let b=g.budget();let m=g.owner_memory();
  for x in [b.current_bytes,b.current_slots,b.current_jobs,b.peak_bytes,b.peak_slots,b.peak_jobs,m.resident_payloads,m.staged_payloads,m.resident_bytes,m.staged_bytes,m.peak_retained_bytes,m.peak_reserved_payloads,m.peak_reserved_bytes,m.metadata_bytes,m.peak_metadata_bytes]{u64w(w,x as u64)}
 }
}
fn legacy_state(w:&mut impl Write,g:&controller::Game,changed:bool,full:bool){
 w.write_all(&[u8::from(changed)]).unwrap();for x in g.position{bits(w,x)}for x in [g.yaw,g.pitch,g.vertical_velocity()]{bits(w,x)}u64w(w,g.world.revision());w.write_all(&[g.material()]).unwrap();
 if full||changed{let v=g.world.save();u64w(w,v.len()as u64);w.write_all(&v).unwrap();for x in g.view_projection(1.0){bits(w,x)}}
}
fn main(){
 let r=registry();let p=pack();let out=io::stdout();let mut w=io::BufWriter::new(out.lock());let mut n=0;
 for route in ALL_ROUTES{
  let mut s=prepared(&p,&r,route);w.write_all(route.as_bytes()).unwrap();actual_state(&mut w,&s,true);
  for i in 0..10000{control_full(&mut s,route,i);actual_state(&mut w,&s,i%2000==1999);n+=1}
  eprintln!("ACTUAL,{route},10000,{:016x}",state_digest(&s));
 }
 // Exact zero-dt jump/action contract on legacy real world. Create a
 // fixed clear ray with known block in front; targeted place/remove.
 let mut g=controller::Game::new(41);
 assert!(g.step_shared(0.,0.,0.,0.,0.,4).is_ok());
 assert_eq!(g.vertical_velocity().to_bits(),7.6f32.to_bits());
 legacy_state(&mut w,&g,false,true);
 g.position=[16.5,8.,16.5];g.yaw=0.;g.pitch=0.;
 for z in 13..=16{g.world.set(16,9,z,0);}assert!(g.world.set(16,9,13,3));
 let before=g.world.revision();let place=g.step_shared(-0.0,f32::NAN,f32::INFINITY,0.,-0.,2).unwrap();
 assert!(place);assert_eq!(g.world.get(16,9,14),g.material());legacy_state(&mut w,&g,place,true);
 let remove=g.step_shared(0.,f32::NEG_INFINITY,-0.,-0.,0.,3).unwrap();
 assert!(remove);assert_eq!(g.world.get(16,9,14),0);assert!(g.world.revision()>before);legacy_state(&mut w,&g,remove,true);
 // Stable exact legacy world control sequences incl every action mask,
 // zero/signed-zero/nonfinite dt/axes/look and near-normalization boundary.
 let mut legacy=0;let mut edits=2;let mut rng=0x6b091cbd871ae532u64;
 let mut rand=||{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;rng as u32};
 for seed in [0,1,41,u32::MAX]{
  let mut g=controller::Game::new(seed);
  for i in 0..6000usize{
   let q=rand();let dt=if i%3==0{0.016}else{sample_input(i*13)};
   let sf=if i%5==0{(f32::from_bits(rand()),f32::from_bits(rand()))}else{(sample_input(i),sample_input(i/20))};
   let lx=if i%4==0{sample_input(i*7+2)}else{f32::from_bits(q)};
   let ly=if i%7==0{sample_input(i*5+1)}else{0.0};
   let act=(i%8)as u32;
   let changed=g.step_shared(dt,sf.0,sf.1,lx,ly,act).unwrap();
   edits+=usize::from(changed);legacy_state(&mut w,&g,changed,i%512==511);legacy+=1;
  }
 }
 // Public legacy Game yaw/pitch permit external raw bit assignment.
 // Keep exact original fallback for NaN/Inf yaw even with zero controls.
 // New world per initial case avoids conflating invalid-state cascades.
 let mut invalid=0;
 for yaw in [0u32,0x80000000,0x7f800000,0xff800000,0x7fc01001,0x7fa00001,0xffc01001,0x7f7fffff]{
  for pitch in [0u32,0x80000000,0x7f800000,0x7fc00000]{
   for i in 0..16usize{
    let mut g=controller::Game::new(41);g.yaw=f32::from_bits(yaw);g.pitch=f32::from_bits(pitch);
    let dt=if i%2==0{0.0}else{0.016};
    let (s,f)=if i&2==0{(0.0,-0.0)}else{(sample_input(i),sample_input(i*7))};
    let act=((i/2)%8)as u32;
    let changed=g.step_shared(dt,s,f,0.,-0.,act).unwrap();
    legacy_state(&mut w,&g,changed,true);invalid+=1;edits+=usize::from(changed);
   }
  }
 }
 // Mathematical normalization check: for all fixed special/boundary
 // pairs + random raw f32 inputs, original rounded sqrt>1 division
 // compared to proposed sum guard. Used normalized axes bit-exact.
 let clean=|x:f32|if x.is_finite(){x.clamp(-1.,1.)}else{0.};
 let mut norm=0;let mut rounding_one=0;
 let mut check=|a:f32,b:f32|{let(x,y)=(clean(a),clean(b));let sum=x*x+y*y;let mag=sum.sqrt();
  let old=if mag>1.0{(x/mag,y/mag)}else{(x,y)};
  let new=if sum>1.0{let m=sum.sqrt();if m>1.0{(x/m,y/m)}else{(x,y)}}else{(x,y)};
  assert_eq!((old.0.to_bits(),old.1.to_bits()),(new.0.to_bits(),new.1.to_bits()));rounding_one+=usize::from(sum>1.0&&mag==1.0);norm+=1;
 };
 for &a in &INPUTS{for &b in &INPUTS{check(f32::from_bits(a),f32::from_bits(b))}}
 for a in 0x3f350300..=0x3f350600{for b in 0x3f350300..=0x3f350600{check(f32::from_bits(a),f32::from_bits(b))}}
 for _ in 0..500000{check(f32::from_bits(rand()),f32::from_bits(rand()))}
 assert!(rounding_one>0);
 w.flush().unwrap();eprintln!("PASS actual {n} finite states (12 routes), legacy {legacy} exact controls, targeted dt0 jump/place/remove, {invalid} public raw-yaw cases, {edits} changed actions, {norm} normalization bitwise pairs incl {rounding_one} sum>1 rounded sqrt=1");
}
