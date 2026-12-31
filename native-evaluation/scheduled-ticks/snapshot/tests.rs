use super::*;
const W:[u8;16]=[9;16];const OTHER:[u8;16]=[8;16];
fn tok(s:ScopedSchedule)->ScopedToken{match s{ScopedSchedule::Inserted(t)|ScopedSchedule::Duplicate(t)=>t}}
fn independent_crc(b:&[u8])->u32{let mut s=!0u32;for &x in b{s^=u32::from(x);for _ in 0..8{s=(s>>1)^if s&1!=0{0xedb88320}else{0}}}!s}
fn frame(encoding:u8,now:u64,limit:u32,count:u32,next:Option<u64>,body:&[u8])->Vec<u8>{
    let mut b=b"STQ1\x01".to_vec();b.extend_from_slice(&[encoding,u8::from(next.is_none()),0]);b.extend_from_slice(&W);b.extend_from_slice(&now.to_le_bytes());b.extend_from_slice(&limit.to_le_bytes());b.extend_from_slice(&count.to_le_bytes());b.extend_from_slice(&next.unwrap_or(0).to_le_bytes());b.extend_from_slice(&(body.len()as u32).to_le_bytes());b.extend_from_slice(body);let crc=independent_crc(&b);b.extend_from_slice(&crc.to_le_bytes());b
}
fn fixed(events:&[Event<u64>])->Vec<u8>{let mut b=vec![];for e in events{b.extend_from_slice(&e.key.to_le_bytes());b.extend_from_slice(&e.due.to_le_bytes());b.extend_from_slice(&e.priority.to_le_bytes());b.extend_from_slice(&e.serial.to_le_bytes());}b}
fn repair(b:&mut[u8]){let n=b.len()-4;let c=independent_crc(&b[..n]);b[n..].copy_from_slice(&c.to_le_bytes());}
fn check(q:&ScopedQueue,m:&BTreeMap<u64,Event<u64>>,now:u64,next:Option<u64>,limit:usize){
    assert_eq!(q.now(),now);assert_eq!(q.next_serial(),next);assert_eq!(q.len(),m.len());assert_eq!(q.world(),W);assert_eq!(q.limit(),limit);
    assert_eq!(q.events_by_key().collect::<Vec<_>>(),m.values().copied().collect::<Vec<_>>());
    let c=&q.core;let mut vis=vec![false;c.slots.len()];for (p,&id)in c.heap.iter().enumerate(){let i=id as usize;assert!(!vis[i]);vis[i]=true;let n=c.node(id);assert_eq!(n.position,p as u32);assert_eq!(c.by_key[&n.event.key],id);if p>0{assert!(c.node(c.heap[(p-1)/2]).event<=n.event)}}
    let mut id=c.free;while id!=NONE{let i=id as usize;assert!(!vis[i]);vis[i]=true;id=match c.slots[i]{Slot::Vacant{next}=>next,_=>panic!()}}
    assert!(vis.into_iter().all(|x|x));for (&key,e)in m{let t=q.token_for(key).unwrap();assert_eq!(t.key(),key);assert_eq!(t.serial(),e.serial)}
}
#[test]fn canonical_wire_exact_fixed_and_compact(){
    let mut q=ScopedQueue::new(W,9,4).unwrap();let a=tok(q.schedule(300,10,-1).unwrap());let b=tok(q.schedule(0,9,0).unwrap());let c=tok(q.schedule(301,9,i16::MIN).unwrap());
    let es=[Event{key:0,due:9,priority:0,serial:1},Event{key:300,due:10,priority:-1,serial:0},Event{key:301,due:9,priority:i16::MIN,serial:2}];
    let fixed_bytes=frame(0,9,4,3,Some(3),&fixed(&es));let compact_body=[0,0,0,1,0xac,0x02,1,1,0,1,0,0xff,0xff,0x03,2];let compact_bytes=frame(1,9,4,3,Some(3),&compact_body);
    let f=q.snapshot(SnapshotEncoding::Fixed).unwrap();let v=q.snapshot(SnapshotEncoding::Compact).unwrap();let s=q.snapshot(SnapshotEncoding::Smallest).unwrap();
    assert_eq!(f.bytes(),fixed_bytes);assert_eq!(v.bytes(),compact_bytes);assert_eq!(s.bytes(),compact_bytes);
    for bytes in [&f,&v,&s]{let mut o=ScopedQueue::restore(W,bytes.bytes()).unwrap();assert_eq!(o.events_by_key().collect::<Vec<_>>(),es);assert_eq!(o.next_serial(),Some(3));assert_eq!(o.advance(),Err(Error::PendingDue));assert!(!o.cancel(c));assert_ne!(o.token_for(301),Some(c));
        assert_eq!(o.pop_due(),Some(es[2]));let z=tok(o.schedule(301,9,-2).unwrap());assert_eq!(z.serial(),3);assert!(!o.cancel(c));assert_eq!(o.pop_due().unwrap().priority,-2);assert_eq!(o.pop_due(),Some(es[0]));assert_eq!(o.advance(),Ok(10));assert_eq!(o.pop_due(),Some(es[1]));assert!(!o.cancel(a));assert!(!o.cancel(b));
    }
    assert_eq!(q.len(),3);assert_eq!(q.cancel(c),true);assert_eq!(q.len(),2);
}
#[test]fn serial_clock_u64max_and_empty_tie(){
    let empty=ScopedQueue::new(W,0,1).unwrap();assert_eq!(empty.snapshot(SnapshotEncoding::Smallest).unwrap().encoding(),WireEncoding::Fixed);
    let ev=Event{key:u64::MAX,due:u64::MAX,priority:i16::MAX,serial:u64::MAX-1};let input=frame(0,u64::MAX,2,1,Some(u64::MAX),&fixed(&[ev]));let mut q=ScopedQueue::restore(W,&input).unwrap();
    let t=q.token_for(u64::MAX).unwrap();assert_eq!(t.serial(),u64::MAX-1);assert_eq!(q.schedule_after(0,1,0),Err(Error::TickOverflow));let n=tok(q.schedule(0,u64::MAX,i16::MIN).unwrap());assert_eq!(n.serial(),u64::MAX);assert_eq!(q.next_serial(),None);assert_eq!(q.schedule(1,u64::MAX,0),Err(Error::Capacity));assert_eq!(q.advance(),Err(Error::PendingDue));
    for mode in [SnapshotEncoding::Fixed,SnapshotEncoding::Compact,SnapshotEncoding::Smallest]{let snap=q.snapshot(mode).unwrap();let mut r=ScopedQueue::restore(W,snap.bytes()).unwrap();assert_eq!(r.next_serial(),None);assert!(!r.cancel(t));assert!(!r.cancel(n));assert_eq!(r.pop_due().unwrap().serial,u64::MAX);assert_eq!(r.schedule(1,u64::MAX,0),Err(Error::SerialExhausted));assert_eq!(r.pop_due(),Some(ev));assert_eq!(r.advance(),Err(Error::TickOverflow));assert!(r.release_empty_capacity());let empty=r.snapshot(mode).unwrap();let mut x=ScopedQueue::restore(W,empty.bytes()).unwrap();assert_eq!(x.next_serial(),None);assert_eq!(x.now(),u64::MAX);assert_eq!(x.schedule(1,u64::MAX,0),Err(Error::SerialExhausted));}
}
#[test]fn hostile_exact_crc_length_key_serial_and_varint(){
    let e=Event{key:1,due:9,priority:0,serial:1};let f=frame(0,9,4,1,Some(2),&fixed(&[e]));
    assert!(matches!(ScopedQueue::restore(OTHER,&f),Err(SnapshotError::Identity)));
    for n in 0..f.len(){assert!(ScopedQueue::restore(W,&f[..n]).is_err())}let mut b=f.clone();b.push(0);assert!(ScopedQueue::restore(W,&b).is_err());
    let mut b=f.clone();*b.last_mut().unwrap()^=1;assert!(matches!(ScopedQueue::restore(W,&b),Err(SnapshotError::Checksum)));
    for (pos,new) in [(0,0),(4,2),(5,4),(6,1),(7,1),(32,0),(36,5),(48,0)]{let mut b=f.clone();b[pos]=new;repair(&mut b);assert!(ScopedQueue::restore(W,&b).is_err(),"mutated {pos}")}
    let cases=[(vec![e,Event{key:1,serial:0,..e}],SnapshotError::KeyOrder),(vec![e,Event{key:0,serial:0,..e}],SnapshotError::KeyOrder),(vec![e,Event{key:2,..e}],SnapshotError::DuplicateSerial),(vec![Event{serial:2,..e}],SnapshotError::SerialRange),(vec![Event{due:8,..e}],SnapshotError::PastDue)];
    for (events,err) in cases{let b=frame(0,9,4,events.len()as u32,Some(2),&fixed(&events));assert_eq!(ScopedQueue::restore(W,&b).err(),Some(err))}
    let b=frame(0,9,16385,0,Some(0),&[]);assert_eq!(ScopedQueue::restore(W,&b).err(),Some(SnapshotError::Limit));
    let mut malformed:Vec<(u64,u32,Vec<u8>,SnapshotError)>=vec![(0,1,vec![0x80,0,0,0,0],SnapshotError::NonCanonical),(0,1,vec![0,0x80,0,0,0],SnapshotError::NonCanonical),(0,1,vec![0,0,0x80,0,0],SnapshotError::NonCanonical),(0,1,vec![0,0,0,0x80,0],SnapshotError::NonCanonical),(0,2,vec![1,0,0,0,0,0,0,1],SnapshotError::KeyOrder),(u64::MAX,1,vec![0,1,0,0],SnapshotError::Overflow),(0,1,vec![0,0,0x80,0x80,0x04,0],SnapshotError::Overflow),(0,1,vec![0,0,0,0,1],SnapshotError::Length)];
    let mut base=vec![0xff;10];base.extend([0,0,0]);malformed.push((0,1,base,SnapshotError::Overflow));let mut base=vec![0xff;9];base.push(2);base.extend([0,0,0]);malformed.push((0,1,base,SnapshotError::Overflow));
    let mut base=vec![0xff;9];base.push(1);base.extend([0,0,0,1,0,0,1]);malformed.push((0,2,base,SnapshotError::Overflow));
    for(now,count,body,err) in malformed{let b=frame(1,now,4,count,Some(2),&body);assert_eq!(ScopedQueue::restore(W,&b).err(),Some(err),"{body:?}")}
    let huge=vec![0;SNAP_MAX_WIRE+1];assert_eq!(ScopedQueue::restore(W,&huge).err(),Some(SnapshotError::Length));assert!(matches!(ScopedQueue::new([0;16],0,1),Err(SnapshotError::Identity)));
}
fn rng(s:&mut u64)->u64{*s=s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*s^(*s>>27)}
#[test]fn random_exact_future_oracle_across_repeated_restore(){
    for start in [0,64,u64::MAX-1100,u64::MAX]{for limit in [1,17,128]{
        let mut q=ScopedQueue::new(W,start,limit).unwrap();let mut map=BTreeMap::new();let mut now=start;let mut next=Some(0u64);let mut h=start^0x3bde17ac;let mut prior=vec![];
        for i in 0..5000{let v=rng(&mut h);let key=v%223;let pr=(v>>16)as i16;
            match v%9{
                0..=3=>{let due=if i%13==0{now.saturating_sub(1)}else if i%23==0{u64::MAX}else{now.saturating_add(v%64)};
                    let got=q.schedule(key,due,pr);if due<now{assert_eq!(got,Err(Error::PastDue))}else if let Some(e)=map.get(&key){let e:&Event<u64>=e;assert!(matches!(got,Ok(ScopedSchedule::Duplicate(t)) if t.serial()==e.serial))}else if map.len()>=limit{assert_eq!(got,Err(Error::Capacity))}else{let serial=next.unwrap();let t=tok(got.unwrap());assert_eq!(t.serial(),serial);map.insert(key,Event{key,due,priority:pr,serial});prior.push(t);next=serial.checked_add(1);}},
                4=>{let old=q.token_for(key);if let Some(t)=old{assert!(q.cancel(t));map.remove(&key);assert!(!q.cancel(t));}else{assert!(!map.contains_key(&key))}},
                5|6=>{let expect=map.values().filter(|e|e.due==now).min_by_key(|e|(e.priority,e.serial)).copied();assert_eq!(q.pop_due(),expect);if let Some(e)=expect{map.remove(&e.key);if i%2==0{let t=tok(q.schedule(e.key,now,pr).unwrap());let serial=next.unwrap();assert_eq!(t.serial(),serial);map.insert(e.key,Event{key:e.key,due:now,priority:pr,serial});next=serial.checked_add(1)}}},
                7=>{let r=q.advance();if map.values().any(|e|e.due==now){assert_eq!(r,Err(Error::PendingDue))}else if let Some(n)=now.checked_add(1){now=n;assert_eq!(r,Ok(now))}else{assert_eq!(r,Err(Error::TickOverflow))}},
                _=>{let a=q.snapshot(SnapshotEncoding::Fixed).unwrap();let b=q.snapshot(SnapshotEncoding::Compact).unwrap();let c=q.snapshot(SnapshotEncoding::Smallest).unwrap();let exact=frame(0,now,limit as u32,map.len()as u32,next,&fixed(&map.values().copied().collect::<Vec<_>>()));assert_eq!(a.bytes(),exact);assert_eq!(c.bytes(),if b.bytes().len()<a.bytes().len(){b.bytes()}else{a.bytes()});
                    let mut resumed=ScopedQueue::restore(W,[&a,&b,&c][i%3].bytes()).unwrap();if let Some(t)=q.token_for(key){assert!(!resumed.cancel(t));}for &t in prior.iter().rev().take(3){assert!(!resumed.cancel(t))}check(&resumed,&map,now,next,limit);assert_eq!(resumed.snapshot(SnapshotEncoding::Fixed).unwrap().bytes(),a.bytes());assert_eq!(resumed.snapshot(SnapshotEncoding::Compact).unwrap().bytes(),b.bytes());q=resumed;}
            }if i%23==0{check(&q,&map,now,next,limit)}
        }check(&q,&map,now,next,limit);
    }}
}
#[test]fn maximum_dense_and_compact_larger_fallback(){
    let mut q=ScopedQueue::new(W,17,SNAP_MAX).unwrap();for i in (0..SNAP_MAX as u64).rev(){q.schedule(i,17+i%10,i as i16).unwrap();}
    let f=q.snapshot(SnapshotEncoding::Fixed).unwrap();let c=q.snapshot(SnapshotEncoding::Compact).unwrap();assert_eq!(f.bytes().len(),SNAP_HEADER+SNAP_MAX*26+4);assert!(c.bytes().len()<f.bytes().len());for x in [&f,&c]{let o=ScopedQueue::restore(W,x.bytes()).unwrap();assert_eq!(o.events_by_key().collect::<Vec<_>>(),q.events_by_key().collect::<Vec<_>>());assert_eq!(o.backing().high_water_slots,SNAP_MAX);}
    let e=Event{key:u64::MAX,due:u64::MAX,serial:u64::MAX,priority:i16::MIN};let input=frame(0,0,1,1,None,&fixed(&[e]));let q=ScopedQueue::restore(W,&input).unwrap();let c=q.snapshot(SnapshotEncoding::Compact).unwrap();assert_eq!(c.bytes().len(),SNAP_HEADER+33+4);assert_eq!(q.snapshot(SnapshotEncoding::Smallest).unwrap().encoding(),WireEncoding::Fixed);assert_eq!(ScopedQueue::restore(W,c.bytes()).unwrap().events_by_key().next(),Some(e));
}
