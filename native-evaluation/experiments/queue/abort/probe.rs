// Local stand-ins for the private queue payloads. abort_generation, Queued and
// its real comparison impls are inserted from digest-checked upstream text.
use std::{
 collections::BinaryHeap,
 ops::{Deref,DerefMut},
 sync::{Arc,Weak,Mutex,MutexGuard,TryLockError,mpsc,atomic::{AtomicBool,AtomicU64,Ordering}},
 time::{Duration,Instant},
};
#[allow(dead_code)]
enum Job { Save(Payload), Mesh(Payload), Light(Payload), Free(Payload), Other(Payload) }
impl Job {
 fn payload(&self)->&Payload { match self {Self::Save(p)|Self::Mesh(p)|Self::Light(p)|Self::Free(p)|Self::Other(p)=>p}}
}
// EXACT_QUEUED
struct Queue {
 inner:Mutex<BinaryHeap<Queued>>,
 held_ns:AtomicU64,
}
struct TrackedGuard<'a>{guard:MutexGuard<'a,BinaryHeap<Queued>>,counter:&'a AtomicU64,since:Instant}
impl Deref for TrackedGuard<'_>{type Target=BinaryHeap<Queued>;fn deref(&self)->&Self::Target{&self.guard}}
impl DerefMut for TrackedGuard<'_>{fn deref_mut(&mut self)->&mut Self::Target{&mut self.guard}}
impl Drop for TrackedGuard<'_>{fn drop(&mut self){self.counter.fetch_add(self.since.elapsed().as_nanos() as u64,Ordering::Relaxed);}}
impl Queue{
 fn lock(&self)->Result<TrackedGuard<'_>,()>{
  self.inner.lock().map(|g|TrackedGuard{guard:g,counter:&self.held_ns,since:Instant::now()}).map_err(|_|())
 }
}
struct Shared{queue:Queue,aborted:AtomicBool}
struct Jobs(AtomicU64);
impl Jobs{fn notify_all(&self){self.0.fetch_add(1,Ordering::Relaxed);}}
struct Streaming{
 shared:Arc<Shared>,jobs:Jobs,generating:Vec<u8>,decorating:usize,decorating_finals:Vec<u8>,
 finishing:Vec<u8>,viewing:Vec<u8>,waiting:Vec<u8>,meshing:Vec<u8>,lighting:Vec<u8>,
}
impl Streaming{
 fn new()->Self{Self{shared:Arc::new(Shared{queue:Queue{inner:Mutex::new(BinaryHeap::new()),held_ns:AtomicU64::new(0)},aborted:AtomicBool::new(false)}),jobs:Jobs(AtomicU64::new(0)),generating:vec![1],decorating:1,decorating_finals:vec![1],finishing:vec![1],viewing:vec![1],waiting:vec![1],meshing:vec![1],lighting:vec![1]}}
 // EXACT_ABORT
 fn check_state(&self,n:u64){
  assert!(self.shared.aborted.load(Ordering::SeqCst));assert_eq!(self.jobs.0.load(Ordering::Relaxed),n);
  assert!(self.generating.is_empty()&&self.decorating==0&&self.decorating_finals.is_empty()&&self.finishing.is_empty()&&self.viewing.is_empty()&&self.waiting.is_empty()&&self.meshing.is_empty()&&self.lighting.is_empty());
 }
}
struct Gate{entered:mpsc::SyncSender<()>,resume:Mutex<mpsc::Receiver<()>>}
struct Audit{shared:Weak<Shared>,events:Mutex<Vec<(u64,bool)>>,gate:Option<(u64,Gate)>}
struct Payload{id:u64,audit:Option<Arc<Audit>>,_blocks:Vec<Vec<u8>>}
impl Drop for Payload{
 fn drop(&mut self){if let Some(a)=&self.audit{
  let s=a.shared.upgrade().expect("release while application holds shared");
  let unlocked=match s.queue.inner.try_lock(){Ok(_)=>true,Err(TryLockError::WouldBlock)=>false,Err(TryLockError::Poisoned(_))=>panic!("unexpected poisoned audit")};
  a.events.lock().unwrap().push((self.id,unlocked));
  if let Some((id,g))=&a.gate && self.id==*id{
   g.entered.send(()).unwrap();g.resume.lock().unwrap().recv_timeout(Duration::from_secs(10)).unwrap();
  }
 }}
}
fn enqueue(s:&Streaming,id:u64,save:bool,a:Option<&Arc<Audit>>,blocks:usize){
 let p=Payload{id,audit:a.cloned(),_blocks:(0..blocks).map(|i|vec![(id as u8).wrapping_add(i as u8);(i%3+1)*128]).collect()};
 let job=if save{Job::Save(p)}else{match id%4{0=>Job::Free(p),1=>Job::Mesh(p),2=>Job::Light(p),_=>Job::Other(p)}};
 let at=if matches!(&job,Job::Save(_)|Job::Free(_)){None}else{Some(((id%19) as i32,0))};
 let priority=at.map_or(i64::MIN,|_|(id%7) as i64);
 s.shared.queue.inner.lock().unwrap().push(Queued{priority,at,bias:0,order:id,job});
}
const NEW:bool=cfg!(candidate);
fn qa(){
 let mut cases=0;let mut drops=0;let mut saved=0;
 for n in [0u64,1,4,12,63,128,513,1024] {for salt in 0..8 {for threshold in [0,1,5,13,47,97]{
  let mut s=Streaming::new();let mut ids=vec![];let mut expected=vec![];
  let a=Arc::new(Audit{shared:Arc::downgrade(&s.shared),events:Mutex::new(vec![]),gate:None});
  for i in 0..n{let save=(i*31+salt*17)%97<threshold;enqueue(&s,i,save,Some(&a),0);if save{ids.push(i)}else{expected.push(i)}}
  s.abort_generation();s.check_state(1);
  let events=a.events.lock().unwrap().clone();
  assert!(events.iter().all(|e|e.1==NEW));let mut got:Vec<_>=events.iter().map(|e|e.0).collect();got.sort_unstable();assert_eq!(got,expected);
  s.abort_generation();s.check_state(2);assert_eq!(events.len(),a.events.lock().unwrap().len());
  let mut saved_ids=vec![];loop{let q=s.shared.queue.inner.lock().unwrap().pop();match q{None=>break,Some(q)=>{assert!(matches!(q.job,Job::Save(_)));saved_ids.push(q.job.payload().id)}}}
  assert_eq!(saved_ids,ids);let ev=a.events.lock().unwrap();assert_eq!(ev.len(),n as usize);
  drops+=expected.len();saved+=ids.len();cases+=1;
 }}}
 println!("heap/clear/notify/repeat cases={cases} cancelled_drops={drops} save_jobs={saved} cancelled_drop_observed_mutex_available={NEW}");
 // Already-awake worker trying nonblocking pop while a real destructor is gated.
 let mut s=Streaming::new();let (etx,erx)=mpsc::sync_channel(1);let(rtx,rrx)=mpsc::sync_channel(1);
 let a=Arc::new(Audit{shared:Arc::downgrade(&s.shared),events:Mutex::new(vec![]),gate:Some((1,Gate{entered:etx,resume:Mutex::new(rrx)}))});
 enqueue(&s,1,false,Some(&a),2);enqueue(&s,2,true,Some(&a),0);
 let shared=s.shared.clone();
 let t=std::thread::spawn(move||{s.abort_generation();s.check_state(1);s});
 erx.recv_timeout(Duration::from_secs(10)).unwrap();
 let early=match shared.queue.inner.try_lock(){Ok(mut q)=>q.pop(),Err(TryLockError::WouldBlock)=>None,Err(_)=>panic!()};
 assert_eq!(early.is_some(),NEW);
 rtx.send(()).unwrap();let s=t.join().unwrap();
 let saved=early.or_else(||s.shared.queue.inner.lock().unwrap().pop()).unwrap();assert_eq!(saved.job.payload().id,2);drop(saved);
 assert!(shared.queue.inner.lock().unwrap().is_empty());assert_eq!(a.events.lock().unwrap().len(),2);
 println!("while destructor gated: save accessible early={NEW}; save executed exactly once by simulated worker");
 // Poison is not repaired by abort_generation in either revision.
 let mut s=Streaming::new();enqueue(&s,0,false,None,0);let sh=s.shared.clone();
 let _=std::thread::spawn(move||{let _g=sh.queue.inner.lock().unwrap();panic!("intentionally poison")}).join();
 s.abort_generation();s.check_state(1);assert_eq!(s.shared.queue.inner.lock().err().unwrap().into_inner().len(),1);
 println!("poisoned queue left intact; coordinator clear + notification preserved");
}
fn bench(){
 for (name,n,blocks,save_stride,reps) in [("empty",0,0,1,4000),("all_save",1024,0,1,30),("light_mix",4096,0,7,30),("owned_blocks",1024,8,13,25)]{
  let mut total=0u128;let mut held=0;let mut expected=0usize;
  for _ in 0..reps{
   let mut s=Streaming::new();for i in 0..n{enqueue(&s,i as u64,i%save_stride==0,None,blocks);}
   let t=Instant::now();s.abort_generation();total+=t.elapsed().as_nanos();held+=s.shared.queue.held_ns.load(Ordering::Relaxed);
   let sz=s.shared.queue.inner.lock().unwrap().len();assert_eq!(sz,(n+save_stride-1)/save_stride);expected+=sz;
  }
  println!("{name},{n},{blocks},{reps},{total},{held},{expected}");
 }
}
fn main(){if std::env::args().any(|x|x=="bench"){bench()}else{qa()}}
