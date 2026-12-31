use super::*;
use std::collections::BTreeMap;
const S:Event<u64>=Event{key:u64::MAX,due:u64::MAX,priority:i16::MAX,serial:u64::MAX};
fn rng(x:&mut u64)->u64{*x=x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*x^(*x>>29)}
fn ins(r:Result<Schedule<u64>,Error>)->Token<u64>{let Ok(Schedule::Inserted(t))=r else{panic!()};t}
fn validate(q:&Indexed<u64>,m:&BTreeMap<u64,Event<u64>>){
 assert_eq!(q.len(),m.len());assert_eq!(q.index_entries(),m.len());let mut seen=vec![false;q.slots.len()];
 for(i,&id)in q.heap.iter().enumerate(){assert!(!seen[id as usize]);seen[id as usize]=true;let n=q.node(id);assert_eq!(n.position,i as u32);assert_eq!(m.get(&n.event.key),Some(&n.event));assert_eq!(q.by_key.get(&n.event.key),Some(&id));if i>0{assert!(q.node(q.heap[(i-1)/2]).event<=n.event)}assert!(n.event.due>=q.now())}
 let mut v=q.free;while v!=NONE{let i=v as usize;assert!(!seen[i]);seen[i]=true;let Slot::Vacant{next}=q.slots[i] else{panic!()};v=next}assert!(seen.into_iter().all(|x|x));
}
fn oracle(m:&mut BTreeMap<u64,Event<u64>>,now:u64,cap:usize)->Vec<Event<u64>>{let mut a:Vec<_>=m.values().filter(|e|e.due==now).copied().collect();a.sort_unstable();a.truncate(cap);for e in &a{assert_eq!(m.remove(&e.key),Some(*e))}a}
#[test]fn all_fit_partial_empty_and_adaptive_exact(){
 for n in [0,1,16,127,128,255,256,1024,16384]{for frac in [0,1,4,7,8]{for cap_mode in [0,1,2,3]{
    let count=n*frac/8;let cap=match cap_mode{0=>0,1=>count/2,2=>count, _=>n+1};let mut m=BTreeMap::new();let mut qs=[Indexed::new(17,n.max(1)).unwrap(),Indexed::new(17,n.max(1)).unwrap(),Indexed::new(17,n.max(1)).unwrap()];
    let mut seed=991u64;let mut k:Vec<_>=(0..n as u64).collect();for i in (1..n).rev(){k.swap(i,(rng(&mut seed)%(i as u64+1))as usize)}
    let mut old=Vec::new();for (i,key)in k.into_iter().enumerate(){let due=if i<count{17}else{18+(i%5)as u64};let p=(rng(&mut seed)>>17)as i16;let e=Event{key,due,priority:p,serial:i as u64};m.insert(key,e);for q in &mut qs{let t=ins(q.schedule(key,due,p));assert_eq!(t.serial,e.serial)}old.push(e.token());}
    let expected=oracle(&mut m,17,cap);let mut indexes=vec![0;3];
    for(i,(q,policy))in qs.iter_mut().zip([BatchPolicy::RepeatedPop,BatchPolicy::ScanAllFit,BatchPolicy::AdaptiveAllFit]).enumerate(){let b=q.backing();let mut out=vec![S;cap];let r=q.drain_due_into(&mut out,policy);assert_eq!(r.removed,expected.len());assert_eq!(&out[..r.removed],expected);assert!(out[r.removed..].iter().all(|x|*x==S));assert_eq!(q.now(),17);assert_eq!(q.next,Some(n as u64));assert_eq!(q.backing().heap_capacity,b.heap_capacity);assert_eq!(q.backing().slot_capacity,b.slot_capacity);validate(q,&m);
       let should_bulk=count!=0&&cap>=count&&match policy{BatchPolicy::RepeatedPop=>false,BatchPolicy::ScanAllFit=>true,BatchPolicy::AdaptiveAllFit=>n>=256&&count>=128.max(n.div_ceil(4)),};assert_eq!(r.path==BatchPath::Bulk,should_bulk);assert_eq!(r.heap_scanned,if should_bulk{n}else{0});indexes[i]=r.removed;
       for e in &expected{assert!(!q.cancel(e.token()));}for e in m.values(){assert_eq!(q.node(q.by_key[&e.key]).event,*e)}
    }assert!(indexes.windows(2).all(|w|w[0]==w[1]));
 }}}
}
#[test]fn randomized_mixed_edits_cancels_reentrant_and_drain(){
 for start in [0,64,u64::MAX-500,u64::MAX]{for limit in [1,17,257,4096]{
    let mut qs=[Indexed::new(start,limit).unwrap(),Indexed::new(start,limit).unwrap(),Indexed::new(start,limit).unwrap()];let mut m=BTreeMap::new();let mut h=start^0x3bde91af;let mut now=start;let mut serial=Some(0u64);let mut old=vec![];
    for i in 0..10000{let x=rng(&mut h);let k=x%((limit*2)as u64+5);let p=(x>>17)as i16;
        match x%13{
            0..=6=>{let due=if i%47==0{now.saturating_sub(1)}else if i%13==0{u64::MAX}else{now.saturating_add(x%9)};
                let r=if due<now{Err(Error::PastDue)}else if let Some(e)=m.get(&k){let e:&Event<u64>=e;Ok(Schedule::Duplicate(e.token()))}else if m.len()>=limit{Err(Error::Capacity)}else{let s=serial.unwrap();let e=Event{key:k,due,priority:p,serial:s};m.insert(k,e);serial=s.checked_add(1);old.push(e.token());Ok(Schedule::Inserted(e.token()))};for q in &mut qs{assert_eq!(q.schedule(k,due,p),r)}},
            7 if !old.is_empty()=>{let t=old[(rng(&mut h)as usize)%old.len()];let ok=m.get(&t.key).is_some_and(|e|e.serial==t.serial);if ok{m.remove(&t.key);}for q in &mut qs{assert_eq!(q.cancel(t),ok)}},
            8|9=>{let cap=(rng(&mut h)%600)as usize;let expected=oracle(&mut m,now,cap);for(q,policy)in qs.iter_mut().zip([BatchPolicy::RepeatedPop,BatchPolicy::ScanAllFit,BatchPolicy::AdaptiveAllFit]){let mut out=vec![S;cap];let r=q.drain_due_into(&mut out,policy);assert_eq!(r.removed,expected.len());assert_eq!(&out[..r.removed],expected);assert!(out[r.removed..].iter().all(|x|*x==S));}
                // Explicit same-tick reinsertion AFTER full batch. Not
                // assumed equivalent to effects between earlier events.
                if let Some(e)=expected.first(){let s=serial.unwrap();let e=Event{key:e.key,due:now,priority:p,serial:s};m.insert(e.key,e);serial=s.checked_add(1);for q in &mut qs{let t=ins(q.schedule(e.key,now,p));assert_eq!(t,e.token())}old.push(e.token());}},
            10|11=>{let expect=m.values().filter(|e|e.due==now).min().copied();if let Some(e)=expect{m.remove(&e.key);}for q in &mut qs{assert_eq!(q.pop_due(),expect)}},
            _=>{let r=if m.values().any(|e|e.due==now){Err(Error::PendingDue)}else if let Some(n)=now.checked_add(1){now=n;Ok(now)}else{Err(Error::TickOverflow)};for q in &mut qs{assert_eq!(q.advance(),r)}}
        }
        if i%59==0{for q in &qs{assert_eq!(q.now(),now);assert_eq!(q.next,serial);validate(q,&m)}}
    }for q in &qs{validate(q,&m)}
 }}
}
#[test]fn max_serial_tick_and_free_reuse(){
 let mut q=Indexed::new(u64::MAX,512).unwrap();q.next=Some(u64::MAX-511);let mut tokens=vec![];for i in 0..512u64{tokens.push(ins(q.schedule(i,u64::MAX,(i%7)as i16)))}assert_eq!(q.next,None);let b=q.backing();let mut out=vec![S;512];let r=q.drain_due_into(&mut out,BatchPolicy::AdaptiveAllFit);assert_eq!(r.path,BatchPath::Bulk);assert_eq!(r.removed,512);assert!(out.windows(2).all(|x|x[0]<x[1]));assert_eq!(q.backing().high_water_slots,b.high_water_slots);assert_eq!(q.backing().vacant,512);assert_eq!(q.schedule(1,u64::MAX,0),Err(Error::SerialExhausted));for t in tokens{assert!(!q.cancel(t))}assert_eq!(q.advance(),Err(Error::TickOverflow));validate(&q,&BTreeMap::new());
 let mut q=Indexed::new(0,512).unwrap();for i in 0..512u64{q.schedule(i,0,0).unwrap();}let b=q.backing();q.drain_due_into(&mut out,BatchPolicy::ScanAllFit);for i in 0..512u64{let t=ins(q.schedule(i,0,0));assert_eq!(t.serial,512+i);}assert_eq!(q.backing(),b);for i in 0..512u64{assert_eq!(q.pop_due().unwrap().serial,512+i)}
}
#[test]fn unsafe_interleaving_counterexample_not_equivalent(){
 let mut q=Indexed::new(0,4).unwrap();let mut batch=Indexed::new(0,4).unwrap();for x in [&mut q,&mut batch]{x.schedule(1,0,0).unwrap();x.schedule(2,0,1).unwrap();}let b=q.node(q.by_key[&2]).event.token();assert_eq!(q.pop_due().unwrap().key,1);assert!(q.cancel(b));q.schedule(3,0,-1).unwrap();assert_eq!(q.pop_due().unwrap().key,3);assert_eq!(q.pop_due(),None);
 let b=batch.node(batch.by_key[&2]).event.token();let mut out=[S;2];let r=batch.drain_due_into(&mut out,BatchPolicy::ScanAllFit);assert_eq!(r.removed,2);assert_eq!([out[0].key,out[1].key],[1,2]);assert!(!batch.cancel(b));batch.schedule(3,0,-1).unwrap();assert_eq!(batch.pop_due().unwrap().key,3);
 // Even without cancellation, reentrant earlier priority would differ:
 let mut q=Indexed::new(0,4).unwrap();q.schedule(1,0,0).unwrap();q.schedule(2,0,1).unwrap();assert_eq!(q.pop_due().unwrap().key,1);q.schedule(3,0,-1).unwrap();assert_eq!(q.pop_due().unwrap().key,3);assert_eq!(q.pop_due().unwrap().key,2);
}
