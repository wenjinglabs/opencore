// SPDX-License-Identifier: Apache-2.0
//! Actual controller and Owner tests; memory-only synthetic save readback.
use super::*;
fn reg()->Registry{Registry::new(&ORIGINAL).unwrap()}
fn limits(radius:u8)->Limits{let area=(usize::from(radius)*2+1).pow(2);Limits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+MAX_BYTES}}
const START:[f32;3]=[15.5,1.01,13.5];
const SEED:i32=2027;
const WORLD:[u8;16]=[0x53;16];
fn start()->Frame{Frame::new(Key{x:-1,z:-1},1,0).unwrap()}
fn new<'r>(reg:&'r Registry,n:usize)->Session<'r,true>{
    Session::create(reg,start(),limits(1),generator::saveable_limits(n).unwrap(),SEED,WORLD,START).unwrap()
}
fn aim(s:&mut Session<'_,true>){
    s.movement(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,false).unwrap();
    assert!(s.clear_body());s.select(7).unwrap();
}
fn pose_bits(s:&Session<'_,true>)->[u32;6]{let(p,y,q,v)=s.pose();[p[0],p[1],p[2],y,q,v].map(f32::to_bits)}
fn owner_state(s:&Session<'_,true>)->Vec<(Key,Entry,[u16;CELLS])>{
    let c=s.frame().center();let r=i32::from(s.frame().radius);let mut out=Vec::new();
    for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{let k=Key{x,z};out.push((k,s.entry(k).unwrap(),*s.view(k).unwrap().cells));}}out
}
fn exact_delta(s:&Session<'_,true>)->Vec<u8>{s.prepare_save(s.delta_revision()).unwrap().bytes().to_vec()}
fn raw_id(s:&Session<'_,true>,k:delta::Key)->u8{
    let v=s.view(Key{x:k.x,z:k.z}).unwrap();
    s.game.world.policy.ids.iter().position(|&r|r==v.cells[k.cell as usize]).unwrap()as u8
}
#[test]fn actual_ray_place_remove_negative_seam_save_reopen(){
    let r=reg();let mut s=new(&r,64);aim(&mut s);
    let placement=delta::Key{x:0,z:-1,cell:1+16*13+256*2};
    let target=delta::Key{x:0,z:-1,cell:2+16*13+256*2};
    assert_eq!(generator::base(s.delta_identity(),placement),0);
    assert_eq!(generator::base(s.delta_identity(),target),5);
    let old=s.entry(Key{x:0,z:-1}).unwrap().stamp;let before=pose_bits(&s);
    let a=s.edit_ray(1,2).unwrap().unwrap();assert_eq!((a.key,a.before,a.after,a.delta_revision),(placement,0,7,2));
    assert_eq!(a.owner_stamp.revision,old.revision+1);assert_eq!(raw_id(&s,placement),7);
    assert_eq!(s.delta_entries().len(),1);assert!(s.entry(old.key).unwrap().dirty);assert_eq!(pose_bits(&s),before);
    s.verify_resident().unwrap();
    let stale_plan=s.prepare_save(2).unwrap();
    let b=s.edit_ray(2,1).unwrap().unwrap();assert_eq!((b.key,b.before,b.after,b.delta_revision),(placement,7,0,3));
    assert_eq!(raw_id(&s,placement),0);assert!(s.delta_entries().is_empty());assert!(s.entry(old.key).unwrap().dirty);
    assert_eq!(s.can_close(),Err(Error::Dirty));let states=owner_state(&s);
    assert_eq!(s.move_window(Key{x:0,z:-1},MoveMode::KeepPose),Err(Error::Dirty));
    assert_eq!(owner_state(&s),states);assert_eq!(pose_bits(&s),before);assert_eq!(s.frame(),start());
    assert_eq!(s.acknowledge_synthetic_readback(&stale_plan,stale_plan.bytes()),Err(Error::SaveReceipt));
    assert_eq!(owner_state(&s),states);
    let c=s.edit_ray(3,1).unwrap().unwrap();assert_eq!((c.key,c.before,c.after,c.delta_revision),(target,5,0,4));
    assert_eq!(s.delta_entries().len(),1);assert_eq!(raw_id(&s,target),0);s.verify_resident().unwrap();
    let plan=s.prepare_save(4).unwrap();let saved=plan.bytes().to_vec();
    let m=s.save_ack_memory_bound(&plan,saved.len()).unwrap();
    assert_eq!(m.plan_capacity,plan.capacity());assert_eq!(m.readback_logical_bytes,saved.len());assert_eq!(m.two_section_snapshot_bound,2*MAX_BYTES);
    assert_eq!(m.external_logical_bound,m.plan_capacity+m.readback_logical_bytes+2*MAX_BYTES);assert!(m.external_logical_bound<=MAX_ACK_EXTERNAL_LOGICAL);
    assert_eq!(m.total_logical_bound,m.owner_payload+m.owner_metadata+m.delta_backing+m.external_logical_bound);
    assert_eq!(s.save_ack_memory_bound(&plan,saved.len()+1),Err(Error::Budget));
    let dirty=owner_state(&s);let mut bad=saved.clone();bad[0]^=1;
    assert_eq!(s.acknowledge_synthetic_readback(&plan,&bad),Err(Error::SaveReceipt));
    assert_eq!(owner_state(&s),dirty);assert_eq!(s.saved_revision(),1);
    // Explicit test-only in-memory readback; NOT disk publication.
    s.acknowledge_synthetic_readback(&plan,&saved).unwrap();
    assert_eq!(s.saved_revision(),4);assert!(s.can_close().is_ok());assert!(!s.entry(old.key).unwrap().dirty);
    let pos=s.global_position();s.move_window(Key{x:0,z:-1},MoveMode::KeepPose).unwrap();assert_eq!(s.global_position(),pos);
    assert_eq!(raw_id(&s,target),0);s.verify_resident().unwrap();
    for _ in 0..3{s.movement(0.1,0.,1.,0.,0.,false).unwrap();assert!(s.clear_body())}
    assert!(s.global_position()[0]>0.);
    s.move_window(Key{x:1_874_999,z:-1_874_999},MoveMode::Teleport([8.5,1.01,8.5])).unwrap();s.verify_resident().unwrap();
    s.move_window(start().center(),MoveMode::Teleport(START)).unwrap();
    assert_eq!(raw_id(&s,target),0);assert_eq!(s.delta_revision(),4);s.verify_resident().unwrap();
    let id=s.delta_identity();let mut reopened=Session::<true>::open_checked_readback(&r,start(),limits(1),generator::saveable_limits(64).unwrap(),id,&saved,START).unwrap();
    assert_eq!(reopened.delta_revision(),4);assert_eq!(reopened.saved_revision(),4);assert_eq!(raw_id(&reopened,target),0);reopened.verify_resident().unwrap();
    // Even same identity/revision/bytes from another process window owner
    // cannot be acknowledged with a foreign sealed in-process plan.
    assert_eq!(reopened.acknowledge_synthetic_readback(&plan,&saved),Err(Error::SaveReceipt));
    let fresh=reopened.prepare_save(4).unwrap();assert_eq!(fresh.bytes(),saved);
    assert!(reopened.can_close().is_ok());
}
#[test]fn stale_cap_and_actual_owner_failure_drop_prepared(){
    let r=reg();let mut s=new(&r,1);aim(&mut s);
    let states=owner_state(&s);let bytes=exact_delta(&s);let pose=pose_bits(&s);
    assert_eq!(s.edit_ray(0,2),Err(Error::Delta(delta::Error::Stale)));
    assert_eq!(s.edit_ray(1,3),Err(Error::Action));assert_eq!(owner_state(&s),states);assert_eq!(exact_delta(&s),bytes);assert_eq!(pose_bits(&s),pose);
    // Actual wrong-owner stale stamp reaches Owner after delta growth prepared.
    // Only private test can supply a foreign stamp; gameplay uses current view.
    let foreign=new(&r,1);let k=Key{x:0,z:-1};let stamp=foreign.entry(k).unwrap().stamp;
    let i=1+16*13+256*2;assert_eq!(raw_id(&s,delta::Key{x:k.x,z:k.z,cell:i as u16}),0);
    assert_eq!(s.game.world.apply_checked(stamp,k,i,0,7,1),Err(Error::Owner(owner::Error::Stale)));
    assert_eq!(s.delta_backing(),0);assert_eq!(owner_state(&s),states);assert_eq!(exact_delta(&s),bytes);
    // Actual place reaches entry cap1. Another deliberate ray aimed at floor
    // hits distinct cell, preflight refuses before any owner edit.
    let a=s.edit_ray(1,2).unwrap().unwrap();assert_eq!(s.delta_entries().len(),1);
    s.movement(0.,0.,0.,0.,1.3,false).unwrap();
    let states=owner_state(&s);let bytes=exact_delta(&s);let cap=s.delta_backing();let pose=pose_bits(&s);
    assert_eq!(s.edit_ray(2,1),Err(Error::Delta(delta::Error::Budget)));
    assert_eq!(s.delta_revision(),2);assert_eq!(s.delta_backing(),cap);assert_eq!(owner_state(&s),states);assert_eq!(exact_delta(&s),bytes);assert_eq!(pose_bits(&s),pose);
    // Same-session stale owner stamp after successful edit, exact delta
    // before/current verified, then owner refuses and staged plan aborts.
    let mut t=new(&r,8);aim(&mut t);let stale=t.entry(k).unwrap().stamp;
    t.edit_ray(1,2).unwrap().unwrap();let old=owner_state(&t);let bytes=exact_delta(&t);
    let floor_before=raw_id(&t,delta::Key{x:k.x,z:k.z,cell:0});
    assert_ne!(floor_before,0);
    assert_eq!(t.game.world.apply_checked(stale,k,0,floor_before,0,2),Err(Error::Owner(owner::Error::Stale)));
    assert_eq!(owner_state(&t),old);assert_eq!(exact_delta(&t),bytes);
    assert_eq!(raw_id(&s,a.key),7);s.verify_resident().unwrap();
}
#[test]fn zero_cap_and_identity_guard(){
    let r=reg();let mut s=new(&r,0);aim(&mut s);let old=owner_state(&s);
    assert_eq!(s.edit_ray(1,2),Err(Error::Delta(delta::Error::Budget)));
    assert_eq!(s.delta_revision(),1);assert_eq!(s.saved_revision(),1);assert_eq!(s.delta_backing(),0);assert_eq!(owner_state(&s),old);
    let plan=s.prepare_save(1).unwrap();
    let mut id=s.delta_identity();id.generator[0]^=1;
    assert!(matches!(Session::<true>::open_checked_readback(&r,start(),limits(1),generator::saveable_limits(0).unwrap(),id,plan.bytes(),START),Err(Error::Delta(delta::Error::Identity))));
    assert!(matches!(Session::<true>::create(&r,start(),limits(1),delta::Limits{entries:8,peak_backing:1},SEED,WORLD,START),Err(Error::Delta(delta::Error::Budget))));
    let foreign=Registry::new(&[ORIGINAL[0],ORIGINAL[1],ORIGINAL[2],ORIGINAL[3],ORIGINAL[4],ORIGINAL[5],ORIGINAL[6],ORIGINAL[7],"example:extra"]).unwrap();
    assert!(matches!(Session::<true>::create(&foreign,start(),limits(1),generator::saveable_limits(8).unwrap(),SEED,WORLD,START),Err(Error::Delta(delta::Error::Identity))));
    assert!(matches!(Session::<true>::create(&r,Frame::new(Key{x:0,z:0},1,1).unwrap(),limits(1),generator::saveable_limits(8).unwrap(),SEED,WORLD,START),Err(Error::Coordinate)));
}
#[test]fn independent_materialization_every_generated_cell(){
    let r=reg();
    for (seed,center)in [(0,Key{x:-1,z:0}),(i32::MIN,Key{x:-1_874_999,z:1_874_999}),(i32::MAX,Key{x:1_874_999,z:-1_874_999})]{
        let f=Frame::new(center,1,0).unwrap();
        let s=Session::<true>::create(&r,f,limits(1),generator::saveable_limits(32).unwrap(),seed,WORLD,[8.5,1.01,8.5]).unwrap();
        for x in center.x-1..=center.x+1{for z in center.z-1..=center.z+1{
            let m=s.materialize(Key{x,z}).unwrap();let v=s.view(Key{x,z}).unwrap();
            for i in 0..CELLS{let gx=x*16+(i%16)as i32;let gy=(i/256)as i32;let gz=z*16+((i/16)%16)as i32;
                let expected=generator::generated_id(seed,gx,gy,gz);
                assert_eq!(m[i],expected as u8);assert_eq!(r.canonical(r.from_raw(v.cells[i]).unwrap()),Some(ORIGINAL[expected]));
            }
        }}s.verify_resident().unwrap();
    }
}

