use std::sync::{Arc,Barrier,Mutex,mpsc};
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

fn direct_isolation(){
    let gate=Arc::new(Barrier::new(2));
    let a=gate.clone();
    thread::scope(|s|{
        let one=s.spawn(move||{
            let expected=mesh(4096);
            let initial=caps();
            assert!(initial.iter().all(|&n|n>0));
            a.wait();
            mesher::release_worker_scratch();
            assert_eq!(caps(),[0;6]);
            mesher::release_worker_scratch(); assert_eq!(caps(),[0;6]);
            a.wait();
            assert_eq!(mesh(4096),expected);
            assert_eq!(caps(),initial);
            initial
        });
        let two=s.spawn(move||{
            let expected=mesh(8192);
            let initial=caps();
            assert!(initial.iter().all(|&n|n>0));
            gate.wait(); gate.wait();
            assert_eq!(caps(),initial,"one worker released another worker's TLS");
            assert_eq!(mesh(8192),expected);
            mesher::release_worker_scratch();assert_eq!(caps(),[0;6]);
            initial
        });
        println!("direct per-thread reclaimed: {:?} and {:?}",one.join().unwrap(),two.join().unwrap());
    });
}
#[derive(Debug)]
enum Event{
    Run(usize,ThreadId,usize),
    LogicalIdle(usize,ThreadId,usize),
    PhysicalIdle(ThreadId,usize,usize),
}
struct Source {
    left:AtomicUsize,
    entered:Option<Barrier>,
    expected: Arc<Output>,
    tx:mpsc::Sender<Event>,
}
impl jobs::Source for Source {
    fn next(&self)->Option<jobs::Rank>{
        (self.left.load(SeqCst)>0).then_some(jobs::Rank::new(jobs::Class::Urgent,0))
    }
    fn run(&self,worker:usize)->bool{
        if self.left.fetch_update(SeqCst,SeqCst,|n|n.checked_sub(1)).is_err(){return false}
        let out=mesh(4096);
        assert_eq!(out,*self.expected);
        self.tx.send(Event::Run(worker,thread::current().id(),bytes())).unwrap();
        if let Some(b)=&self.entered{b.wait();}
        true
    }
    fn idle(&self,worker:usize){
        let _=self.tx.send(Event::LogicalIdle(worker,thread::current().id(),bytes()));
    }
    fn worker_idle_current_thread(&self){
        let old=bytes();
        actual_streaming_override();
        let new=bytes();
        let _=self.tx.send(Event::PhysicalIdle(thread::current().id(),old,new));
    }
}
fn receive(rx:&mpsc::Receiver<Event>)->Event {rx.recv_timeout(Duration::from_secs(5)).expect("pool event timeout")}
fn pool_idle(expected:Arc<Output>){
    let pool=jobs::Pool::with_idle_release(2,"scratch-host-test",Duration::from_millis(80));
    let (tx,rx)=mpsc::channel();
    let source=Arc::new(Source{left:AtomicUsize::new(2),entered:Some(Barrier::new(2)),expected:expected.clone(),tx:tx.clone()});
    let reg=pool.register(source.clone());
    // Second registered streamer-like source has no jobs. Its repeated
    // physical-hook call must be benign, whichever source ran the last mesh.
    let empty=Arc::new(Source{left:AtomicUsize::new(0),entered:None,expected,tx});
    let _empty_reg=pool.register(empty);
    for cycle in 0..2{
        let mut runs=std::collections::HashMap::new();
        let mut drops=std::collections::HashMap::new();
        while drops.len()<2{
            match receive(&rx){
                Event::Run(worker,id,n)=> {assert!(n>0); assert!(runs.insert(id,(worker,n)).is_none());}
                Event::PhysicalIdle(id,old,0) if old>0=> {
                    assert_eq!(runs.get(&id).map(|r|r.1),Some(old));assert!(drops.insert(id,old).is_none());
                }
                Event::PhysicalIdle(_,0,0)|Event::LogicalIdle(_,_,_)=>{}
                unexpected=>panic!("unexpected {unexpected:?}"),
            }
        }
        assert_ne!(runs.values().next().unwrap().0,runs.values().nth(1).unwrap().0);
        println!("physical 2-worker cycle {cycle} dropped {:?}",drops.values().collect::<Vec<_>>());
        if cycle==0{source.left.store(2,SeqCst);reg.notify_all();}
    }
}
struct Busy { active:AtomicBool }
impl jobs::Source for Busy{
    fn next(&self)->Option<jobs::Rank>{self.active.load(SeqCst).then_some(jobs::Rank::new(jobs::Class::Near,0))}
    fn run(&self,_:usize)->bool{thread::sleep(Duration::from_millis(2));true}
}
fn quiet_not_physical(expected:Arc<Output>){
    let pool=jobs::Pool::with_idle_release(1,"quiet-source-test",Duration::from_millis(80));
    let (tx,rx)=mpsc::channel();
    let busy=Arc::new(Busy{active:AtomicBool::new(true)});
    let busy_reg=pool.register(busy.clone());
    let source=Arc::new(Source{left:AtomicUsize::new(1),entered:None,expected,tx});
    let _reg=pool.register(source);
    let (id,retained)=loop {
        if let Event::Run(_,id,bytes)=receive(&rx){break (id,bytes)}
    };
    loop {
        match receive(&rx){
            Event::LogicalIdle(index,tid,bytes) if bytes>0=>{
                assert_eq!((index,tid,bytes),(0,id,retained));
                break;
            }
            Event::PhysicalIdle(_,n,_) if n>0=>panic!("active physical worker released TLS"),
            _=>{}
        }
    }
    busy.active.store(false,SeqCst);busy_reg.notify_all();
    loop {
        if let Event::PhysicalIdle(tid,old,0)=receive(&rx){
            if old>0 {assert_eq!((tid,old),(id,retained));break;}
        }
    }
    println!("quiet-source keeps {retained} bytes while other source busy; physical timeout drops it");
}
fn main(){
    assert_eq!(std::mem::size_of::<mesher::TerrainVertex>(),24);
    assert_eq!(std::mem::size_of::<mesher::TerrainSource>(),8);
    let expected=Arc::new(mesh(4096));
    mesher::release_worker_scratch();assert_eq!(caps(),[0;6]);
    direct_isolation();
    pool_idle(expected.clone());
    quiet_not_physical(expected);
    println!("PASS isolated scratch + exact scheduler physical timeout/quiet-source/resume");
}
