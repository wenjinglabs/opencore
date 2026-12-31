use std::collections::{BinaryHeap, HashSet};
use std::sync::{Arc, Mutex, Weak, Barrier, atomic::{AtomicUsize, Ordering}};
type FxHashSet<K> = HashSet<K>;

#[derive(Default)]
struct Trace {
    held: AtomicUsize,
    outside: AtomicUsize,
    payloads: AtomicUsize,
}
struct Shared { queue: Mutex<BinaryHeap<Queued>> }
struct Engine { shared: Arc<Shared> }
struct Payload {
    watcher: Option<(Weak<Shared>, Arc<Trace>)>,
    barrier: Option<Arc<Barrier>>,
    bytes: Vec<u8>,
}
impl Drop for Payload {
    fn drop(&mut self) {
        // Actually test possession of the real mock queue mutex in the calling thread.
        if let Some((weak, report)) = &self.watcher {
            if let Some(shared) = weak.upgrade() {
                if shared.queue.try_lock().is_ok() {
                    report.outside.fetch_add(1, Ordering::Relaxed);
                } else {
                    report.held.fetch_add(1, Ordering::Relaxed);
                }
                report.payloads.fetch_add(self.bytes.len(), Ordering::Relaxed);
            }
        }
        if let Some(b) = &self.barrier {
            b.wait();
            b.wait();
        }
    }
}
enum Job { Generate(i32,i32), Save(Vec<usize>), Free, Tracked(Payload) }

/* QUEUED */
impl Engine {
    fn new() -> Self { Self {shared:Arc::new(Shared {queue:Mutex::new(BinaryHeap::new())})} }
    fn apply(&self, gone: &FxHashSet<(i32,i32)>) {
        /* QUEUE_BLOCK */
    }
}
/* RELEASE */
/* UPSTREAM_TEST */

