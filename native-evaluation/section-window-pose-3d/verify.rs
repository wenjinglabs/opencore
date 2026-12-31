// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;
use owner::{Registry,Frame,Shape,Key,BudgetedOwner,BudgetLimits,Ticket,HOT_BYTES,HOT_CELLS,WIRE_BYTES};
use adapter::{WindowSession,MoveMode,ORIGINAL};
#[cfg(test)]use owner::{BudgetError,OwnerError,codec::{ColdSection,self}};
#[cfg(test)]use adapter::{LocalFrame,TransitionError,Walker};
#[cfg(test)]use controller::CellKind;
fn registry()->Registry{
    let mut lines=ORIGINAL.to_vec();lines.push("native_demo:unsupported");Registry::new(&lines).unwrap()
}
fn frame(rad:u8,h:u8,x:i32,y:i32,z:i32)->Frame{Frame::new(Shape::new(rad,h).unwrap(),x,z,y).unwrap()}
fn lim(f:Frame)->BudgetLimits{let n=f.keys().count();BudgetLimits{bytes:2*n*HOT_BYTES+3*WIRE_BYTES,slots:2*n+3,jobs:2}}
fn section(r:&Registry,key:Key,mut sample:impl FnMut([i32;3])->u16)->[u16;HOT_CELLS]{
    let _=r;
    std::array::from_fn(|i|sample([key.x*16+(i%16)as i32,key.y*16+(i/256)as i32,key.z*16+((i/16)%16)as i32]))
}
fn init<'a>(r:&'a Registry,f:Frame,l:BudgetLimits,mut sample:impl FnMut([i32;3])->u16)->BudgetedOwner<'a>{
    BudgetedOwner::new_original(r,f,l,|k,c|*c=section(r,k,&mut sample)).unwrap()
}
fn fill(s:&mut WindowSession<'_>,r:&Registry,t:Ticket,mut sample:impl FnMut([i32;3])->u16){
    for i in 0..s.incoming(t).unwrap().len(){
        let k=s.incoming(t).unwrap()[i];let mut j=s.reserve_job(t,k).unwrap();
        j.encode(r,&section(r,k,&mut sample)).unwrap();s.stage(&j).unwrap();
    }
}
fn bits(s:&WindowSession<'_>)->[u32;6]{s.pose().map(f32::to_bits)}
fn stamps(s:&WindowSession<'_>)->Vec<(Key,owner::Entry,Box<[u16;HOT_CELLS]>)>{
    s.frame().keys().map(|k|{
        let v=s.view(k).unwrap();(k,v.stamp,Box::new(*v.cells))
    }).collect()
}
fn original_air(r:&Registry)->u16{r.parse_line(ORIGINAL[0]).unwrap().raw()}
fn rock(r:&Registry)->u16{r.parse_line(ORIGINAL[3]).unwrap().raw()}
fn assert_old(s:&WindowSession<'_>,f:Frame,epoch:u64,p:[u32;6],old:&[(Key,owner::Entry,Box<[u16;HOT_CELLS]>)]){
    assert_eq!(s.frame(),f);assert_eq!(s.epoch(),epoch);assert_eq!(bits(s),p);assert_eq!(stamps(s),old);
    assert!(s.clear_body());
}
fn main(){
    let r=registry();let air=original_air(&r);
    let a=frame(1,2,-1,-3,-1);let b=frame(1,2,0,-2,-2);
    let o=init(&r,a,lim(a),|_|air);
    let mut s=WindowSession::new(o,[24.5,20.125,24.5]).unwrap();
    s.step(0.,0.,0.,0.23,-0.1,false).unwrap();let before=s.global_position();let angles=bits(&s);
    let t=s.begin(b,MoveMode::KeepPose).unwrap();fill(&mut s,&r,t,|_|air);s.commit(t).unwrap();
    assert_eq!(s.global_position(),before);assert_eq!(&bits(&s)[3..],&angles[3..]);assert!(s.clear_body());
    println!("synthetic exact 3D old/new MCC1 owner, all-axis pose rebase and shared original controller link proof ok");
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn signed_large_origin_overlap_rebases_all_axes_preserve_pose_and_velocity(){
        let r=registry();let air=original_air(&r);let stone=rock(&r);
        for (cx,cy,cz) in [(0,0,0),(-3,-7,-4),(1_874_998,-64,-1_874_998),(-1_874_999,61,1_874_999)]{
            let a=frame(1,2,cx,cy,cz);let b=frame(1,2,cx+1,cy+1,cz-1);
            let floor=LocalFrame::from_frame(a).anchor()[1]+19;
            let sample=|p:[i32;3]|if p[1]==floor{stone}else{air};
            let mut s=WindowSession::new(init(&r,a,lim(a),sample),[24.5,20.001,24.5]).unwrap();
            s.step(0.,0.,0.,0.23,-0.11,true).unwrap();assert_eq!(s.pose()[5],7.6);
            let old=bits(&s);let global=s.global_position();let epoch=s.epoch();let prior=stamps(&s);
            let t=s.begin(b,MoveMode::KeepPose).unwrap();assert_eq!(s.step(0.1,1.,1.,1.,1.,true),Err(TransitionError::Pending));
            assert_old(&s,a,epoch,old,&prior);
            // Candidate body lies only retained in overlap, but complete
            // actual incoming data still required.
            assert_eq!(s.commit(t),Err(TransitionError::Incomplete));
            fill(&mut s,&r,t,sample);assert_old(&s,a,epoch,old,&prior);s.commit(t).unwrap();
            assert_eq!(s.frame(),b);assert_eq!(s.global_position(),global);assert_eq!(&bits(&s)[3..],&old[3..]);
            assert_eq!(s.pose()[0],8.5);assert_eq!(s.pose()[2],40.5);assert!(s.clear_body());
            for(k,e,d)in prior.iter().filter(|(k,_,_)|b.contains(*k)){
                let v=s.view(*k).unwrap();assert_eq!(v.stamp,*e);
                assert_eq!(v.cells,d.as_ref());
            }
            // Exact reverse move preserves the original six-component bits.
            let t=s.begin(a,MoveMode::KeepPose).unwrap();fill(&mut s,&r,t,sample);s.commit(t).unwrap();
            assert_eq!(bits(&s),old);assert_eq!(s.global_position(),global);
        }
    }
    #[test]fn fractional_rebase_refusal_even_f64_loss_and_nonfinite_target(){
        let r=registry();let air=original_air(&r);let a=frame(1,2,0,0,0);let b=frame(1,2,-1,0,0);
        let mut s=WindowSession::new(init(&r,a,lim(a),|_|air),[f32::from_bits(0.29f32.to_bits()+1),1.,8.5]).unwrap();
        let p=bits(&s);let old=stamps(&s);let e=s.epoch();let budget=s.budget();
        assert_eq!(s.begin(b,MoveMode::KeepPose),Err(TransitionError::Precision));assert_eq!(s.pending_ticket(),None);assert_eq!(s.budget(),budget);
        assert_old(&s,a,e,p,&old);
        for bad in [[f32::NAN,1.,8.5],[8.5,f32::INFINITY,8.5],[0.,1.,8.5],[8.5,-1.,8.5],[8.5,31.,8.5]]{
            assert_eq!(s.begin(b,MoveMode::Teleport(bad)),Err(TransitionError::Pose));assert_old(&s,a,e,p,&old);
        }
        let mut s=WindowSession::new(init(&r,a,lim(a),|_|air),[8.5,f32::from_bits(1),8.5]).unwrap();
        let old=bits(&s);let q=frame(1,2,0,-1,0);
        assert_eq!(s.begin(q,MoveMode::KeepPose),Err(TransitionError::Precision));assert_eq!(bits(&s),old);
        let far=frame(1,2,1_874_999,62,-1_874_999);
        assert!(matches!(s.begin(far,MoveMode::KeepPose),Err(TransitionError::Precision|TransitionError::Pose)));
        assert_eq!(s.frame(),a);
    }
    #[test]fn teleport_body_crosses_retained_and_staged_seam_all_or_nothing(){
        let r=registry();let air=original_air(&r);let stone=rock(&r);
        let a=frame(1,2,0,0,0);let b=frame(1,2,1,0,0);
        let old_local=[8.5,5.0,8.5];let target_local=[32.0,5.0,8.5];
        // Target local x=32 crosses retained global x31 and incoming x32.
        // Two independent barrier sources: retained solid, staged unsupported
        // raw-zero, staged solid, staged original air succeeds.
        for (position,block) in [([31,5,-8],stone),([32,5,-8],0),([32,5,-8],stone),([32,5,-8],air)]{
            let sample=|p:[i32;3]|if p==position{block}else{air};
            let mut s=WindowSession::new(init(&r,a,lim(a),sample),old_local).unwrap();
            s.step(0.02,0.,0.,0.4,-0.2,false).unwrap();assert!(s.pose()[5]<0.);
            let p=bits(&s);let epoch=s.epoch();let prior=stamps(&s);
            let t=s.begin(b,MoveMode::Teleport(target_local)).unwrap();
            assert_eq!(s.commit(t),Err(TransitionError::Incomplete));fill(&mut s,&r,t,sample);
            assert_old(&s,a,epoch,p,&prior);
            assert!(s.view(Key{x:2,y:0,z:-1}).is_none());
            if block!=air{
                assert_eq!(s.commit(t),Err(TransitionError::Blocked));assert_old(&s,a,epoch,p,&prior);
                assert_eq!(s.pending_ticket(),Some(t));s.cancel(t).unwrap();assert_old(&s,a,epoch,p,&prior);
            }else{
                s.commit(t).unwrap();assert_eq!(s.frame(),b);assert_eq!(&s.pose()[..3],&target_local);
                assert_eq!(&bits(&s)[3..5],&p[3..5]);assert_eq!(s.pose()[5].to_bits(),0.0f32.to_bits());assert!(s.clear_body());
            }
        }
    }
    #[test]fn failed_crc_stale_cancel_live_job_and_budget_no_pose_split(){
        let r=registry();let air=original_air(&r);
        let a=frame(1,2,-3,-5,2);let b=frame(1,2,50,1,50);let c=frame(1,2,-50,-4,-50);
        let mut s=WindowSession::new(init(&r,a,lim(a),|_|air),[8.5,3.5,8.5]).unwrap();
        s.step(0.02,0.,0.,0.2,-0.2,false).unwrap();
        let p=bits(&s);let epoch=s.epoch();let prior=stamps(&s);
        let t=s.begin(b,MoveMode::Teleport([8.5,3.5,8.5])).unwrap();let k=s.incoming(t).unwrap()[0];
        let mut bad=s.reserve_job(t,k).unwrap();
        let mut raw=ColdSection::encode(&r,r.fingerprint(),[k.x*16,k.y*16,k.z*16],&[air;HOT_CELLS]).unwrap().bytes().to_vec();
        *raw.last_mut().unwrap()^=1;bad.fill_bytes(&raw).unwrap();
        assert_eq!(s.stage(&bad),Err(TransitionError::Budget(BudgetError::Owner(OwnerError::Codec(codec::Error::Checksum)))));
        assert_old(&s,a,epoch,p,&prior);assert_eq!(s.commit(t),Err(TransitionError::Incomplete));
        assert!(matches!(s.begin(c,MoveMode::Teleport([8.5,3.5,8.5])),Err(TransitionError::Budget(BudgetError::Budget))));
        assert_eq!(s.pending_ticket(),Some(t));s.cancel(t).unwrap();
        assert_eq!(s.stage(&bad),Err(TransitionError::Stale));assert_eq!(s.budget().current_jobs,1);assert_old(&s,a,epoch,p,&prior);
        let q=s.begin(c,MoveMode::Teleport([8.5,3.5,8.5])).unwrap();drop(bad);
        assert_eq!(s.commit(t),Err(TransitionError::Stale));assert_eq!(s.cancel(t),Err(TransitionError::Stale));
        fill(&mut s,&r,q,|_|air);assert_old(&s,a,epoch,p,&prior);s.commit(q).unwrap();assert_eq!(s.frame(),c);assert!(s.clear_body());
        let n=a.keys().count();let small=BudgetLimits{bytes:n*HOT_BYTES+2*WIRE_BYTES,slots:n+2,jobs:1};
        let mut s=WindowSession::new(init(&r,a,small,|_|air),[8.5,3.5,8.5]).unwrap();
        let old=bits(&s);let prior=stamps(&s);let e=s.epoch();
        assert_eq!(s.begin(b,MoveMode::Teleport([8.5,3.5,8.5])),Err(TransitionError::Budget(BudgetError::Budget)));
        assert_eq!(s.pending_ticket(),None);assert_old(&s,a,e,old,&prior);
    }
    #[test]fn outgoing_dirty_and_pinned_refusal_and_retained_stamp(){
        let r=registry();let air=original_air(&r);
        let a=frame(1,2,0,0,0);let b=frame(1,2,1,0,0);
        let leaving=a.keys().find(|&k|!b.contains(k)).unwrap();
        let retained=a.keys().find(|&k|b.contains(k)).unwrap();
        for pin in [false,true]{
            let mut o=init(&r,a,lim(a),|_|air);let s=o.entry(leaving).unwrap();
            if pin{o.set_pin(s,true).unwrap();}else{let code=o.bound_line(ORIGINAL[3]).unwrap();o.edit(s,0,air,code).unwrap();}
            let mut ses=WindowSession::new(o,[24.5,3.5,8.5]).unwrap();let old=bits(&ses);let prior=stamps(&ses);let epoch=ses.epoch();
            let expected=if pin{owner::Error::Pinned}else{owner::Error::Dirty};
            assert_eq!(ses.begin(b,MoveMode::KeepPose),Err(TransitionError::Budget(BudgetError::Owner(OwnerError::Planner(expected)))));
            assert_old(&ses,a,epoch,old,&prior);assert_eq!(ses.pending_ticket(),None);
        }
        // Retained dirty/pinned exact payload/stamps do not get flattened.
        let mut o=init(&r,a,lim(a),|_|air);let stamp=o.entry(retained).unwrap();let rock=o.bound_line(ORIGINAL[3]).unwrap();
        let stamp=o.edit(stamp,0,air,rock).unwrap();let stamp=o.set_pin(stamp,true).unwrap();
        let mut s=WindowSession::new(o,[24.5,3.5,8.5]).unwrap();let t=s.begin(b,MoveMode::KeepPose).unwrap();fill(&mut s,&r,t,|_|air);s.commit(t).unwrap();
        assert_eq!(s.entry(retained),Some(stamp));assert_eq!(s.view(retained).unwrap().cells[0],rock.raw);
    }
    #[test]fn current_teleport_explicit_clear_only_and_original_unknown_barrier(){
        let r=registry();let air=original_air(&r);let a=frame(1,2,-1,-2,-1);let anchor=LocalFrame::from_frame(a).anchor();
        let blocked=[anchor[0]+10,anchor[1]+2,anchor[2]+8];
        let sample=|p|if p==blocked{0}else{air};
        let mut s=WindowSession::new(init(&r,a,lim(a),sample),[8.5,5.5,8.5]).unwrap();
        assert_eq!(s.cell([10,2,8]),CellKind::Barrier);
        s.step(0.05,0.,0.,0.3,-0.1,false).unwrap();let prior=bits(&s);let ep=s.epoch();let old=stamps(&s);
        assert_eq!(s.teleport_current([10.5,2.5,8.5]),Err(TransitionError::Blocked));
        assert_eq!(s.teleport_current([f32::NAN,2.5,8.5]),Err(TransitionError::Pose));assert_old(&s,a,ep,prior,&old);
        s.teleport_current([8.5,3.5,8.5]).unwrap();assert_eq!(&bits(&s)[3..5],&prior[3..5]);assert_eq!(s.pose()[5].to_bits(),0.0f32.to_bits());
        assert_eq!(s.epoch(),ep);assert_eq!(stamps(&s),old);
    }
    #[test]fn all_32_shapes_exact_local_min_transitions(){
        let r=registry();let air=original_air(&r);
        for rad in 0..=3{for h in 1..=8{
            let a=frame(rad,h,-4,-20,3);let shift_x=if rad>0{1}else{0};let shift_y=if h>1{1}else{0};
            let b=if shift_x+shift_y==0{frame(rad,h,2,-10,5)}else{frame(rad,h,-4+shift_x,-20+shift_y,3)};
            let local=[if rad>0{24.5}else{8.5},if h>1{20.125}else{5.125},8.5];
            let mut s=WindowSession::new(init(&r,a,lim(a),|_|air),local).unwrap();
            let global=s.global_position();
            let mode=if shift_x+shift_y==0{MoveMode::Teleport([8.5,5.125,8.5])}else{MoveMode::KeepPose};
            let t=s.begin(b,mode).unwrap();fill(&mut s,&r,t,|_|air);s.commit(t).unwrap();
            assert_eq!(s.frame(),b);assert!(s.clear_body());
            assert_eq!(s.local_frame(),LocalFrame::from_frame(b));if mode==MoveMode::KeepPose{assert_eq!(s.global_position(),global);}
            for k in b.keys(){assert_eq!(s.view(k).unwrap().cells,&[air;HOT_CELLS]);}
        }}
    }
    #[test]fn frozen_readonly_walker_exact_control_trace_without_pending(){
        let r=registry();let air=original_air(&r);let stone=rock(&r);
        let f=frame(1,2,-1,-2,-2);let a=LocalFrame::from_frame(f).anchor();
        let sample=|p:[i32;3]|{let c=[p[0]-a[0],p[1]-a[1],p[2]-a[2]];
            if c[1]==4||c[0]==20&&(5..=8).contains(&c[1])&&c[2]<24{stone}else if c[0]==10&&c[1]==5&&c[2]==9{0}else{air}};
        let encoded:Vec<_>=f.keys().map(|k|ColdSection::encode(&r,r.fingerprint(),[k.x*16,k.y*16,k.z*16],&section(&r,k,sample)).unwrap()).collect();
        let inputs:Vec<_>=encoded.iter().map(|v|v.bytes()).collect();
        let n=f.keys().count();
        let old=owner::PayloadOwner::new(&r,f,owner::OwnerLimits{max_payloads:n+1,max_payload_bytes:n*HOT_BYTES+WIRE_BYTES},&inputs).unwrap();
        let p=[8.5,5.001,8.5];let mut walker=Walker::new(&old,p).unwrap();
        let mut s=WindowSession::new(init(&r,f,lim(f),sample),p).unwrap();let mut seed=0x12345678u32;
        for i in 0..3000{
            seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;
            let side=((seed&255)as f32-128.)/128.;let fw=(((seed>>8)&255)as f32-128.)/128.;
            let lx=(((seed>>16)&255)as f32-128.)*0.0003;let ly=if i%37==0{f32::NAN}else{lx*0.2};
            let dt=if i%97==0{f32::INFINITY}else{0.016};let jump=i%53==0;
            walker.step(dt,side,fw,lx,ly,jump);s.step(dt,side,fw,lx,ly,jump).unwrap();
            assert_eq!(bits(&s),walker.pose().map(f32::to_bits));
            assert_eq!(s.view_projection(1.33).map(f32::to_bits),walker.view_projection(1.33).map(f32::to_bits));
            assert_eq!(s.global_position(),walker.global());
        }
    }

    #[test]fn narrow_gate_recomputes_body_and_rejects_wrong_target_raw_zero_and_registry(){
        let r=registry();let air=original_air(&r);
        let a=frame(1,2,0,0,0);let b=frame(1,2,1,0,0);let c=frame(1,2,2,0,0);
        let mut o=init(&r,a,lim(a),|_|air);let p=[8.5,5.5,8.5];
        let t=o.begin(b).unwrap();let bound=o.bound_line(ORIGINAL[0]).unwrap();
        assert_eq!(o.commit_clear_pose(t,b,p,bound),Err(owner::BodyError::Incomplete));
        for i in 0..o.incoming(t).unwrap().len(){let k=o.incoming(t).unwrap()[i];let mut j=o.reserve_job(t,k).unwrap();j.encode(&r,&[air;HOT_CELLS]).unwrap();o.stage(&j).unwrap();}
        let e=o.epoch();let old=o.frame();
        assert_eq!(o.commit_clear_pose(t,c,p,bound),Err(owner::BodyError::Target));
        assert_eq!(o.commit_clear_pose(t,b,[f32::NAN,5.5,8.5],bound),Err(owner::BodyError::Outside));
        assert_eq!(o.commit_clear_pose(t,b,[48.0,5.5,8.5],bound),Err(owner::BodyError::Outside));
        assert_eq!(o.commit_clear_pose(t,b,p,owner::BoundCode{fingerprint:r.fingerprint(),raw:0}),Err(owner::BodyError::Policy));
        assert_eq!(o.commit_clear_pose(t,b,p,owner::BoundCode{fingerprint:[0;32],raw:air}),Err(owner::BodyError::Policy));
        assert_eq!(o.epoch(),e);assert_eq!(o.frame(),old);assert_eq!(o.pending_ticket(),Some(t));
        for k in a.keys(){assert_eq!(o.view(k).unwrap().cells,&[air;HOT_CELLS]);}
        o.commit_clear_pose(t,b,p,bound).unwrap();assert_eq!(o.frame(),b);
    }

}
