#![allow(dead_code, unused_variables, unused_mut, irrefutable_let_patterns)]
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};
use std::sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
type K = (i32, i32, i32);
type C = (i32, i32);
type FxHashMap<K, V> = HashMap<K, V>;
type FxHashSet<K> = HashSet<K>;
struct Watch {
    shared: Weak<Shared>,
}
impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(s) = self.shared.upgrade() {
            if let Some((tx, gate)) = s.pause.lock().unwrap().take() {
                tx.send(()).unwrap();
                gate.wait();
            }
            if s.mark.load(Ordering::Relaxed) {
                assert!(
                    s.queue.try_lock().is_ok(),
                    "old snapshot dropped under heap lock"
                );
                s.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}
enum Job {
    Generate,
    Decorate,
    Finish,
    Light,
    Mesh(i32, i32, i32, Arc<Watch>, u64, ()),
    Save(u64),
    LightView,
    Free(u64),
}
/*DECL*/
type Stop = (std::sync::mpsc::Sender<()>, Arc<std::sync::Barrier>);
struct Shared {
    pause: Mutex<Option<Stop>>,
    queue: Mutex<BinaryHeap<Queued>>,
    aborted: AtomicBool,
    mark: AtomicBool,
    dropped: AtomicUsize,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct Row {
    ord: u64,
    priority: i64,
    at: Option<C>,
    bias: i64,
    kind: u8,
    key: K,
    seq: u64,
}
fn row(q: &Queued) -> Row {
    let (mut key, mut seq) = ((0, 0, 0), 0);
    let kind = match &q.job {
        Job::Generate => 0,
        Job::Decorate => 1,
        Job::Finish => 2,
        Job::Light => 3,
        Job::Mesh(x, y, z, _, v, _) => {
            key = (*x, *y, *z);
            seq = *v;
            4
        }
        Job::Save(_) => 5,
        Job::LightView => 6,
        Job::Free(_) => 7,
    };
    Row {
        ord: q.order,
        priority: q.priority,
        at: q.at,
        bias: q.bias,
        kind,
        key,
        seq,
    }
}
#[derive(Debug, Eq, PartialEq)]
enum Class {
    Urgent,
    Near,
}
#[derive(Debug, Eq, PartialEq)]
struct Rank(Class, i64);
impl Rank {
    fn new(c: Class, n: i64) -> Self {
        Rank(c, n)
    }
}
struct Jobs {
    n: AtomicUsize,
}
impl Jobs {
    fn notify(&self) {
        self.n.fetch_add(1, Ordering::Relaxed);
    }
}
struct World {
    chunks: HashMap<C, ()>,
    dirty_sections: Dirty,
    entities_pending: HashSet<C>,
}
struct Dirty;
impl Dirty {
    fn take_column(&mut self, _: i32, _: i32) {}
}
impl World {
    fn layout(&self) -> &Self {
        self
    }
    fn sections(&self) -> usize {
        256
    }
}
enum Done {
    Meshed(i32, i32, i32, u64, u64),
}
#[derive(Default)]
struct Resume {
    stale: Vec<(K, u64)>,
    uploads: Vec<(K, u64)>,
}
struct Engine {
    shared: Arc<Shared>,
    order: u64,
    sequence: u64,
    jobs: Jobs,
    center: C,
    meshing: HashMap<K, u64>,
    compile_started: HashMap<K, u64>,
    lit: HashSet<C>,
    meshed: HashSet<C>,
    lighting: HashMap<C, u64>,
    waiting: HashSet<K>,
    meshed_total: u32,
}
impl Engine {
    /*METHODS*/
    fn far_slice(&mut self, far: &[C]) { /*FAR*/
    }
    fn mark_loaded_sections_dirty(_: &mut World, _: &HashSet<C>) {}
    fn distance(&self, x: i32, z: i32) -> i64 {
        i64::from((x - self.center.0).abs() + (z - self.center.1).abs())
    }
    fn emit(&mut self, (x, sy, z): K, bias: i64, mut replaced_mesh: bool) -> bool {
        /*GATE*/
        self.submit(
            Some((x, z)),
            bias,
            Job::Mesh(
                x,
                sy,
                z,
                Arc::new(Watch {
                    shared: Arc::downgrade(&self.shared),
                }),
                self.sequence,
                (),
            ),
        );
        replaced_mesh
    }
    fn pop(&self, taken: &mut Option<Row>) -> bool {
        /*POP*/
        *taken = Some(row(&job));
        true
    }
    fn receive(&mut self, done: Done, world: &World, resume: &mut Resume) {
        for done in [done] {
            match done{
/*RESULT_ARM*/
}
        }
    }
}
struct Rig {
    e: Engine,
    w: World,
    rows: Vec<Row>,
    latest: BTreeMap<K, u64>,
    valid: BTreeMap<K, u64>,
    running: Vec<Row>,
    loaded: BTreeSet<C>,
    retired: usize,
}
impl Rig {
    fn new() -> Self {
        Self {
            e: Engine {
                shared: Arc::new(Shared {
                    pause: Mutex::new(None),
                    queue: Mutex::default(),
                    aborted: false.into(),
                    mark: false.into(),
                    dropped: 0.into(),
                }),
                order: 0,
                sequence: 0,
                jobs: Jobs { n: 0.into() },
                center: (0, 0),
                meshing: HashMap::new(),
                compile_started: HashMap::new(),
                lit: HashSet::new(),
                meshed: HashSet::new(),
                lighting: HashMap::new(),
                waiting: HashSet::new(),
                meshed_total: 0,
            },
            w: World {
                chunks: HashMap::new(),
                dirty_sections: Dirty,
                entities_pending: HashSet::new(),
            },
            rows: vec![],
            latest: BTreeMap::new(),
            valid: BTreeMap::new(),
            running: vec![],
            loaded: BTreeSet::new(),
            retired: 0,
        }
    }
    fn load(&mut self, c: C) {
        self.loaded.insert(c);
        self.w.chunks.insert(c, ());
    }
    fn push(&mut self, key: K, kind: u8, bias: i64) -> bool {
        let at = if kind == 5 || kind == 7 {
            None
        } else {
            Some((key.0, key.2))
        };
        let (mut k, mut seq) = ((0, 0, 0), 0u64);
        let mut repl = false;
        if kind == 4 {
            repl = self.e.emit(key, bias, false);
            k = key;
            seq = self.e.sequence;
            let old = self.latest.insert(k, seq);
            assert_eq!(repl, cfg!(candidate) && old.is_some());
        } else {
            self.e.submit(
                at,
                bias,
                match kind {
                    0 => Job::Generate,
                    1 => Job::Decorate,
                    2 => Job::Finish,
                    3 => Job::Light,
                    5 => Job::Save(self.e.order + 1),
                    6 => Job::LightView,
                    7 => Job::Free(self.e.order + 1),
                    _ => unreachable!(),
                },
            )
        }
        self.rows.push(Row {
            ord: self.e.order,
            priority: at.map_or(i64::MIN, |(x, z)| {
                i64::from((x - self.e.center.0).abs() + (z - self.e.center.1).abs()) * 4 + bias
            }),
            at,
            bias,
            kind,
            key: k,
            seq,
        });
        repl
    }
    fn expected_prune(&mut self) {
        if cfg!(candidate) {
            let n = self.rows.len();
            self.rows
                .retain(|r| r.kind != 4 || self.latest.get(&r.key) == Some(&r.seq));
            self.retired += n - self.rows.len()
        }
    }
    fn prune(&mut self) {
        self.e.shared.mark.store(true, Ordering::Relaxed);
        self.e.prune_superseded_meshes();
        self.e.shared.mark.store(false, Ordering::Relaxed);
        self.expected_prune()
    }
    fn reload(&mut self) {
        self.e.shared.mark.store(true, Ordering::Relaxed);
        self.e.reload_sections(&mut self.w);
        self.e.shared.mark.store(false, Ordering::Relaxed);
        self.latest.clear();
        self.valid.clear();
        self.expected_prune()
    }
    fn forget(&mut self, col: C) {
        self.w.chunks.remove(&col);
        self.loaded.remove(&col);
        self.e.forget_columns(&mut self.w, &HashSet::from([col]));
        self.rows.retain(|r| r.at != Some(col));
        self.latest.retain(|&(x, _, z), _| (x, z) != col);
        self.valid.retain(|&(x, _, z), _| (x, z) != col);
    }
    fn far(&mut self, col: C) {
        self.w.chunks.remove(&col);
        self.loaded.remove(&col);
        let before = self.latest.len();
        self.latest.retain(|&(x, _, z), _| (x, z) != col);
        self.valid.retain(|&(x, _, z), _| (x, z) != col);
        self.e.shared.mark.store(true, Ordering::Relaxed);
        self.e.far_slice(&[col]);
        self.e.shared.mark.store(false, Ordering::Relaxed);
        if cfg!(preflight) && before != self.latest.len() {
            self.expected_prune()
        }
    }
    fn rerank(&mut self, c: C) {
        self.e.center = c;
        let e = &self.e;
        rank_again(&mut e.shared.queue.lock().unwrap(), |x, z| e.distance(x, z));
        for r in &mut self.rows {
            if let Some((x, z)) = r.at {
                r.priority = i64::from((x - c.0).abs() + (z - c.1).abs()) * 4 + r.bias
            }
        }
    }
    fn pop(&mut self) {
        let old = self
            .rows
            .iter()
            .enumerate()
            .min_by_key(|(_, q)| (q.priority, q.ord))
            .map(|(i, _)| i);
        let mut got = None;
        let ok = self.e.pop(&mut got);
        assert_eq!(ok, old.is_some());
        if let Some(i) = old {
            let r = self.rows.remove(i);
            if self.e.shared.aborted.load(Ordering::Relaxed) && r.kind != 5 {
                assert!(got.is_none())
            } else {
                assert_eq!(got, Some(r.clone()));
                if r.kind == 4 {
                    self.running.push(r)
                }
            }
        }
    }
    fn complete(&mut self, i: usize) {
        if self.running.is_empty() {
            return;
        }
        let i = i % self.running.len();
        let r = self.running.remove(i);
        let (k, seq) = (r.key, r.seq);
        let (x, sy, z) = k;
        let mut res = Resume::default();
        self.e
            .receive(Done::Meshed(x, sy, z, r.ord, seq), &self.w, &mut res);
        let accept = if self.latest.get(&k) != Some(&seq) {
            false
        } else {
            self.latest.remove(&k);
            self.loaded.contains(&(x, z))
        };
        if accept {
            self.valid.insert(k, seq);
            assert_eq!(res.uploads, vec![(k, r.ord)]);
            assert!(res.stale.is_empty())
        } else {
            assert_eq!(res.stale, vec![(k, r.ord)]);
            assert!(res.uploads.is_empty())
        }
    }
    fn check(&self) {
        let q = self.e.shared.queue.lock().unwrap();
        let mut got = q.iter().map(row).collect::<Vec<_>>();
        got.sort_by_key(|r| r.ord);
        let mut want = self.rows.clone();
        want.sort_by_key(|r| r.ord);
        assert_eq!(want, got);
        drop(q);
        assert_eq!(self.e.jobs.n.load(Ordering::Relaxed), self.e.order as usize);
        assert_eq!(self.e.shared.dropped.load(Ordering::Relaxed), self.retired);
        assert_eq!(
            self.e
                .meshing
                .iter()
                .map(|(k, v)| (*k, *v))
                .collect::<BTreeMap<_, _>>(),
            self.latest
        );
        assert_eq!(
            self.e
                .compile_started
                .iter()
                .map(|(k, v)| (*k, *v))
                .collect::<BTreeMap<_, _>>(),
            self.valid
        );
        let aborted = self.e.shared.aborted.load(Ordering::Relaxed);
        let best = self
            .rows
            .iter()
            .filter(|r| !aborted || r.kind == 5)
            .min_by_key(|r| (r.priority, r.ord));
        let rank = best.map(|r| {
            Rank(
                if r.at.is_none() {
                    Class::Urgent
                } else {
                    Class::Near
                },
                r.priority,
            )
        });
        assert_eq!(self.e.next(), rank);
    }
}
fn rng(n: &mut u64) -> u64 {
    *n ^= *n << 13;
    *n ^= *n >> 7;
    *n ^= *n << 17;
    *n
}
fn partitions() {
    for lost in 0..=128usize {
        let mut r = Rig::new();
        for i in 0..128usize {
            let k = if i < lost {
                (1, (i % 64) as i32, 0)
            } else {
                (2, (i % 64) as i32, 0)
            };
            r.load((k.0, k.2));
            r.push(k, [0, 1, 2, 3, 4, 6][i % 6], (i % 3) as i64);
        }
        let state = || {
            let q = r.e.shared.queue.lock().unwrap();
            (
                q.capacity(),
                q.as_slice().as_ptr() as usize,
                q.iter().map(|j| j.order).collect::<Vec<_>>(),
            )
        };
        let before = state();
        r.forget((1, 0));
        r.check();
        assert_eq!(r.rows.len(), 128 - lost);
        if cfg!(unload) && lost == 0 {
            let q = r.e.shared.queue.lock().unwrap();
            assert_eq!(
                before,
                (
                    q.capacity(),
                    q.as_slice().as_ptr() as usize,
                    q.iter().map(|j| j.order).collect()
                )
            );
        }
        while !r.rows.is_empty() {
            r.pop();
        }
    }
}
fn stalled_unload() {
    let mut r = Rig::new();
    let k = (1, 0, 0);
    r.load((1, 0));
    r.push(k, 4, 0);
    r.push(k, 5, 0);
    r.push(k, 7, 0);
    let sh = r.e.shared.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let gate = Arc::new(std::sync::Barrier::new(2));
    *sh.pause.lock().unwrap() = Some((tx, gate.clone()));
    let got = std::thread::scope(|scope| {
        let t = scope.spawn(move || r.forget((1, 0)));
        rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        let got = sh
            .queue
            .try_lock()
            .ok()
            .map(|mut q| q.pop().map(|v| row(&v)));
        gate.wait();
        t.join().unwrap();
        got
    });
    if cfg!(unload) {
        assert_eq!(got.unwrap().unwrap().kind, 5)
    } else {
        assert!(got.is_none());
    }
}
fn heap_layout(r: &Rig) -> (usize, usize, Vec<u64>) {
    let q = r.e.shared.queue.lock().unwrap();
    (
        q.capacity(),
        q.as_slice().as_ptr() as usize,
        q.iter().map(|j| j.order).collect(),
    )
}
fn no_stale() {
    let mut r = Rig::new();
    for i in 0..96i32 {
        let k = (i % 3, i, 1);
        r.load((k.0, k.2));
        r.push(k, 4, (i % 7) as i64);
    }
    let before = heap_layout(&r);
    r.prune();
    r.check();
    if cfg!(preflight) {
        assert_eq!(before, heap_layout(&r));
    }
    let before = heap_layout(&r);
    r.far((100, 100));
    assert_eq!(before, heap_layout(&r));
    r.check();
}
fn main() {
    no_stale();
    partitions();
    stalled_unload();
    let mut f = Rig::new();
    let k = (9, 31, 3);
    f.load((9, 3));
    f.push(k, 4, 2);
    f.push(k, 3, 0);
    f.push(k, 5, 0);
    f.far((9, 3));
    f.check();
    assert_eq!(
        f.rows.iter().filter(|x| x.kind == 4).count(),
        if cfg!(preflight) { 0 } else { 1 }
    );
    assert_eq!(f.rows.iter().filter(|x| x.kind != 4).count(), 2);

    let mut r = Rig::new();
    let k = (2, 6, 3);
    r.load((2, 3));
    r.push(k, 4, 2);
    r.pop();
    r.push(k, 4, 0);
    r.prune();
    r.complete(0);
    assert!(r.valid.is_empty() && r.latest.contains_key(&k));
    r.pop();
    r.complete(0);
    assert_eq!(r.valid.get(&k), Some(&2));
    r.push(k, 4, 2);
    r.pop();
    r.forget((2, 3));
    r.load((2, 3));
    r.push(k, 4, 0);
    r.pop();
    r.complete(1);
    r.complete(0);
    assert_eq!(r.valid.get(&k), Some(&4));
    r.check();
    let mut r = Rig::new();
    r.load((2, 3));
    for knd in 0..8 {
        r.push(k, knd, 0);
    }
    for _ in 0..127 {
        r.push(k, 4, 0);
    }
    r.prune();
    assert_eq!(
        r.rows.iter().filter(|r| r.kind == 4).count(),
        if cfg!(candidate) { 1 } else { 128 }
    );
    assert_eq!(r.rows.iter().filter(|r| r.kind != 4).count(), 7);
    r.reload();
    assert_eq!(
        r.rows.iter().filter(|r| r.kind == 4).count(),
        if cfg!(candidate) { 0 } else { 128 }
    );
    r.forget((2, 3));
    assert_eq!(r.rows.len(), 2);
    r.check();
    r.e.shared.aborted.store(true, Ordering::Relaxed);
    r.check();
    r.pop();
    r.check();
    r.pop();
    r.check();
    let mut checks = 0;
    for seed in 1..=32u64 {
        let mut s = seed;
        let mut r = Rig::new();
        for tick in 0..1536 {
            let z = rng(&mut s);
            let k = (
                ((z >> 8) % 6) as i32,
                ((z >> 13) % 4) as i32,
                ((z >> 20) % 3) as i32,
            );
            let c = (k.0, k.2);
            match z % 23 {
                0..=7 => {
                    r.load(c);
                    let reps = ((z >> 32) % 4) + 1;
                    let mut replaced = false;
                    for j in 0..reps {
                        replaced |= r.push(k, 4, (z % 4) as i64);
                        if j == 1 && z & 2048 == 0 {
                            r.pop();
                        }
                    }
                    if replaced {
                        r.prune()
                    }
                }
                8..=9 => {
                    let kind = [0, 1, 2, 3, 5, 6, 7][(z as usize / 23) % 7];
                    r.push(k, kind, (z % 6) as i64);
                }
                10..=13 => r.pop(),
                14..=16 => r.complete((z >> 16) as usize),
                17 => r.forget(c),
                18 => r.reload(),
                21 => r.far(c),
                19 => r.rerank(c),
                20 => r.prune(),
                _ => {
                    r.load(c);
                }
            }
            r.check();
            checks += 1;
        }
        while !r.rows.is_empty() {
            r.pop()
        }
        while !r.running.is_empty() {
            r.complete(0)
        }
        r.check();
    }
    println!(
        "{} state transitions; latest epoch, survivor priority/FIFO and non-mesh jobs matched; pop-before-prune, unload/reload, abort/save & post-unlock prune-drop checks passed; 129 unload partitions; worker may pop save during stalled unload drop={}",
        checks,
        cfg!(unload)
    );
}
