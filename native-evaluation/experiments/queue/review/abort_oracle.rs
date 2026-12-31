use std::collections::BinaryHeap;
use std::sync::{Arc,Mutex,atomic::{AtomicBool,AtomicUsize,Ordering},mpsc};
use std::thread;
use std::time::Duration;
type Cell=Arc<AtomicUsize>;
const LIMIT:Duration=Duration::from_secs(5);
struct Guard(Option<(mpsc::Sender<()>,mpsc::Receiver<()>)>);
impl Drop for Guard{fn drop(&mut self){if let Some((gate,go))=self.0.take(){gate.send(()).unwrap();go.recv_timeout(LIMIT).expect("drop gate timed out");}}}
enum Job{Save(u64),Free(Guard),Mesh(Guard),Light(Guard),Decorate(Guard),Finish(Guard),LightView(Guard),Generate(Guard)}
/* QUEUED */
struct Shared{queue:Mutex<BinaryHeap<Queued>>,aborted:AtomicBool}
struct Jobs(Cell);impl Jobs{fn notify_all(&self){self.0.fetch_add(1,Ordering::SeqCst);}}
struct Streaming{shared:Arc<Shared>,generating:Vec<i32>,decorating:usize,decorating_finals:Vec<i32>,finishing:Vec<i32>,viewing:Vec<i32>,waiting:Vec<i32>,meshing:Vec<i32>,lighting:Vec<i32>,jobs:Jobs}
impl Streaming{
 /* ABORT */
 fn check(&self){assert!(self.shared.aborted.load(Ordering::Relaxed));assert_eq!(self.decorating,0);assert!(self.generating.is_empty()&&self.decorating_finals.is_empty()&&self.finishing.is_empty()&&self.viewing.is_empty()&&self.waiting.is_empty()&&self.meshing.is_empty()&&self.lighting.is_empty());assert_eq!(self.jobs.0.load(Ordering::SeqCst),1);}
}
fn state()->Streaming{Streaming{shared:Arc::new(Shared{queue:Mutex::new(BinaryHeap::new()),aborted:AtomicBool::new(false)}),generating:vec![1],decorating:1,decorating_finals:vec![1],finishing:vec![1],viewing:vec![1],waiting:vec![1],meshing:vec![1],lighting:vec![1],jobs:Jobs(Arc::new(AtomicUsize::new(0)))}}
fn push(s:&Streaming,t:u64,id:u64,g:Guard){
 let j=match t{0=>Job::Save(id),1=>Job::Free(g),2=>Job::Mesh(g),3=>Job::Light(g),4=>Job::Decorate(g),5=>Job::Finish(g),6=>Job::LightView(g),_=>Job::Generate(g)};
 let urgent=t<2;s.shared.queue.lock().unwrap().push(Queued{order:id,priority:if urgent{i64::MIN}else{(id%4) as i64},at:if urgent{None}else{Some((1,2))},bias:0,job:j});}
fn saves(h:&mut BinaryHeap<Queued>)->Vec<u64>{let mut v=vec![];while let Some(j)=h.pop(){match j.job{Job::Save(id)=>v.push(id),_=>panic!("non-save survived abort")}}v}
fn main(){
 let is_new=std::env::args().nth(1).as_deref()==Some("new");let name=if is_new{"candidate"}else{"baseline"};
 // Count, order, and state under all save/free/non-save compositions on 9 ordered entries.
 for mask in 0..512u64{let mut s=state();let mut want=vec![];for i in 0..9{if mask&(1<<i)!=0{push(&s,0,i,Guard(None));want.push(i)}else{push(&s,1+i%7,i,Guard(None));}}s.abort_generation();s.check();assert_eq!(saves(&mut s.shared.queue.lock().unwrap()),want);}
 let mut empty=state();empty.abort_generation();empty.check();
 // Deliberately pre-poison the lock. Both skip queue cleanup, but still set aborted/clear/notify; don't imply recovery.
 let mut s=state();push(&s,2,0,Guard(None));let sh=s.shared.clone();std::panic::set_hook(Box::new(|_|{}));
 assert!(thread::spawn(move||{let _g=sh.queue.lock().unwrap();panic!("test lock poison")}).join().is_err());
 s.abort_generation();s.check();let guard=s.shared.queue.lock().err().expect("still poisoned").into_inner();assert_eq!(guard.len(),1);drop(guard);
 // Precise order with a blocking destructor: already-awake observer doesn't wait on a sleep timer.
 let mut s=state();let shared=s.shared.clone();let wake=s.jobs.0.clone();let(enter,wait)=mpsc::channel(); let (go,cont)=mpsc::channel();
 push(&s,0,1,Guard(None));push(&s,0,2,Guard(None));push(&s,2,0,Guard(Some((enter,cont))));
 let th=thread::spawn(move||{s.abort_generation();s.check();});
 wait.recv_timeout(LIMIT).expect("no destructor");assert!(shared.aborted.load(Ordering::SeqCst));assert_eq!(wake.load(Ordering::SeqCst),0);
 let during=shared.queue.try_lock().ok().map(|mut q|saves(&mut q));let count=during.as_ref().map_or(0,Vec::len);
 go.send(()).unwrap();th.join().unwrap();
 if is_new{assert_eq!(during,Some(vec![1,2]));}else{assert!(during.is_none());}
 let after=saves(&mut shared.queue.lock().unwrap());if is_new{assert_eq!(after.len(),0)}else{assert_eq!(after,vec![1,2])}
 println!("{name}: 512 save masks + empty + pre-poisoned guard passed; poll during blocked destructor obtains {count} saves; notify_all still not reached");
}
