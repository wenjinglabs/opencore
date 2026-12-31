#![allow(dead_code)]
include!("modules.rs");
use std::io::{self,Write};
fn u64w(w:&mut impl Write,x:u64){w.write_all(&x.to_le_bytes()).unwrap()}
fn u32w(w:&mut impl Write,x:u32){w.write_all(&x.to_le_bytes()).unwrap()}
fn i32w(w:&mut impl Write,x:i32){w.write_all(&x.to_le_bytes()).unwrap()}
fn state(w:&mut impl Write,s:&Session,full:bool){
 let g=s.game();let h=s.horizon();assert_eq!(h.owner,g.owner_id());
 for x in [h.owner_epoch,h.scene_revision,h.delta_revision,h.generation]{u64w(w,x)}
 for x in g.pose(){u32w(w,x.to_bits())}for x in g.global_position(){u64w(w,x.to_bits())}
 let inf=s.info();u64w(w,inf.opened_generation);w.write_all(&[u8::from(inf.dirty)]).unwrap();u64w(w,inf.inventory_revision);
 if full{
  let c=g.center();for x in [c.x,c.layer,c.z]{i32w(w,x)}
  for k in g.frame().keys(){let v=g.view(k).unwrap();assert_eq!(v.stamp.owner_id,h.owner);for x in [k.x,k.y,k.z]{i32w(w,x)}
   for x in [v.stamp.generation,v.stamp.revision,v.stamp.metadata_revision]{u64w(w,x)}w.write_all(&[u8::from(v.stamp.dirty),u8::from(v.stamp.pinned)]).unwrap();u32w(w,v.stamp.payload_tag);for &x in v.cells{w.write_all(&x.to_le_bytes()).unwrap();}
  }
  let wire=s.snapshot(h).unwrap().0;u64w(w,wire.len()as u64);w.write_all(&wire).unwrap();
  let budget=g.budget();let m=g.owner_memory();
  for x in [budget.current_bytes,budget.current_slots,budget.current_jobs,budget.peak_bytes,budget.peak_slots,budget.peak_jobs,m.resident_payloads,m.staged_payloads,m.resident_bytes,m.staged_bytes,m.peak_retained_bytes,m.peak_reserved_payloads,m.peak_reserved_bytes,m.metadata_bytes,m.peak_metadata_bytes]{u64w(w,x as u64)}
 }
}
fn old_box(w:&adapter::WindowSession,min:[i32;3],max:[i32;3])->bool{
 for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{
  if w.cell([x,y,z])!=controller::CellKind::KnownAir{return true}
 }}}false
}
fn verify_boxes(w:&adapter::WindowSession)->usize{
 let mut n=0;
 // Exhaust all small inclusive body-sized boxes including each side of
 // local x/y/z section seams and exterior. Empty case scalar no loop.
 for x in -1..49{for y in -1..33{for z in -1..49{
  for dx in 0..2{for dy in 0..3{for dz in 0..2{
   let lo=[x,y,z];let hi=[x+dx,y+dy,z+dz];
   assert_eq!(old_box(w,lo,hi),w.study_collision_box(lo,hi),"box {lo:?}..{hi:?}");n+=1;
  }}}
 }}}
 for (lo,hi)in [([1,1,1],[0,1,1]),([1,1,1],[1,0,1]),([1,1,1],[1,1,0]),([-1,-1,-1],[-2,-2,-2]),([0,0,0],[15,15,15]),([16,16,16],[31,31,31]),([14,14,14],[17,17,17]),([-3,0,0],[0,5,5])]{assert_eq!(old_box(w,lo,hi),w.study_collision_box(lo,hi));n+=1;}
 n
}
fn unsupported_owner(r:&Registry)->adapter::WindowSession<'_>{
 // Actual bounded owner, no injected stamp bypass; raw code0 exists in
 // registry but is unsupported in original game policy. Keep valid pose
 // in a clear center and include signed far section anchors.
 let f=owner::Frame::new(owner::Shape::new(1,2).unwrap(),1_874_999,-1_874_999,-64).unwrap();
 let air=r.parse_line(adapter::ORIGINAL[0]).unwrap().raw();let solid=r.parse_line(adapter::ORIGINAL[3]).unwrap().raw();
 let base=owner::Key{x:1_874_998,y:-64,z:-1_875_000};
 let o=owner::BudgetedOwner::new_original(r,f,BUDGET,|k,out|{
  for(i,v)in out.iter_mut().enumerate(){
   let x=(k.x-base.x)*16+(i%16)as i32;let y=(k.y-base.y)*16+(i/256)as i32;let z=(k.z-base.z)*16+((i/16)%16)as i32;
   *v=if (20..=28).contains(&x)&&(16..=26).contains(&y)&&(20..=28).contains(&z){air}else if (x+3*y+5*z).rem_euclid(17)==0{0}else if (x+7*y+11*z).rem_euclid(19)==0{solid}else{air}
  }
 }).unwrap();
 adapter::WindowSession::new(o,[24.5,20.001,24.5]).unwrap()
}
fn main(){
 let r=registry();let p=pack();let stdout=io::stdout();let mut w=io::BufWriter::new(stdout.lock());let mut boxes=0;let mut controls=0;
 // Full original finite per-operation pose bits and revision histories.
 for route in ROUTES{
  let mut s=prepared(&p,&r,route);w.write_all(route.as_bytes()).unwrap();state(&mut w,&s,true);
  for i in 0..10000{control(&mut s,route,i);state(&mut w,&s,false);controls+=1}
  state(&mut w,&s,true);if route=="idle"||route=="edited"{boxes+=verify_boxes(s.game().window());}
 }
 // Same exact body reads against actual unsupported raw values & far
 // signed anchors. A real owner and same LocalFrame, no candidate cache.
 {let world=unsupported_owner(&r);assert_eq!(world.cell([0,0,0]),controller::CellKind::Barrier);assert!(world.study_collision_box([0,0,0],[0,0,0]));boxes+=verify_boxes(&world);}
 // Actual clean transition and commit to changed signed frame, then body
 // reading and exact staged-cancel semantics. New scene retains all checks.
 let mut s=new(&p,&r);let old=s.horizon();let t=s.begin_teleport(old,Center{x:-2,layer:-2,z:-1},FEET).unwrap();
 assert!(s.stage_next(s.horizon(),t).unwrap());assert_eq!(s.step(s.horizon(),0.016,1.,0.),Err(finite::Error::Pending));s.cancel(s.horizon(),t).unwrap();
 state(&mut w,&s,true);
 let t=s.begin_teleport(s.horizon(),Center{x:-2,layer:-2,z:-1},FEET).unwrap();while s.stage_next(s.horizon(),t).unwrap(){}s.commit(s.horizon(),t).unwrap();boxes+=verify_boxes(s.game().window());
 state(&mut w,&s,true);
 // Exact real pack craft/place/remove then fresh checked NWP2 reopen.
 let mut s=new(&p,&r);edited(&mut s,&p);state(&mut w,&s,true);
 aim_left(&mut s);let removed=s.remove_ray_no_drop(s.horizon()).unwrap();u64w(&mut w,u64::from(removed.is_some()));
 let bytes=s.snapshot(s.horizon()).unwrap().0;state(&mut w,&s,true);
 let q=Session::load(&p,&r,SEED,WORLD,CENTER,FEET,BUDGET,generator::limits(delta::MAX_ENTRIES).unwrap(),&bytes).unwrap();state(&mut w,&q,true);boxes+=verify_boxes(q.game().window());
 w.flush().unwrap();eprintln!("PASS {controls} exact per-control states, {boxes} independent body boxes incl all local seams/empty/outside/unknown/far signed/edited/reopened/moved, full raw and NWP2 bytes");
}
