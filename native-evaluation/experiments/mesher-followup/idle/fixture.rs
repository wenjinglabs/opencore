use std::alloc::{GlobalAlloc,System,Layout};
use std::sync::{Arc,Mutex,OnceLock,mpsc};
use std::sync::atomic::{AtomicUsize,AtomicBool,Ordering::SeqCst};
use std::thread::{self,ThreadId};
use std::time::Duration;
#[derive(Debug,PartialEq)]
struct Output {
    sorted_words: Vec<[u32;6]>,
    tints: Vec<u32>,
    sources: Vec<mesher::TerrainSource>,
    sides: mesher::sides::Sides,
    packed: Vec<[u32;6]>,
}
fn mesh(n:usize) -> Output {
    use mesher::{TerrainVertex,TerrainSource,sides,packed};
    let mut solid=Vec::with_capacity(n*4);
    let mut tints=Vec::with_capacity(n);
    let mut sources=Vec::with_capacity(n);
    for i in 0..n{
        let x=(i%16)as f32;
        let z=((i/16)%16)as f32;
        let y=((i/256)%16)as f32+if i%11==0{0.5}else{0.0};
        let corner=[(0,0),(0,1),(1,1),(1,0)];
        for (j,(dx,dz)) in corner.into_iter().enumerate(){
            let g=((i+j)%256)as u32;
            solid.push(TerrainVertex{pos:[x+dx as f32,y,z+dz as f32],uv:[dx*32768,dz*32768],layer:7,light:0x40f0,color:0xff00_0000|g*0x010101});
        }
        sources.push(TerrainSource::new(i as u32,[(i%16)as i32,((i/256)%16)as i32,((i/16)%16)as i32],0,false));
        tints.push(packed::WHITE);
    }
    let sides=sides::sort_sourced(&mut solid,&mut tints,&mut sources);
    let packed=packed::layout(&solid,&tints);
    assert!(n==0 || !packed.is_empty());
    Output {sorted_words:solid.iter().map(mesher::words).collect(),tints,sources,sides,packed}
}
fn caps() -> [usize;6] { mesher::scratch_caps() }
fn bytes() -> usize { caps().iter().sum() }