#[test]fn exact_action_only_tiny_negative_yaw_no_normalization(){
    let r=reg();let f=start();
    // Tiny negative yaw under the existing movement normalizer rounds to
    // exactly TAU, not zero. Deliberate ray-only actions must preserve bits.
    for tiny in [-f32::MIN_POSITIVE,-f32::from_bits(1)]{
        let mut miss=Session::<true>::create(&r,f,limits(1),generator::saveable_limits(4).unwrap(),SEED,WORLD,[8.5,1.01,8.5]).unwrap();
        miss.movement(0.,0.,0.,tiny,-0.24,false).unwrap();
        assert_eq!(miss.pose().1.to_bits(),std::f32::consts::TAU.to_bits());
        let pose=pose_bits(&miss);let old=owner_state(&miss);let bytes=exact_delta(&miss);
        assert_eq!(miss.edit_ray(1,1),Ok(None));
        assert_eq!(miss.edit_ray(1,2),Ok(None));
        assert_eq!(pose_bits(&miss),pose);assert_eq!(owner_state(&miss),old);assert_eq!(exact_delta(&miss),bytes);
        let mut capped=Session::<true>::create(&r,f,limits(1),generator::saveable_limits(0).unwrap(),SEED,WORLD,[8.5,1.01,8.5]).unwrap();
        capped.movement(0.,0.,0.,tiny,1.3,false).unwrap();
        assert_eq!(capped.pose().1.to_bits(),std::f32::consts::TAU.to_bits());
        let pose=pose_bits(&capped);let old=owner_state(&capped);let bytes=exact_delta(&capped);
        assert_eq!(capped.edit_ray(1,1),Err(Error::Delta(delta::Error::Budget)));
        assert_eq!(pose_bits(&capped),pose);assert_eq!(owner_state(&capped),old);assert_eq!(exact_delta(&capped),bytes);
        let mut hit=Session::<true>::create(&r,f,limits(1),generator::saveable_limits(4).unwrap(),SEED,WORLD,[8.5,1.01,8.5]).unwrap();
        hit.movement(0.,0.,0.,tiny,1.3,false).unwrap();let pose=pose_bits(&hit);
        let receipt=hit.edit_ray(1,1).unwrap().unwrap();assert!(receipt.before>0);assert_eq!(receipt.after,0);
        assert_eq!(pose_bits(&hit),pose);hit.verify_resident().unwrap();
    }
}
#[test]fn frozen_old_controller_and_extracted_step_exact_replay(){
    use crate::{old_controller,controller};
    let mut old=old_controller::Game::new(0x125a);let mut new=controller::Game::new(0x125a);
    let mut rng=0x90f1daca_u32;fn rand(r:&mut u32)->u32{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;*r}
    let val=|x:u32|((x%2001)as f32-1000.)/1000.;
    for i in 0..100_000{
        let dt=if i%71==0{f32::NAN}else{((rand(&mut rng)%101)as f32)/1000.};
        let s=val(rand(&mut rng));let f=val(rand(&mut rng));let yaw=if i%31==0{-f32::MIN_POSITIVE}else{val(rand(&mut rng))*0.2};
        let pitch=if i%43==0{f32::INFINITY}else{val(rand(&mut rng))*0.15};
        let action=rand(&mut rng)%8;let mat=(rand(&mut rng)%6+1)as i32;
        assert_eq!(old.select_material(mat),new.select_material(mat));
        old.step(dt,s,f,yaw,pitch,action);new.step(dt,s,f,yaw,pitch,action);
        assert_eq!([old.position[0],old.position[1],old.position[2],old.yaw,old.pitch,old.vertical_velocity()].map(f32::to_bits),[new.position[0],new.position[1],new.position[2],new.yaw,new.pitch,new.vertical_velocity()].map(f32::to_bits));
        assert_eq!(old.world.revision(),new.world.revision());
        if i%64==0{assert_eq!(old.world.save(),new.world.save());assert_eq!(old.view_projection(1.5).map(f32::to_bits),new.view_projection(1.5).map(f32::to_bits));}
    }
    assert_eq!(old.world.save(),new.world.save());
}

