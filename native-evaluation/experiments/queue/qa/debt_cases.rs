#![allow(dead_code)]
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::sync::Mutex;
type K = (i32, i32, i32);
type FxHashMap<K, V> = HashMap<K, V>;
enum Job {
    Mesh(i32, i32, i32, (), u64, ()),
    Save,
}
struct Shared {
    queue: Mutex<BinaryHeap<Queued>>,
}
/*DECL*/
struct Stage {
    sequence: u64,
    mesh_prune_debt: usize,
    meshing: HashMap<K, u64>,
    shared: Shared,
}
impl Stage {
    /*PRUNE*/
    fn issue(&mut self, k: K) -> usize {
        let (x, sy, z) = k;
        let mut replaced_mesh = 0usize;
        /*GATE*/
        let id = self.sequence;
        self.shared.queue.lock().unwrap().push(Queued {
            at: Some((x, z)),
            bias: 0,
            order: id,
            priority: x as i64,
            job: Job::Mesh(x, sy, z, (), id, ()),
        });
        replaced_mesh
    }
    fn end(&mut self, replaced_mesh: usize) { /*TAIL*/
    }
    fn reset(&mut self) { /*RESET*/
    }
    fn gone(&mut self, far: &[(i32, i32)]) { /*FAR*/
    }
    fn new() -> Self {
        Self {
            sequence: 0,
            mesh_prune_debt: 0,
            meshing: HashMap::new(),
            shared: Shared {
                queue: Mutex::default(),
            },
        }
    }
}
#[derive(Default)]
struct Oracle {
    jobs: Vec<(K, u64)>,
    latest: BTreeMap<K, u64>,
    debt: usize,
}
impl Oracle {
    fn issue(&mut self, k: K, id: u64) -> bool {
        self.jobs.push((k, id));
        self.latest.insert(k, id).is_some()
    }
    fn prune(&mut self) {
        self.jobs.retain(|(k, id)| self.latest.get(k) == Some(id));
        self.debt = 0;
    }
    fn finish(&mut self, n: usize) {
        if n > 0 {
            self.debt = self.debt.saturating_add(n);
            let needs = usize::max(
                8,
                self.jobs.len() / 8 + usize::from(self.jobs.len() % 8 != 0),
            );
            if self.debt >= needs {
                self.prune()
            }
        }
    }
    fn check(&self, e: &Stage) {
        assert_eq!(self.debt, e.mesh_prune_debt);
        assert_eq!(
            self.latest,
            e.meshing.iter().map(|(&k, &v)| (k, v)).collect()
        );
        let mut got = e
            .shared
            .queue
            .lock()
            .unwrap()
            .iter()
            .map(|q| match &q.job {
                Job::Mesh(x, y, z, _, s, _) => ((*x, *y, *z), *s),
                _ => unreachable!(),
            })
            .collect::<Vec<_>>();
        got.sort_unstable();
        let mut want = self.jobs.clone();
        want.sort_unstable();
        assert_eq!(want, got)
    }
}
fn main() {
    let mut count = 0;
    for n in [
        0usize, 1, 7, 8, 9, 15, 16, 17, 63, 64, 65, 71, 72, 73, 127, 128, 129, 512, 1024,
    ] {
        for debt in [
            0usize,
            1,
            7,
            8,
            9,
            15,
            16,
            17,
            63,
            64,
            65,
            127,
            128,
            usize::MAX - 1,
            usize::MAX,
        ] {
            let mut e = Stage::new();
            let mut o = Oracle::default();
            for i in 0..n {
                let k = (i as i32, 0, 0);
                e.issue(k);
                o.issue(k, e.sequence);
            }
            if n != 0 {
                let id = e.sequence;
                e.meshing.remove(&(n as i32 - 1, 0, 0));
                o.latest.remove(&(n as i32 - 1, 0, 0));
                assert_eq!(id, n as u64);
            }
            e.mesh_prune_debt = debt;
            o.debt = debt;
            e.end(1);
            o.finish(1);
            o.check(&e);
            e.reset();
            o.latest.clear();
            o.prune();
            o.check(&e);
            count += 1;
        }
    }
    let mut n = 0;
    for seed in 1..=16u64 {
        let mut s = seed;
        let mut e = Stage::new();
        let mut o = Oracle::default();
        let mut running = vec![];
        for _ in 0..1024 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let k = (((s >> 4) % 8) as i32, ((s >> 11) % 3) as i32, 0);
            match s % 12 {
                0..=6 => {
                    let mut nr = 0;
                    let mut want = 0;
                    for _ in 0..1 + s % 5 {
                        nr += e.issue(k);
                        want += usize::from(o.issue(k, e.sequence));
                    }
                    assert_eq!(nr, want);
                    e.end(nr);
                    o.finish(want)
                }
                7 | 8 => {
                    let q = e.shared.queue.lock().unwrap().pop();
                    let i = o
                        .jobs
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, r)| ((r.0).0, r.1))
                        .map(|(i, _)| i);
                    assert_eq!(q.is_some(), i.is_some());
                    if let Some(i) = i {
                        let (k, id) = o.jobs.remove(i);
                        assert_eq!(q.unwrap().order, id);
                        running.push((k, id));
                    }
                }
                9 => {
                    if let Some((k, id)) = running.pop() {
                        if o.latest.get(&k) == Some(&id) {
                            o.latest.remove(&k);
                        }
                        if e.meshing.get(&k) == Some(&id) {
                            e.meshing.remove(&k);
                        }
                    }
                }
                10 => {
                    e.gone(&[(k.0, k.2)]);
                    let old = o.latest.len();
                    o.latest.retain(|(x, _, z), _| (*x, *z) != (k.0, k.2));
                    if old != o.latest.len() {
                        o.prune();
                    }
                }
                _ => {
                    e.reset();
                    o.latest.clear();
                    o.prune();
                }
            };
            o.check(&e);
            n += 1;
        }
    }
    let mut e = Stage::new();
    let k = (0, 0, 0);
    let a = e.issue(k);
    e.end(a);
    let b = e.issue(k);
    e.end(b);
    assert_eq!(e.mesh_prune_debt, 1);
    assert_eq!(e.shared.queue.lock().unwrap().len(), 2);
    e.gone(&[(2, 2)]);
    assert_eq!(e.mesh_prune_debt, 1);
    e.gone(&[(0, 0)]);
    assert_eq!(e.mesh_prune_debt, 0);
    assert!(e.shared.queue.lock().unwrap().is_empty());
    println!(
        "{count} threshold/saturating-add families; {n} admission/pop/complete/forget/reload transitions: independent epoch/debt/heap oracle matched; one replacement alone can leave both instances queued until a future trigger"
    );
}
