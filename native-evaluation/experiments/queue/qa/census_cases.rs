#![allow(dead_code)]
use std::collections::{BTreeSet, BinaryHeap, HashMap};
use std::sync::{Arc, Mutex};
type K = (i32, i32, i32);
enum Job {
    Mesh(i32, i32, i32, Arc<u32>, u64, ()),
    Save,
    Free,
    Light,
}
struct Shared {
    queue: Mutex<BinaryHeap<Queued>>,
}
struct Streaming {
    shared: Shared,
    meshing: HashMap<K, u64>,
}
/*DECL*/
fn rng(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}
fn main() {
    for seed in 1..=512u64 {
        let mut r = seed;
        let mut h = Streaming {
            shared: Shared {
                queue: Mutex::default(),
            },
            meshing: HashMap::new(),
        };
        let regions: Vec<_> = (0..1 + seed % 23).map(|i| Arc::new(i as u32)).collect();
        let mut oracle = vec![];
        for id in 0..seed % 101 {
            let n = rng(&mut r);
            let k = (
                ((n >> 8) % 3) as i32,
                ((n >> 13) % 4) as i32,
                ((n >> 17) % 2) as i32,
            );
            let seq = n % 8;
            let job = match n % 7 {
                0 => Job::Save,
                1 => Job::Light,
                2 => Job::Free,
                _ => {
                    let reg = n as usize % regions.len();
                    oracle.push((k, seq, reg));
                    Job::Mesh(k.0, k.1, k.2, regions[reg].clone(), seq, ())
                }
            };
            if n % 11 == 0 {
                h.meshing.remove(&k);
            } else if n % 3 == 0 {
                h.meshing.insert(k, seq);
            }
            h.shared.queue.get_mut().unwrap().push(Queued {
                priority: (n % 5) as i64,
                at: Some((k.0, k.2)),
                order: id,
                bias: 0,
                job,
            });
        }
        let n = oracle.len();
        let keys: BTreeSet<_> = oracle.iter().map(|x| x.0).collect();
        let shared: BTreeSet<_> = oracle.iter().map(|x| x.2).collect();
        let stale = oracle
            .iter()
            .filter(|(k, s, _)| h.meshing.get(k) != Some(s))
            .count();
        let counts = || regions.iter().map(Arc::strong_count).collect::<Vec<_>>();
        let before = counts();
        let q = h.shared.queue.lock().unwrap();
        let order = q.iter().map(|e| e.order).collect::<Vec<_>>();
        assert!(h.try_mesh_queue_snapshot().is_none());
        drop(q);
        let got = h.try_mesh_queue_snapshot().unwrap();
        assert_eq!(
            (got.jobs, got.section_keys, got.stale_epochs, got.regions),
            (n, keys.len(), stale, shared.len())
        );
        assert_eq!(Some(got), h.try_mesh_queue_snapshot());
        assert_eq!(
            order,
            h.shared
                .queue
                .lock()
                .unwrap()
                .iter()
                .map(|e| e.order)
                .collect::<Vec<_>>()
        );
        assert_eq!(before, counts());
    }
    println!(
        "512 diagnostic snapshots: mesh count, distinct section keys, stale epochs & unique outer-region identities matched independent tagged inputs; busy=None, heap order and Arc strong counts unchanged"
    );
}