fn make(at:Option<(i32,i32)>, i:usize, job:Job) -> Queued {
    Queued { at,priority:if at.is_none(){i64::MIN}else{(i%17) as i64 - 8},
             bias:0,order:i as u64+1,job }
}
fn rng(s:&mut u64)->u64 { *s^=*s<<13; *s^=*s>>7; *s^=*s<<17; *s }
fn functional() {
    let mut seed=0xdec31a7u64;
    let mut removed=0;let mut kept_n=0;let mut digest=0u64;
    for case in 0..2048 {
        let e=Engine::new(); let tr=Arc::new(Trace::default());
        let mut gone:HashSet<(i32,i32)>=HashSet::new();
        for k in 0..37 { if (case%7)==1 || (case%7>1 && rng(&mut seed)%5<2) {gone.insert((k,0));} }
        let mut expected=vec![];let mut killed=0;
        let n=(rng(&mut seed)%145)as usize;
        {let mut q=e.shared.queue.lock().unwrap();
        for i in 0..n {
            let k=(rng(&mut seed)%37)as i32;
            let at=if i%11==0 {None}else{Some((k,0))};
            let job=match at {
              Some(_) => Job::Tracked(Payload {watcher:Some((Arc::downgrade(&e.shared),tr.clone())),barrier:None,bytes:vec![i as u8;10]}),
              None if i%2==0 => Job::Save(vec![i]),None=>Job::Free
            };
            let row=make(at,i,job);
            if at.is_some_and(|v|gone.contains(&v)) {killed+=1}
            else {expected.push((row.priority,row.order,row.at));}
            q.push(row);
        }}
        e.apply(&gone);
        let (held,out)=(tr.held.load(Ordering::Relaxed),tr.outside.load(Ordering::Relaxed));
        assert_eq!((held,out),if cfg!(candidate){(0,killed)}else{(killed,0)});
        assert_eq!(tr.payloads.load(Ordering::Relaxed),killed*10);
        expected.sort_unstable();
        let mut actual=vec![];
        let mut remains=std::mem::take(&mut *e.shared.queue.lock().unwrap());
        while let Some(row)=remains.pop() {actual.push((row.priority,row.order,row.at));}
        assert_eq!(actual,expected);
        for &(_,order,_) in &expected {digest=digest.rotate_left(1)^order;}
        removed+=killed;kept_n+=expected.len();
    }
    println!("oracle: 2048 cases, removed={removed}, retained={kept_n}, ordered_digest={digest:016x}");
}
fn coordinated() {
    let e=Engine::new();let b=Arc::new(Barrier::new(2));
    {
       let mut q=e.shared.queue.lock().unwrap();
       q.push(make(Some((1,0)),0,Job::Tracked(Payload{watcher:None,barrier:Some(b.clone()),bytes:vec![0;512]})));
       q.push(make(None,1,Job::Save(vec![3])));
    }
    let shared=e.shared.clone();
    let h=std::thread::spawn(move || {
        b.wait();
        let taken=shared.queue.try_lock().ok().and_then(|mut q|q.pop()).is_some_and(|v|matches!(v.job,Job::Save(_)));
        b.wait();taken
    });
    e.apply(&HashSet::from([(1,0)]));let popped=h.join().unwrap();
    assert_eq!(popped,cfg!(candidate));
    println!("save available during paused removed payload destructor: {popped}");
}
#[cfg(target_os="linux")]
fn cpu()->u64 {
    #[repr(C)] struct Time{i:i64,n:i64} unsafe extern "C"{fn clock_gettime(c:i32,t:*mut Time)->i32;}
    let mut t=Time{i:0,n:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.i as u64*1_000_000_000+t.n as u64
}
#[cfg(not(target_os="linux"))] fn cpu()->u64 {0}
fn bench(name:&str,n:usize,columns:usize,k:usize,nbytes:usize,reps:usize) {
    let mut gone:HashSet<_>=(0..k).map(|x|(x as i32,0)).collect();
    if name=="no_match" {gone.insert((-1,0));}
    let (mut inner,mut total,mut removed,mut peak_aux,mut cap_end)=(0u64,0u64,0usize,0usize,0usize);
    for _ in 0..reps {
        let e=Engine::new();
        let expected=(0..n).filter(|i|i%columns<k && i%67!=0).count();
        let rows=(0..n).map(|i|{
            let at=if i%67==0 {None} else {Some(((i%columns)as i32,0))};
            let p=Payload{watcher:None,barrier:None,bytes:vec![(i%251)as u8;nbytes]};
            make(at,i,Job::Tracked(p))}).collect::<Vec<_>>();
        *e.shared.queue.lock().unwrap()=BinaryHeap::from(rows);
        let start=cpu();
        let mut q=e.shared.queue.lock().unwrap();
        let retired=release_columns(&mut q,&gone);
        drop(q);let mid=cpu();
        #[cfg(candidate)] let lost=retired.len();
        #[cfg(not(candidate))] let lost=retired;
        drop(retired);let end=cpu();
        total+=end-start;inner+=mid-start;assert_eq!(lost,expected);removed+=lost;
        let q=e.shared.queue.lock().unwrap();assert_eq!(q.len(),n-lost);cap_end=q.capacity();
        if cfg!(candidate) {peak_aux=peak_aux.max(lost.min(n-lost)*std::mem::size_of::<Queued>());}
    }
    println!("{name},{inner},{total},{removed},{cap_end},{peak_aux},{}",std::mem::size_of::<Queued>());
}
fn main() {
    if std::env::args().nth(1).as_deref()==Some("qa") {functional();coordinated();return}
    bench("none",4096,128,0,0,60);
    bench("no_match",4096,128,0,0,60);
    bench("short",8,5,2,32,1500);
    bench("sparse",4096,128,2,0,60);
    bench("half",4096,128,64,0,60);
    bench("mass",4096,128,124,0,60);
    bench("payload",512,16,15,32768,12);
}
