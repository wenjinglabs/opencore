//! Authored synthetic queues and independent canonical snapshot byte oracle.
use super::heap::*;use super::heap::queue::{Event,Error};
pub const WORLD:[u8;16]=[43;16];
#[derive(Clone,Copy)]pub struct Case{pub name:&'static str,pub count:usize,pub mode:u8}
pub const CASES:[Case;7]=[
    Case{name:"empty",count:0,mode:0},Case{name:"small_near32",count:32,mode:1},Case{name:"dense_near16384",count:16384,mode:1},Case{name:"far_random4096",count:4096,mode:2},Case{name:"churn_retained64",count:64,mode:3},Case{name:"entropy_hi_serial4096",count:4096,mode:4},Case{name:"near_max512",count:512,mode:5},
];
pub const MODES:[SnapshotEncoding;3]=[SnapshotEncoding::Fixed,SnapshotEncoding::Compact,SnapshotEncoding::Smallest];
pub const NAMES:[&str;3]=["fixed","compact","smallest"];
pub fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*h^(*h>>31)}
fn shuffle<T>(a:&mut[T],s:&mut u64){for i in (1..a.len()).rev(){a.swap(i,(rng(s)%(i as u64+1))as usize)}}
pub fn hash(mut h:u64,x:u64)->u64{h^=x;h.wrapping_mul(0x100000001b3)}
pub fn checksum(b:&[u8])->u32{let mut c=!0u32;for &v in b{c^=u32::from(v);for _ in 0..8{c=(c>>1)^if c&1!=0{0xedb88320}else{0}}}!c}
fn leb(mut v:u64,b:&mut Vec<u8>){loop{let r=(v%128)as u8;v/=128;if v==0{b.push(r);break}b.push(r+128)}}
pub fn expected(mode:WireEncoding,now:u64,limit:usize,next:Option<u64>,ev:&[Event<u64>])->Vec<u8>{
 let mut body=vec![];let mut before=0;
 for e in ev{match mode{
    WireEncoding::Fixed=>{body.extend(e.key.to_le_bytes());body.extend(e.due.to_le_bytes());body.extend(e.priority.to_le_bytes());body.extend(e.serial.to_le_bytes())},
    WireEncoding::Compact=>{leb(e.key-before,&mut body);leb(e.due-now,&mut body);let p=i32::from(e.priority);leb(if p>=0{(2*p)as u64}else{(-2*p-1)as u64},&mut body);leb(e.serial,&mut body);before=e.key;},
 }}
 let mut b=b"STQ1\x01".to_vec();b.push(u8::from(mode==WireEncoding::Compact));b.push(u8::from(next.is_none()));b.push(0);b.extend(WORLD);b.extend(now.to_le_bytes());b.extend((limit as u32).to_le_bytes());b.extend((ev.len()as u32).to_le_bytes());b.extend(next.unwrap_or(0).to_le_bytes());b.extend((body.len()as u32).to_le_bytes());b.extend(body);let tag=checksum(&b);b.extend(tag.to_le_bytes());b
}
pub struct Plan{pub now:u64,pub limit:usize,pub input:Vec<Event<u64>>,pub cancel:Vec<u64>,pub fixture:Option<Vec<u8>>,pub final_events:Vec<Event<u64>>,pub next:Option<u64>}
pub fn plan(c:Case)->Plan{
 let limit=if c.mode==0{32}else if c.mode==3{16384}else{c.count.max(1)};let now=if c.mode==5{u64::MAX-8}else{17};let n=if c.mode==3{16384}else{c.count};let mut seed=0x643aff0b713dbu64;let mut indices:Vec<_>=(0..n as u64).collect();shuffle(&mut indices,&mut seed);
 let mut events=Vec::with_capacity(n);for(i,j)in indices.into_iter().enumerate(){let v=rng(&mut seed);let key=if matches!(c.mode,2|4|5){j.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(0xaeea_1123_4455_9988)}else{j};let due=match c.mode{2|4=>if i%19==0{now}else{v.max(now)},5=>now+(v%9),_=>now+v%65};let serial=if c.mode==4{u64::MAX-n as u64+i as u64+1}else if c.mode==5{u64::MAX-n as u64+i as u64}else{i as u64};let priority=if matches!(c.mode,2|4|5){(v>>31)as i16}else{((v%7)as i16)-3};events.push(Event{key,due,priority,serial})}
 let next=if c.mode==4{None}else if c.mode==5{Some(u64::MAX)}else{Some(n as u64)};
 let mut live=events.clone();live.sort_unstable_by_key(|e|e.key);
 let cancel=if c.mode==3{live[c.count..].iter().map(|e|e.key).collect::<Vec<_>>()}else{vec![]};if c.mode==3{live.truncate(c.count);}
 let fixture=matches!(c.mode,4|5).then(||expected(WireEncoding::Fixed,now,limit,next,&live));
 Plan{now,limit,input:events,cancel,fixture,final_events:live,next}
}
pub fn make(p:&Plan)->ScopedQueue{
 let q=if let Some(input)=&p.fixture{ScopedQueue::restore(WORLD,input).unwrap()}else{let mut q=ScopedQueue::new(WORLD,p.now,p.limit).unwrap();for e in &p.input{let ScopedSchedule::Inserted(t)=q.schedule(e.key,e.due,e.priority).unwrap()else{panic!()};assert_eq!(t.serial(),e.serial)}for &key in &p.cancel{assert!(q.cancel(q.token_for(key).unwrap()));}q};
 assert_eq!(q.next_serial(),p.next);assert_eq!(q.events_by_key().len(),p.final_events.len());assert!(q.events_by_key().eq(p.final_events.iter().copied()));q
}
pub fn state_digest(p:&Plan)->u64{let mut h=0xcbf29ce484222325;for e in &p.final_events{for x in [e.key,e.due,e.priority as i64 as u64,e.serial]{h=hash(h,x)}}h}
pub fn verify(p:&Plan,src:&ScopedQueue,mut out:ScopedQueue,fixed:&[u8],compact:&[u8])->u64{
 assert_eq!(out.world(),WORLD);assert_eq!(out.now(),p.now);assert_eq!(out.limit(),p.limit);assert_eq!(out.next_serial(),p.next);assert!(out.events_by_key().eq(p.final_events.iter().copied()));
 assert_eq!(out.snapshot(SnapshotEncoding::Fixed).unwrap().bytes(),fixed);assert_eq!(out.snapshot(SnapshotEncoding::Compact).unwrap().bytes(),compact);
 assert_eq!(out.backing().high_water_slots,p.final_events.len());let mut at_now:Vec<_>=p.final_events.iter().filter(|e|e.due==p.now).copied().collect();at_now.sort_unstable();
 if let Some(e)=p.final_events.first(){assert!(!out.cancel(src.token_for(e.key).unwrap()));assert_eq!(out.len(),p.final_events.len());}
 if !at_now.is_empty(){assert_eq!(out.advance(),Err(Error::PendingDue))}let mut trace=0xcbf29ce484222325;
 for e in &at_now{
    let x=out.pop_due().unwrap();assert_eq!(&x,e);trace=hash(hash(trace,x.key),x.serial);
 }
 assert_eq!(out.pop_due(),None);let n=out.now();if let Some(n2)=n.checked_add(1){assert_eq!(out.advance(),Ok(n2))}else{assert_eq!(out.advance(),Err(Error::TickOverflow))}
 for e in p.final_events.iter().filter(|e|e.due!=p.now){let t=out.token_for(e.key).unwrap();assert_eq!(t.serial(),e.serial);assert!(out.cancel(t));assert!(!out.cancel(t));trace=hash(hash(trace,e.key),e.serial)}
 assert_eq!(out.len(),0);trace
}
