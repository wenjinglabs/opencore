use super::*;
use std::sync::{Arc,Barrier};
fn reg()->Registry{Registry::new(&["native_demo:tile"]).unwrap()}
fn frame(r:u8,h:u8,x:i32,y:i32,z:i32)->Frame{Frame::new(Shape::new(r,h).unwrap(),x,z,y).unwrap()}
fn source(k:Key,c:&mut[u16;HOT_CELLS]){
    let h=(k.x as u32).wrapping_mul(71)^(k.y as u32).wrapping_mul(311)^(k.z as u32).wrapping_mul(19);
    if h%4==0{c.fill(3)}else if h%4==1{c.fill(0)}else{
        for(i,v)in c.iter_mut().enumerate(){*v=match (i as u32).wrapping_add(h)%17{0=>256,1=>3,2=>2,3=>1,_=>0}}
    }
}
fn raw(k:Key)->[u16;HOT_CELLS]{let mut a=[0;HOT_CELLS];source(k,&mut a);a}
fn cap(f:Frame,extra_wire:usize,jobs:usize)->BudgetLimits{
    let n=f.shape.count();BudgetLimits{bytes:2*n*HOT_BYTES+extra_wire*WIRE_BYTES,slots:2*n+extra_wire,jobs}
}
fn init<'a>(r:&'a Registry,f:Frame,l:BudgetLimits)->BudgetedOwner<'a>{BudgetedOwner::new_original(r,f,l,source).unwrap()}
fn good(o:&BudgetedOwner<'_>,r:&Registry,t:Ticket,k:Key)->EncodedJob{
    let mut j=o.reserve_job(t,k).unwrap();j.encode(r,&raw(k)).unwrap();j
}
fn exact(o:&BudgetedOwner<'_>,f:Frame){
    assert_eq!(o.frame(),f);
    for k in f.keys(){let v=o.view(k).unwrap();assert_eq!(v.cells,&raw(k));assert_eq!(v.origin,owned_origin(k));}
}
fn fill(o:&mut BudgetedOwner<'_>,r:&Registry,t:Ticket){
    for k in o.incoming(t).unwrap().to_vec(){let j=good(o,r,t,k);o.stage(&j).unwrap();drop(j);}
}
fn within(s:BudgetStats){
    assert!(s.current_bytes<=s.peak_bytes&&s.peak_bytes<=s.limits.bytes);
    assert!(s.current_slots<=s.peak_slots&&s.peak_slots<=s.limits.slots);
    assert!(s.current_jobs<=s.peak_jobs&&s.peak_jobs<=s.limits.jobs);
}
#[test]fn max_bootstrap_exact_cap_and_fail_before_source(){
    let r=reg();let f=frame(3,8,-1_874_997,-64,1_874_997);let n=f.shape.count();assert_eq!(n,392);
    let l=BudgetLimits{bytes:n*HOT_BYTES+2*WIRE_BYTES,slots:n+2,jobs:2};
    let mut called=0;
    for bad in [BudgetLimits{bytes:l.bytes-1,..l},BudgetLimits{slots:l.slots-1,..l},BudgetLimits{jobs:JOB_CAP+1,..l}]{
        assert!(matches!(BudgetedOwner::new_original(&r,f,bad,|_,_|called+=1),Err(BudgetError::Budget)));
    }
    assert_eq!(called,0);let o=init(&r,f,l);exact(&o,f);
    let s=o.budget();assert_eq!((s.current_bytes,s.current_slots,s.current_jobs),(n*HOT_BYTES,n,0));
    assert_eq!((s.peak_bytes,s.peak_slots),(l.bytes,l.slots));within(s);
    let observer=o.observer();drop(o);let s=observer.stats();assert_eq!((s.current_bytes,s.current_slots,s.current_jobs),(0,0,0));
}
#[test]fn opposite_teleports_canceled_live_jobs_keep_memory_and_authority(){
    let r=reg();let a=frame(3,8,-30,-64,-30);let b=frame(3,8,100,54,100);let c=frame(3,8,-120,0,-120);
    let n=a.shape.count();let l=cap(a,2,2);let mut o=init(&r,a,l);
    let t=o.begin(b).unwrap();let ks=o.incoming(t).unwrap().to_vec();assert_eq!(ks.len(),n);
    let old1=good(&o,&r,t,ks[0]);let old2=good(&o,&r,t,ks[1]);
    assert_eq!(o.budget().current_bytes,l.bytes);assert_eq!(o.budget().current_jobs,2);
    // No room for transient codec copy, no actual stage changes.
    assert_eq!(o.stage(&old1),Err(BudgetError::Budget));assert_eq!(o.owner_memory().staged_payloads,0);
    assert!(matches!(o.begin(c),Err(BudgetError::Budget)));assert_eq!(o.pending_ticket(),Some(t));exact(&o,a);
    o.cancel(t).unwrap();
    assert_eq!(o.budget().current_bytes,n*HOT_BYTES+2*WIRE_BYTES);assert_eq!(o.budget().current_jobs,2);
    assert_eq!(o.stage(&old1),Err(OwnerError::Stale.into()));
    let q=o.begin(c).unwrap();assert_eq!(o.budget().current_bytes,l.bytes);
    let fresh=o.incoming(q).unwrap()[0];assert!(matches!(o.reserve_job(q,fresh),Err(BudgetError::Budget)));
    drop(old1);let new=good(&o,&r,q,fresh);
    assert_eq!(o.stage(&new),Err(BudgetError::Budget)); // still old2 + new
    drop(old2);o.stage(&new).unwrap();assert_eq!(o.owner_memory().staged_payloads,1);
    assert_eq!(o.budget().current_jobs,1);assert_eq!(o.stage(&new),Err(OwnerError::Duplicate.into()));drop(new);
    for k in o.incoming(q).unwrap().to_vec().into_iter().skip(1){let j=good(&o,&r,q,k);o.stage(&j).unwrap();}
    exact(&o,a);o.commit(q).unwrap();exact(&o,c);
    assert_eq!(o.budget().current_bytes,n*HOT_BYTES);assert_eq!(o.budget().current_jobs,0);
    // Repeat reverse opposite full move with one-at-a-time actual codec stage.
    let q=o.begin(b).unwrap();fill(&mut o,&r,q);o.commit(q).unwrap();exact(&o,b);
    within(o.budget());assert_eq!(o.budget().peak_bytes,l.bytes);assert_eq!(o.budget().peak_slots,l.slots);
}
#[test]fn actual_crc_origin_registry_failures_keep_pending_and_live_buffers(){
    let r=reg();let r2=Registry::new(&["native_demo:wrong"]).unwrap();
    let a=frame(1,2,-2,-3,0);let b=frame(1,2,-2,-2,0);let mut o=init(&r,a,cap(a,4,3));
    let t=o.begin(b).unwrap();let keys=o.incoming(t).unwrap().to_vec();let mut j=o.reserve_job(t,keys[0]).unwrap();
    assert_eq!(o.stage(&j),Err(BudgetError::EmptyJob));
    assert!(matches!(o.reserve_job(t,keys[0]),Err(BudgetError::DuplicateJob)));
    assert_eq!(j.encode(&r2,&raw(keys[0])),Err(OwnerError::RegistryMismatch.into()));
    assert_eq!(j.fill_bytes(&vec![0;WIRE_BYTES+1]),Err(BudgetError::Budget));
    let mut payload=ColdSection::encode(&r,r.fingerprint(),owned_origin(keys[0]),&raw(keys[0])).unwrap().bytes().to_vec();
    *payload.last_mut().unwrap()^=1;j.fill_bytes(&payload).unwrap();
    let before=o.budget();assert_eq!(j.actual_bytes(),payload.len());
    assert_eq!(o.stage(&j),Err(OwnerError::Codec(codec::Error::Checksum).into()));
    assert_eq!(o.budget().current_bytes,before.current_bytes);assert_eq!(o.budget().current_jobs,1);
    assert_eq!(o.pending_ticket(),Some(t));assert_eq!(o.owner_memory().staged_payloads,0);assert_eq!(o.commit(t),Err(OwnerError::Incomplete.into()));exact(&o,a);
    assert_eq!(j.encode(&r,&raw(keys[0])),Err(BudgetError::JobFilled));drop(j);
    let mut j=o.reserve_job(t,keys[0]).unwrap();
    let wrong=ColdSection::encode(&r,r.fingerprint(),owned_origin(keys[1]),&raw(keys[1])).unwrap();
    j.fill_bytes(wrong.bytes()).unwrap();assert_eq!(o.stage(&j),Err(OwnerError::Origin.into()));drop(j);
    let j=good(&o,&r,t,keys[0]);o.stage(&j).unwrap();drop(j);
    assert_eq!(o.view(keys[0]).map(|v|v.stamp),None);
    let mut last=o.reserve_job(t,keys[1]).unwrap();
    let foreign=ColdSection::encode(&r2,r2.fingerprint(),owned_origin(keys[1]),&[0;HOT_CELLS]).unwrap();
    last.fill_bytes(foreign.bytes()).unwrap();assert_eq!(o.stage(&last),Err(OwnerError::Codec(codec::Error::RegistryMismatch).into()));
    assert_eq!(o.owner_memory().staged_payloads,1);drop(last);
    for k in keys.into_iter().skip(1){let j=good(&o,&r,t,k);o.stage(&j).unwrap();}
    o.commit(t).unwrap();exact(&o,b);assert_eq!(o.budget().current_jobs,0);within(o.budget());
}
#[test]fn edits_pins_snapshot_explicit_cancel_keep_workers_and_exact_stamp(){
    let r=reg();let a=frame(1,2,0,-3,0);let b=frame(1,2,0,-2,0);let mut o=init(&r,a,cap(a,4,2));
    let leaving=a.keys().find(|&k|!b.contains(k)).unwrap();let prior=o.entry(leaving).unwrap();
    let t=o.begin(b).unwrap();let j=good(&o,&r,t,o.incoming(t).unwrap()[0]);
    let old=o.view(leaving).unwrap().cells[0];let v=o.bound_line(if old==256{"minecraft:air"}else{"native_demo:tile"}).unwrap();
    let same=BoundCode{fingerprint:r.fingerprint(),raw:old};assert_eq!(o.edit(prior,0,old,same),Ok(prior));assert_eq!(o.pending_ticket(),Some(t));
    assert_eq!(o.edit(prior,0,old^1,v),Err(OwnerError::CurrentMismatch.into()));assert_eq!(o.pending_ticket(),Some(t));
    let changed=o.edit(prior,0,old,v).unwrap();assert!(changed.dirty);assert_eq!(o.pending_ticket(),None);
    assert_eq!(o.budget().current_jobs,1);assert_eq!(o.stage(&j),Err(OwnerError::Stale.into()));
    assert_eq!(o.begin(b),Err(Error::Dirty.into()));let snap=o.snapshot(changed).unwrap();
    assert_eq!(o.budget().current_bytes,a.shape.count()*HOT_BYTES+2*WIRE_BYTES);
    let next=o.acknowledge_saved(changed,&snap).unwrap();assert!(!next.dirty);drop(snap);
    let pin=o.set_pin(next,true).unwrap();assert!(pin.pinned);assert_eq!(o.begin(b),Err(Error::Pinned.into()));
    let clear=o.set_pin(pin,false).unwrap();assert!(!clear.pinned);assert_eq!(o.view(leaving).unwrap().cells[0],v.raw);
    let t=o.begin(b).unwrap();let fresh=good(&o,&r,t,o.incoming(t).unwrap()[0]);
    o.stage(&fresh).unwrap();drop(fresh);o.cancel(t).unwrap();
    assert_eq!(o.budget().current_jobs,1);drop(j);assert_eq!(o.budget().current_jobs,0);
    assert_eq!(o.view(leaving).unwrap().stamp,clear);within(o.budget());
}
#[test]fn worker_thread_drop_after_owner_cancel_and_owner_drop(){
    let r=reg();let a=frame(1,1,0,0,0);let b=frame(1,1,10,1,10);
    let mut o=init(&r,a,cap(a,3,2));let t=o.begin(b).unwrap();let j=good(&o,&r,t,o.incoming(t).unwrap()[0]);
    let observer=o.observer();let begin=Arc::new(Barrier::new(2));let finish=Arc::new(Barrier::new(2));
    let worker=std::thread::spawn({let begin=begin.clone();let finish=finish.clone();move||{
        assert!(j.actual_bytes()>0);begin.wait();finish.wait();drop(j);
    }});
    begin.wait();o.cancel(t).unwrap();assert_eq!(observer.stats().current_jobs,1);
    drop(o);let s=observer.stats();assert_eq!((s.current_bytes,s.current_slots,s.current_jobs),(WIRE_BYTES,1,1));within(s);
    finish.wait();worker.join().unwrap();let s=observer.stats();assert_eq!((s.current_bytes,s.current_slots,s.current_jobs),(0,0,0));within(s);
}
#[test]fn foreign_jobs_and_snapshots_and_successful_supersession(){
    let r=reg();let a=frame(1,2,0,0,0);let b=frame(1,2,0,1,0);let c=frame(1,2,1,0,0);
    let mut o=init(&r,a,cap(a,5,3));let mut other=init(&r,a,cap(a,5,3));
    let t=o.begin(b).unwrap();let u=other.begin(b).unwrap();
    let mine=good(&o,&r,t,o.incoming(t).unwrap()[0]);let theirs=good(&other,&r,u,other.incoming(u).unwrap()[0]);
    assert_eq!(o.stage(&theirs),Err(BudgetError::ForeignJob));
    let q=o.begin(c).unwrap();assert_eq!(o.pending_ticket(),Some(q));assert_eq!(o.stage(&mine),Err(OwnerError::Stale.into()));
    assert_eq!(o.budget().current_jobs,1);assert_eq!(o.budget().current_bytes,a.shape.count()*HOT_BYTES+o.incoming(q).unwrap().len()*HOT_BYTES+WIRE_BYTES);
    drop(mine);fill(&mut o,&r,q);o.commit(q).unwrap();exact(&o,c);
    let k=c.keys().next().unwrap();let s=o.entry(k).unwrap();let fs=other.entry(a.keys().next().unwrap()).unwrap();
    let foreign=other.snapshot(fs).unwrap();assert_eq!(o.acknowledge_saved(s,&foreign),Err(BudgetError::ForeignJob));
    drop(foreign);drop(theirs);other.cancel(u).unwrap();
}
#[test]fn all_32_shapes_small_shift_and_exact_budget_ceiling(){
    let r=reg();
    for rad in 0..=3{for h in 1..=8{
        let a=frame(rad,h,-7,-64,5);let b=frame(rad,h,-6,-64,5);
        let mut o=init(&r,a,cap(a,2,1));let t=o.begin(b).unwrap();fill(&mut o,&r,t);o.commit(t).unwrap();exact(&o,b);
        let n=b.shape.count();assert_eq!(o.budget().current_bytes,n*HOT_BYTES);assert_eq!(o.budget().current_slots,n);
        within(o.budget());
    }}
}
fn wide_registry()->Registry{
    let names:Vec<_>=(0..300).map(|i|format!("native_demo:state_{i:03}")).collect();
    let refs:Vec<_>=names.iter().map(String::as_str).collect();Registry::new(&refs).unwrap()
}
fn wide_source(k:Key,c:&mut[u16;HOT_CELLS]){
    let shift=(k.x^k.y^k.z).rem_euclid(300)as usize;
    for(i,v)in c.iter_mut().enumerate(){*v=256+((i+shift)%300)as u16;}
}
fn wide(k:Key)->[u16;HOT_CELLS]{let mut a=[0;HOT_CELLS];wide_source(k,&mut a);a}
#[test]fn actual_max_wire_allocation_cap_exact_and_minus_one(){
    let r=wide_registry();let a=frame(3,8,-20,-64,-20);let b=frame(3,8,20,55,20);
    let n=a.shape.count();let full=cap(a,2,1);
    let small=BudgetLimits{bytes:full.bytes-1,..full};
    let mut o=BudgetedOwner::new_original(&r,a,small,wide_source).unwrap();let t=o.begin(b).unwrap();let k=o.incoming(t).unwrap()[0];
    let mut j=o.reserve_job(t,k).unwrap();j.encode(&r,&wide(k)).unwrap();
    assert_eq!(j.actual_bytes(),WIRE_BYTES);assert_eq!(o.stage(&j),Err(BudgetError::Budget));
    assert_eq!(o.owner_memory().staged_payloads,0);assert_eq!(o.view(k).map(|v|v.stamp),None);
    assert_eq!(o.pending_ticket(),Some(t));drop(j);o.cancel(t).unwrap();drop(o);
    let mut o=BudgetedOwner::new_original(&r,a,full,wide_source).unwrap();
    let t=o.begin(b).unwrap();
    for i in 0..n{let k=o.incoming(t).unwrap()[i];let mut j=o.reserve_job(t,k).unwrap();j.encode(&r,&wide(k)).unwrap();
        assert_eq!(j.actual_bytes(),WIRE_BYTES);o.stage(&j).unwrap();drop(j);}
    assert_eq!(o.budget().peak_bytes,full.bytes);assert_eq!(o.budget().peak_slots,full.slots);
    assert_eq!(o.owner_memory().staged_payloads,n);o.commit(t).unwrap();
    for k in b.keys(){assert_eq!(o.view(k).unwrap().cells,&wide(k));}
    assert_eq!(o.budget().current_bytes,n*HOT_BYTES);within(o.budget());
}
