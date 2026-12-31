#![allow(dead_code)]
use std::collections::BinaryHeap;
use std::sync::{
    Arc, Barrier, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc,
};
use std::thread;
struct Stop {
    started: mpsc::Sender<()>,
    release: Arc<Barrier>,
}
struct Counter {
    n: Arc<AtomicUsize>,
    stop: Option<Stop>,
}
impl Drop for Counter {
    fn drop(&mut self) {
        if let Some(s) = &self.stop {
            s.started.send(()).unwrap();
            s.release.wait();
        }
        self.n.fetch_add(1, Ordering::Relaxed);
    }
}
enum Job {
    Generate(Counter),
    Decorate(Counter),
    Finish(Counter),
    Light(Counter),
    Mesh(Counter),
    Save(u64),
    LightView(Counter),
    Free(Counter),
}
/*DECL*/
struct Jobs(AtomicUsize);
impl Jobs {
    fn notify_all(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}
struct Shared {
    queue: Mutex<BinaryHeap<Queued>>,
    aborted: AtomicBool,
}
struct Engine {
    shared: Arc<Shared>,
    generating: Vec<()>,
    decorating: usize,
    decorating_finals: Vec<()>,
    finishing: Vec<()>,
    viewing: Vec<()>,
    waiting: Vec<()>,
    meshing: Vec<()>,
    lighting: Vec<()>,
    jobs: Arc<Jobs>,
}
impl Engine {
    /*ABORT*/
    fn new() -> Self {
        Self {
            shared: Arc::new(Shared {
                queue: Mutex::default(),
                aborted: false.into(),
            }),
            generating: vec![()],
            decorating: 4,
            decorating_finals: vec![()],
            finishing: vec![()],
            viewing: vec![()],
            waiting: vec![()],
            meshing: vec![()],
            lighting: vec![()],
            jobs: Arc::new(Jobs(0.into())),
        }
    }
    fn check(&self, n: usize) {
        assert!(self.shared.aborted.load(Ordering::Acquire));
        assert_eq!(self.jobs.0.load(Ordering::Acquire), n);
        assert_eq!(
            self.generating.len()
                + self.decorating
                + self.decorating_finals.len()
                + self.finishing.len()
                + self.viewing.len()
                + self.waiting.len()
                + self.meshing.len()
                + self.lighting.len(),
            0
        )
    }
}
fn make(id: u64, kind: u8, count: &Arc<AtomicUsize>, stop: Option<Stop>) -> Queued {
    let job = if kind == 5 {
        Job::Save(id)
    } else {
        let d = Counter {
            n: count.clone(),
            stop,
        };
        match kind {
            0 => Job::Generate(d),
            1 => Job::Decorate(d),
            2 => Job::Finish(d),
            3 => Job::Light(d),
            4 => Job::Mesh(d),
            6 => Job::LightView(d),
            7 => Job::Free(d),
            _ => unreachable!(),
        }
    };
    let at = if kind == 5 || kind == 7 {
        None
    } else {
        Some((id as i32 % 3, 0))
    };
    Queued {
        priority: at.map_or(i64::MIN, |p| i64::from(p.0)),
        bias: 0,
        at,
        order: id,
        job,
    }
}
fn rng(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}
fn groups() {
    for seed in 1..=256u64 {
        let n = Arc::new(AtomicUsize::new(0));
        let mut s = seed;
        let mut e = Engine::new();
        let mut expected = Vec::new();
        let mut lost = 0;
        let mut popped = Vec::new();
        for i in 0..128 {
            let kind = if seed % 17 == 0 {
                5
            } else if seed % 23 == 0 {
                (rng(&mut s) % 5) as u8
            } else {
                (rng(&mut s) % 8) as u8
            };
            let mut q = e.shared.queue.lock().unwrap();
            if kind == 5 {
                expected.push(i)
            } else {
                lost += 1
            }
            q.push(make(i, kind, &n, None));
            if rng(&mut s) % 9 == 0 {
                let q = q.pop().unwrap();
                if let Job::Save(id) = q.job {
                    expected.retain(|v| *v != id)
                } else {
                    lost -= 1
                }
                popped.push(q);
            }
        }
        e.abort_generation();
        e.check(1);
        assert_eq!(n.load(Ordering::Relaxed), lost);
        let mut queue = e.shared.queue.lock().unwrap();
        let actual: Vec<_> = std::iter::from_fn(|| queue.pop())
            .map(|q| match q.job {
                Job::Save(id) => id,
                _ => panic!("non-save survived"),
            })
            .collect();
        drop(queue);
        assert_eq!(actual, expected);
        e.abort_generation();
        e.check(2);
        assert_eq!(n.load(Ordering::Relaxed), lost);
        drop(popped);
    }
}
fn stalled() {
    let mut e = Engine::new();
    let shared = e.shared.clone();
    let jobs = e.jobs.clone();
    let n = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = mpsc::channel();
    let release = Arc::new(Barrier::new(2));
    {
        let mut q = shared.queue.lock().unwrap();
        q.push(make(1, 5, &n, None));
        q.push(make(
            2,
            4,
            &n,
            Some(Stop {
                started: tx,
                release: release.clone(),
            }),
        ));
        q.push(make(3, 5, &n, None));
    }
    let (can, seen) = thread::scope(|scope| {
        let th = scope.spawn(move || {
            e.abort_generation();
            e.check(1);
        });
        rx.recv_timeout(std::time::Duration::from_secs(10))
            .expect("didn't reach drop");
        // Probe once; no sleep or scheduling-dependent time budget. Release barrier before asserts
        // so a failing assertion never leaves the scoped abort thread blocked forever.
        let acquired = shared
            .queue
            .try_lock()
            .ok()
            .map(|mut q| q.pop().map(|r| r.order));
        let notified = jobs.0.load(Ordering::Acquire);
        release.wait();
        th.join().unwrap();
        (acquired, notified)
    });
    assert_eq!(seen, 0, "notify_all follows destructor in both versions");
    if cfg!(candidate) {
        assert_eq!(can, Some(Some(1)));
    } else {
        assert_eq!(can, None);
    }
    let mut q = shared.queue.lock().unwrap();
    let left: Vec<_> = std::iter::from_fn(|| q.pop()).map(|r| r.order).collect();
    assert_eq!(left, if cfg!(candidate) { vec![3] } else { vec![1, 3] });
    assert_eq!(n.load(Ordering::Relaxed), 1);
}
fn poison() {
    let mut e = Engine::new();
    let n = Arc::new(AtomicUsize::new(0));
    e.shared.queue.lock().unwrap().push(make(6, 3, &n, None));
    let shared = e.shared.clone();
    let h = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let result = thread::spawn(move || {
        let _q = shared.queue.lock().unwrap();
        panic!("injected earlier panic")
    })
    .join();
    std::panic::set_hook(h);
    assert!(result.is_err());
    e.abort_generation();
    e.check(1);
    assert_eq!(n.load(Ordering::Relaxed), 0);
    assert_eq!(e.shared.queue.lock().err().unwrap().into_inner().len(), 1);
}
fn main() {
    groups();
    stalled();
    poison();
    println!(
        "256 mixed/empty-save/all-save families with pre-pop and double abort; stalled destructor queue_try_lock={} notification_yet=false; poisoned-queue path preserved",
        cfg!(candidate)
    );
}
