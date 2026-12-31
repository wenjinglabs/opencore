// Regression witness for the pinned scheduling API. Compile with the pinned jobs.rs beside this file.
// Only the guest-stack builder, process priority, census and allocator purge are stubbed.
#![allow(dead_code)]
extern crate self as horizon_guest_stack;
pub fn builder()->std::thread::Builder { std::thread::Builder::new() }
pub fn behind_server() {}
pub fn default_workers()->usize {2}
pub fn release_free_memory() {}
pub const HEAP_CENSUS:bool=false;
pub mod heap_census{pub fn tag(_: &str) {}}
#[path="jobs.rs"] mod jobs;
use std::{sync::{Arc,Condvar,Mutex,mpsc,atomic::{AtomicUsize,Ordering}},thread,time::{Duration,Instant}};
struct Hold {
    slots:AtomicUsize, start:mpsc::Sender<()>, gate:(Mutex<bool>,Condvar)
}
impl jobs::Source for Hold {
    fn next(&self)->Option<jobs::Rank>{(self.slots.load(Ordering::SeqCst)>0).then_some(jobs::Rank::new(jobs::Class::Near,0))}
    fn run(&self,_:usize)->bool{
        if self.slots.fetch_update(Ordering::SeqCst,Ordering::SeqCst,|n|n.checked_sub(1)).is_err(){return false}
        self.start.send(()).unwrap();
        drop(self.gate.1.wait_while(self.gate.0.lock().unwrap(),|go|!*go).unwrap());
        true
    }
}
struct Quiet(mpsc::Sender<(usize,usize)>);
impl jobs::Source for Quiet{
    fn next(&self)->Option<jobs::Rank>{None}
    fn run(&self,_:usize)->bool{false}
    fn idle(&self,logical:usize){
        let t=thread::current();
        let physical=t.name().unwrap().strip_prefix("probe-").unwrap().parse().unwrap();
        self.0.send((physical,logical)).unwrap();
    }
}
fn main(){
    let delay=Duration::from_millis(50);
    let pool=jobs::Pool::with_idle_release(2,"probe",delay);
    let (tx,rx)=mpsc::channel();let (it,ir)=mpsc::channel();
    let hold=Arc::new(Hold{slots:2.into(),start:tx,gate:(Mutex::new(false),Condvar::new())});
    let _hr=pool.register(hold.clone());
    for _ in 0..2 {rx.recv_timeout(Duration::from_secs(5)).unwrap();}
    let _qr=pool.register(Arc::new(Quiet(it)));
    // Both workers have run jobs and are still held when the source becomes quiet.
    thread::sleep(delay*3);
    *hold.gate.0.lock().unwrap()=true;hold.gate.1.notify_all();
    let a=ir.recv_timeout(Duration::from_secs(5)).unwrap();
    let b=ir.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(a.0==b.0 && a.1==0 && b.1==1,"quiet fan-out:{a:?}{b:?}");
    // The true idle callbacks later come from each owning physical worker.
    let deadline=Instant::now()+Duration::from_secs(5);
    let mut later=vec![];
    for _ in 0..2 {later.push(ir.recv_timeout(deadline.saturating_duration_since(Instant::now())).unwrap());}
    later.sort();
    assert_eq!(&later,&[(0,0),(1,1)]);
    println!("quiet-source fan-out (physical,requested): {a:?} {b:?}; physical idle later: {later:?}");
}