static WATCH:[AtomicUsize;6]=[const{AtomicUsize::new(0)};6];
static FREED:AtomicUsize=AtomicUsize::new(0);
struct Alloc;
#[global_allocator] static G:Alloc=Alloc;
unsafe impl GlobalAlloc for Alloc{
 unsafe fn alloc(&self,l:Layout)->*mut u8{unsafe{System.alloc(l)}}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{unsafe{System.realloc(p,l,n)}}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){
  for (i,w) in WATCH.iter().enumerate(){if w.load(SeqCst)==p as usize{FREED.fetch_or(1<<i,SeqCst);}}
  unsafe{System.dealloc(p,l)}
 }
}
fn ordinary_thread_exit(){
 assert!(!jobs::register_current_worker_idle_cleanup(noop));
 thread::spawn(||{
  let _output=mesh(4096);
  assert!(caps().iter().all(|n|*n>0));
  assert!(!jobs::register_current_worker_idle_cleanup(noop));
  for (w,p) in WATCH.iter().zip(mesher::scratch_ptrs()){w.store(p,SeqCst);}
 }).join().unwrap();
 assert_eq!(FREED.load(SeqCst),63,"all six TLS buffers freed by thread teardown");
 for w in &WATCH{w.store(0,SeqCst);}
 println!("ordinary thread outside pool: register=false; all six TLS allocations freed on exit");
}
fn noop(){}
static TRIMS:OnceLock<Mutex<Option<mpsc::Sender<(ThreadId,usize)>>>>=OnceLock::new();
thread_local!{static TOUCHED:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
fn probe_trim(){
 if TOUCHED.with(|v|v.get()) {
  if let Some(tx)=TRIMS.get().and_then(|m|m.lock().unwrap().clone()){
   let _=tx.send((thread::current().id(),bytes()));
  }
 }
}
fn trims()->mpsc::Receiver<(ThreadId,usize)>{
 let (tx,rx)=mpsc::channel();
 *TRIMS.get_or_init(||Mutex::new(None)).lock().unwrap()=Some(tx);
 rx
}
fn trim_of(rx:&mpsc::Receiver<(ThreadId,usize)>,tid:ThreadId)->usize{
 let deadline=std::time::Instant::now()+Duration::from_secs(3);
 loop{
  let (thread,b)=rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())).unwrap();
  if tid==thread{return b}
 }
}
struct Job{
 ready:AtomicBool,
 expected:Arc<Output>,
 tx:mpsc::Sender<(ThreadId,usize,usize)>,
 fill_slots:bool,
}
static DUP_RUNS:AtomicUsize=AtomicUsize::new(0);
fn dup_hook(){DUP_RUNS.fetch_add(1,SeqCst);}
impl jobs::Source for Job{
 fn next(&self)->Option<jobs::Rank>{self.ready.load(SeqCst).then_some(jobs::Rank::new(jobs::Class::Urgent,0))}
 fn run(&self,_:usize)->bool{
  if !self.ready.swap(false,SeqCst){return false}
  let before=if TOUCHED.with(|v|v.get()){bytes()}else{0};
  assert_eq!(mesh(4096),*self.expected);
  TOUCHED.with(|v|v.set(true));
  if self.fill_slots{
   // Both actual mesher hooks already registered. Duplicate static hook
   // deliberately consumes six remaining bounded slots. Seventh fails safely.
   for _ in 0..6{assert!(jobs::register_current_worker_idle_cleanup(dup_hook))}
   assert!(!jobs::register_current_worker_idle_cleanup(noop));
  }
  self.tx.send((thread::current().id(),before,bytes())).unwrap();
  true
 }
}
fn job(expected:Arc<Output>,fill_slots:bool)->(Arc<Job>,mpsc::Receiver<(ThreadId,usize,usize)>){
 let (tx,rx)=mpsc::channel();(Arc::new(Job{ready:AtomicBool::new(true),expected,tx,fill_slots}),rx)
}
fn rec(rx:&mpsc::Receiver<(ThreadId,usize,usize)>)->(ThreadId,usize,usize){rx.recv_timeout(Duration::from_secs(3)).unwrap()}
fn deregister_then_resume(expected:Arc<Output>){
 let trims=trims();
 let pool=jobs::Pool::with_idle_release(1,"registry-test",Duration::from_millis(100));
 let (first,rx)=job(expected.clone(),true);
 let reg=pool.register(first.clone());
 let (tid,before,cap)=rec(&rx);assert_eq!(before,0);assert!(cap>0);
 let weak=Arc::downgrade(&first);
 drop(reg);drop(first); // Last source disappears before physical timeout.
 assert_eq!(trim_of(&trims,tid),0);
 assert!(weak.upgrade().is_none(),"registry must not keep Source Arc alive");
 assert_eq!(DUP_RUNS.load(SeqCst),6);
 let (next,rx)=job(expected,false);
 for cycle in 0..3{
  next.ready.store(true,SeqCst);
  let reg=pool.register(next.clone());
  let (id,before,after)=rec(&rx);assert_eq!((id,before,after),(tid,0,cap));
  drop(reg);
  assert_eq!(trim_of(&trims,tid),0);
  assert_eq!(DUP_RUNS.load(SeqCst),6*(cycle+2));
 }
 println!("last Source unregistered before timeout: {cap}B->0, same worker refilled and reclaimed on 3 more cycles even with 8 registry slots occupied");
}
struct Busy{alive:AtomicBool}
impl jobs::Source for Busy{
 fn next(&self)->Option<jobs::Rank>{self.alive.load(SeqCst).then_some(jobs::Rank::new(jobs::Class::Near,0))}
 fn run(&self,_:usize)->bool{thread::sleep(Duration::from_millis(2));true}
}
fn quiet_does_not_release(expected:Arc<Output>){
 let trims=trims();
 let pool=jobs::Pool::with_idle_release(1,"quiet-test",Duration::from_millis(70));
 let busy=Arc::new(Busy{alive:AtomicBool::new(true)});let busyreg=pool.register(busy.clone());
 let (source,rx)=job(expected,false);let reg=pool.register(source);
 let (id,before,retained)=rec(&rx);assert_eq!(before,0);
 // release_quiet_sources calls allocator trim while busy source keeps this
 // worker active. Its caches must not release until physical timeout.
 assert_eq!(trim_of(&trims,id),retained);
 drop(reg);
 busy.alive.store(false,SeqCst);busyreg.notify_all();
 assert_eq!(trim_of(&trims,id),0);
 println!("quiet source retained {retained}B while actual physical worker stayed active");
}
fn main(){
 ordinary_thread_exit();
 // Generate oracle on ordinary thread; registration cannot leak to pool.
 let expected=Arc::new(mesh(4096));
 deregister_then_resume(expected.clone());
 quiet_does_not_release(expected);
 println!("PASS exact scheduler TLS registry, last source retirement, resume, slot exhaustion, duplicates, quiet source, normal thread destructor");
}
