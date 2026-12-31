//! Authored synthetic no-intervening-mutation due-set workloads.
use super::heap::{Indexed,BatchPolicy,BatchPath,BatchReport};use super::heap::queue::{Event,Schedule,TickQueue};
pub const NOW:u64=17;
pub const SENTINEL:Event<u64>=Event{key:u64::MAX,due:u64::MAX,priority:i16::MIN,serial:u64::MAX};
#[derive(Clone,Copy)]pub struct Case{pub name:&'static str,pub inserted:usize,pub live:usize,pub due:usize,pub cap:usize,pub ordered:bool}
pub const CASES:[Case;10]=[
 Case{name:"tiny_all64",inserted:64,live:64,due:64,cap:64,ordered:false},
 Case{name:"idle16384",inserted:16384,live:16384,due:0,cap:512,ordered:false},
 Case{name:"sparse1",inserted:16384,live:16384,due:1,cap:512,ordered:false},
 Case{name:"sparse64",inserted:16384,live:16384,due:64,cap:512,ordered:false},
 Case{name:"quarter4096",inserted:16384,live:16384,due:4096,cap:4096,ordered:false},
 Case{name:"dense90pct",inserted:16384,live:16384,due:14746,cap:16384,ordered:false},
 Case{name:"all_ordered",inserted:16384,live:16384,due:16384,cap:16384,ordered:true},
 Case{name:"all_shuffled",inserted:16384,live:16384,due:16384,cap:16384,ordered:false},
 Case{name:"split256",inserted:16384,live:16384,due:16384,cap:256,ordered:false},
 Case{name:"churn64",inserted:16384,live:64,due:64,cap:64,ordered:false},
];
pub const PATHS:[&str;4]=["direct","buffered","scan","adaptive"];
pub const CONSUMER_CELLS:usize=8192;
pub fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*h^(*h>>31)}
fn shuffle(a:&mut[u64],h:&mut u64){for i in (1..a.len()).rev(){a.swap(i,(rng(h)%(i as u64+1))as usize)}}
#[derive(Clone)]pub struct Plan{pub c:Case,pub initial:Vec<Event<u64>>,pub due:Vec<Event<u64>>,pub future:Vec<Event<u64>>,pub cancel:Vec<Event<u64>>,pub state:Vec<u64>,pub digest:u64}
pub fn plan(c:Case)->Plan{
 let mut key:Vec<_>=(0..c.inserted as u64).collect();let mut h=0x917abc_u64;if !c.ordered{shuffle(&mut key,&mut h)}
 let initial:Vec<_>=key.into_iter().enumerate().map(|(i,key)|{let v=rng(&mut h);Event{key,serial:i as u64,due:if key<c.due as u64{NOW}else{NOW+1+v%16},priority:if c.ordered{0}else{(v>>17)as i16}}}).collect();
 let mut due:Vec<_>=initial.iter().filter(|e|e.key<c.live as u64&&e.due==NOW).copied().collect();due.sort_unstable();assert_eq!(due.len(),c.due);
 let mut future:Vec<_>=initial.iter().filter(|e|e.key<c.live as u64&&e.due!=NOW).copied().collect();future.sort_unstable();assert_eq!(future.len(),c.live-c.due);
 let cancel=initial.iter().filter(|e|e.key>=c.live as u64).copied().collect();let mut states=consumer_state();let mut dig=0xcbf29ce484222325;for e in &due{consume(&mut states,&mut dig,*e)}
 Plan{c,initial,due,future,cancel,state:states,digest:dig}
}
pub fn make(p:&Plan)->Indexed<u64>{let mut q=Indexed::new(NOW,p.c.inserted).unwrap();for e in &p.initial{let Ok(Schedule::Inserted(t))=q.schedule(e.key,e.due,e.priority)else{panic!()};assert_eq!(t.serial,e.serial)}for e in &p.cancel{assert!(q.cancel(e.token()))}assert_eq!(q.len(),p.c.live);q}
pub fn consumer_state()->Vec<u64>{(0..CONSUMER_CELLS as u64).map(|i|i.wrapping_mul(0x9e3779b97f4a7c15)).collect()}
#[inline]pub fn consume(s:&mut[u64],h:&mut u64,e:Event<u64>){
 let a=(e.key as usize)&(CONSUMER_CELLS-1);let b=(a.rotate_left(3)^(e.serial as usize))&(CONSUMER_CELLS-1);
 // Order-sensitive deterministic scatter writes, not game logic.
 s[a]=s[a].wrapping_add(e.serial^e.priority as i64 as u64).rotate_left(13)^*h;
 s[b]=s[b].wrapping_add(s[a]).rotate_left(19);*h=(*h^s[a]^s[b]^e.key^e.serial).wrapping_mul(0x100000001b3);
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Counts{pub events:usize,pub calls:usize,pub bulk:usize,pub inspected:usize,pub scanned:usize,pub digest:u64}
fn account(r:BatchReport,c:&mut Counts){c.calls+=1;c.bulk+=usize::from(r.path==BatchPath::Bulk);c.inspected+=r.inspected;c.scanned+=r.heap_scanned;}
/// Distinct direct immediate per-event vs buffered original-order consumer.
/// Exact trace checked equally inside timed work; no queue mutation by
/// consumer. Caller-owned buffer reserved before entry.
pub fn run<const PATH:u8>(p:&Plan,q:&mut Indexed<u64>,out:&mut[Event<u64>],s:&mut[u64])->Counts{
 let mut c=Counts{digest:0xcbf29ce484222325,..Counts::default()};
 if PATH==0{
    loop{c.calls+=1;let Some(e)=q.pop_due()else{break};assert_eq!(e,p.due[c.events]);consume(s,&mut c.digest,e);c.events+=1;}
 }else{
    assert!(!out.is_empty());let policy=match PATH{1=>BatchPolicy::RepeatedPop,2=>BatchPolicy::ScanAllFit,3=>BatchPolicy::AdaptiveAllFit,_=>unreachable!()};
    loop{let r=q.drain_due_into(out,policy);account(r,&mut c);if r.removed==0{break}
        for &e in &out[..r.removed]{assert_eq!(e,p.due[c.events]);consume(s,&mut c.digest,e);c.events+=1;}
    }
 }
 c
}
pub fn check(p:&Plan,q:&mut Indexed<u64>,s:&[u64],c:Counts){
 assert_eq!(c.events,p.c.due);assert_eq!(c.digest,p.digest);assert_eq!(s,p.state);assert_eq!(q.now(),NOW);assert_eq!(q.len(),p.future.len());assert_eq!(q.metrics().peak_live,p.c.inserted);
 for e in &p.due{assert!(!q.cancel(e.token()))}let mut i=0;while i<p.future.len(){while q.now()<p.future[i].due{assert_eq!(q.pop_due(),None);q.advance().unwrap();}assert_eq!(q.pop_due(),Some(p.future[i]));i+=1;}assert_eq!(q.len(),0);
}
pub fn orders()->Vec<[usize;4]>{let mut o=vec![];for a in 0..4{for b in a+1..4{let mut rest=(0..4).filter(|&i|i!=a&&i!=b);let x=[a,rest.next().unwrap(),rest.next().unwrap(),b];o.push(x);o.push([x[3],x[2],x[1],x[0]])}}o}
