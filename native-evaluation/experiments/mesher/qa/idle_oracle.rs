#![allow(dead_code)]
use std::sync::{Arc,Mutex};
use std::sync::atomic::{AtomicBool,AtomicUsize,Ordering::SeqCst};
use std::time::{Duration,Instant};
mod jobs;
fn default_workers()->usize{1}
fn behind_server(){}
fn release_free_memory(){}
const HEAP_CENSUS:bool=false;
mod heap_census{pub fn tag(_: &str){}}
mod mesher {
    pub mod sides {
        type TerrainVertex=[u32;6];type TerrainSource=[u32;2];
        ::SORT::
        pub fn warm(){SORT_SCRATCH.with_borrow_mut(|s|{
           s.slots.resize(4096,1);s.keys.resize(2048,1);s.sorted.resize(1024,[[1;6];4]);s.tints.resize(512,1);s.sources.resize(256,[1;2]);});}
        pub fn cap()->usize{ SORT_SCRATCH.with_borrow(|s|s.slots.capacity()+s.keys.capacity()*8+s.sorted.capacity()*96+s.tints.capacity()*4+s.sources.capacity()*8) }
    }
    pub mod packed {
        ::PACKED::
        pub fn warm(){RECORDS_SCRATCH.with_borrow_mut(|v|v.resize(4096,Some([3;6])));}
        pub fn cap()->usize{RECORDS_SCRATCH.with_borrow(|v|v.capacity()*size_of::<Option<[u32;6]>>())}
    }
    ::RELEASE::
    pub fn cap()->usize{sides::cap()+packed::cap()}
    pub fn warm(){sides::warm();packed::warm();}
}
#[derive(Default)]
struct Stats {
    spin:AtomicBool,
    first_job:AtomicBool,
    quiet:AtomicUsize,
    warm:Mutex<Vec<(std::thread::ThreadId,usize,usize)>>,
    // Observe *after* release wrapper via separate pool source registered later.
    after:Mutex<Vec<(std::thread::ThreadId,usize)>>,
}
struct Renderer(Arc<Stats>);
impl jobs::Source for Renderer {
    fn next(&self)->Option<jobs::Rank>{None}
    fn run(&self,_:usize)->bool{false}
    fn idle(&self,_:usize){self.0.quiet.fetch_add(1,SeqCst);}
    ::HOOK::
}
struct Burner(Arc<Stats>);
impl jobs::Source for Burner {
    fn next(&self)->Option<jobs::Rank>{self.0.spin.load(SeqCst).then_some(jobs::Rank::new(jobs::Class::Near,0))}
    fn run(&self,_:usize)->bool{
        if self.0.first_job.swap(false,SeqCst){
            let before=mesher::cap();mesher::warm();let after=mesher::cap();
            self.0.warm.lock().unwrap().push((std::thread::current().id(),before,after));
        }
        std::thread::sleep(Duration::from_millis(1));true
    }
    fn worker_idle_current_thread(&self){if !self.0.warm.lock().unwrap().is_empty(){self.0.after.lock().unwrap().push((std::thread::current().id(),mesher::cap()));}}
}
fn wait(mut check:impl FnMut()->bool){let until=Instant::now()+Duration::from_secs(2);while !check(){assert!(Instant::now()<until,"idle/oracle timeout");std::thread::sleep(Duration::from_millis(1))}}
fn main(){
    let hold=Duration::from_millis(35);
    let pool=jobs::Pool::with_idle_release(1,"qa-mesh",hold);
    let s=Arc::new(Stats::default());
    s.spin.store(true,SeqCst);s.first_job.store(true,SeqCst);
    let reg=pool.register(Arc::new(Renderer(s.clone())));
    let burn=pool.register(Arc::new(Burner(s.clone())));
    wait(||s.warm.lock().unwrap().len()==1);
    // Even while the renderer is logically quiet, its logical idle must not clear
    // process-pool TLS or falsely issue the current-thread hook.
    wait(||s.quiet.load(SeqCst)>0);
    assert!(s.after.lock().unwrap().is_empty());
    s.first_job.store(true,SeqCst);
    wait(||s.warm.lock().unwrap().len()==2);
    let w=s.warm.lock().unwrap().clone();assert!(w[0].2>0);assert_eq!(w[0].1,0);assert_eq!(w[1].1,w[0].2);
    s.spin.store(false,SeqCst);
    wait(||!s.after.lock().unwrap().is_empty());
    assert_eq!(s.after.lock().unwrap()[0],(w[0].0,0));
    s.first_job.store(true,SeqCst);s.spin.store(true,SeqCst);burn.notify_all();
    wait(||s.warm.lock().unwrap().len()==3);
    assert_eq!(s.warm.lock().unwrap()[2],w[0]);
    // When the final renderer unregisters before timeout, default callbacks cannot free
    // render TLS. This bounds the optimization's lifecycle claim.
    drop(reg);s.spin.store(false,SeqCst);
    wait(||s.after.lock().unwrap().len()>=2);
    assert_eq!(s.after.lock().unwrap()[1],(w[0].0,w[0].2));
    println!("real pool idle callbacks: hot + logical-quiet retained {} bytes, physical idle freed all, next-use rebuilt on same thread; last renderer unregistered before idle retained {}",w[0].2,w[0].2);
}