#[test]fn global_saved_revision_blocks_even_if_internal_section_flag_clean(){
    let r=reg();let mut s=new(&r,8);aim(&mut s);let e=s.edit_ray(1,2).unwrap().unwrap();
    // Private test-only simulated premature per-section flag acknowledgement.
    // It is deliberately NOT authoritative SWD1 readback and must not allow
    // move/close even if all owner flags are now clean.
    let cold=s.game.world.owner.snapshot(e.owner_stamp).unwrap();
    s.game.world.owner.acknowledge_saved(e.owner_stamp,cold.bytes()).unwrap();
    assert!(!s.entry(e.owner_stamp.key).unwrap().dirty);
    assert_eq!(s.saved_revision(),1);assert_eq!(s.delta_revision(),2);
    let pose=pose_bits(&s);let old=owner_state(&s);
    assert_eq!(s.can_close(),Err(Error::Dirty));
    assert_eq!(s.move_window(Key{x:0,z:-1},MoveMode::KeepPose),Err(Error::Dirty));
    assert_eq!(pose_bits(&s),pose);assert_eq!(owner_state(&s),old);
    let plan=s.prepare_save(2).unwrap();
    s.acknowledge_synthetic_readback(&plan,plan.bytes()).unwrap();
    assert!(s.can_close().is_ok());assert_eq!(s.saved_revision(),2);
}
