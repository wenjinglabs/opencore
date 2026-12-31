#![allow(dead_code)]
use std::collections::{BinaryHeap,HashMap,HashSet};
use std::sync::{Arc, Mutex, Barrier};
type Key=(i32,i32,i32);
#[derive(Debug)] struct Region([u8;16]);
enum Job { Mesh(i32,i32,i32,Arc<Region>,u64,()), Save, Free, Generate }
struct Shared { queue:Mutex<BinaryHeap<Queued>> }
struct Streaming {
    shared:Shared,
    meshing: HashMap<Key,u64>,
    generating: HashSet<(i32,i32)>,
    lighting:HashMap<(i32,i32),u64>,
    light_snapshots:HashMap<(i32,i32),u64>,
    light_log:Vec<(u64,(i32,i32,i32))>,
    light_scratch:Vec<(i64,i32,i32)>,
}
/* QUEUED */
#[path="queue_census.rs"] mod queue_census;
/* EXACT_DIAGNOSTIC */
impl Streaming {
    fn empty()->Self {
        Self{shared:Shared{queue:Mutex::new(BinaryHeap::new())},meshing:HashMap::new(),generating:HashSet::new(),
            lighting:HashMap::new(),light_snapshots:HashMap::new(),light_log:Vec::new(),light_scratch:Vec::new()}
    }
    fn add(&self, i:u64, k:Key, j:Job) {
        self.shared.queue.lock().unwrap().push(Queued{priority:(i%11) as i64,at:Some((k.0,k.2)),bias:0,order:i,job:j})
    }
}
fn rand(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn main(){
    let mut s = Streaming::empty();
    assert_eq!(s.try_mesh_queue_snapshot(),Some(MeshQueueSnapshot::default()));
    let regions:Vec<_>=(0..8).map(|_|Arc::new(Region([7;16]))).collect();
    for i in 1..=128{s.add(i,(2,3,4),Job::Mesh(2,3,4,regions[0].clone(),i,()));}
    s.meshing.insert((2,3,4),128);
    s.add(130,(2,3,4),Job::Save);s.add(131,(2,3,4),Job::Free);
    let c=s.try_mesh_queue_snapshot().unwrap();
    assert_eq!(c,MeshQueueSnapshot{jobs:128,section_keys:1,stale_epochs:127,regions:1});
    assert_eq!(Arc::strong_count(&regions[0]),129);assert_eq!(s.queue_census().generation.0,130);
    println!("hot-section: 130 total entries, 128 queued meshes, 1 key, 127 stale epochs, 1 outer region");
    let before=s.try_mesh_queue_snapshot();
    std::thread::scope(|sc|{
        let b=Barrier::new(2);
        std::thread::scope(|scope|{
            scope.spawn(||{
                let g=s.shared.queue.lock().unwrap();b.wait();b.wait();drop(g);
            });
            b.wait();assert!(s.try_mesh_queue_snapshot().is_none());b.wait();
        });
        let _=sc;
    });
    assert_eq!(s.try_mesh_queue_snapshot(),before);
    println!("contended queue: returned None while held by worker; no extra Arc reference retained");
    let mut state=0x370b7c817u64;let mut jobs_total=0;let mut stale_total=0;
    for run in 0..2048 {
        let mut s=Streaming::empty();let mut rows=Vec::new();
        let n=rand(&mut state)%145;
        for i in 0..n {
            let k=((rand(&mut state)%5)as i32-2,(rand(&mut state)%6)as i32,(rand(&mut state)%5)as i32-2);
            let v=rand(&mut state)%16;let r=(rand(&mut state)%8)as usize;
            if v<13{
                let seq=i+1;
                rows.push((k,seq,r));
                if rand(&mut state)%5!=0 {s.meshing.insert(k,seq);}
                if rand(&mut state)%8==0 {s.meshing.remove(&k);}
                s.add(seq,k,Job::Mesh(k.0,k.1,k.2,regions[r].clone(),seq,()));
            }else{s.add(i+1,k,match v{13=>Job::Generate,14=>Job::Save,_=>Job::Free});}
        }
        if run%7==0{s.meshing.clear();}
        let expect=MeshQueueSnapshot{jobs:rows.len(),section_keys:rows.iter().map(|r|r.0).collect::<HashSet<_>>().len(),
            stale_epochs:rows.iter().filter(|(k,v,_)|s.meshing.get(k)!=Some(v)).count(),regions:rows.iter().map(|r|r.2).collect::<HashSet<_>>().len()};
        let counts=regions.iter().map(Arc::strong_count).collect::<Vec<_>>();
        let order=s.shared.queue.lock().unwrap().iter().map(|q|q.order).collect::<Vec<_>>();
        let legacy=s.queue_census();
        for _ in 0..2{assert_eq!(s.try_mesh_queue_snapshot(),Some(expect));}
        assert_eq!(legacy.generation,s.queue_census().generation);
        assert_eq!(counts,regions.iter().map(Arc::strong_count).collect::<Vec<_>>());
        assert_eq!(order,s.shared.queue.lock().unwrap().iter().map(|q|q.order).collect::<Vec<_>>());
        jobs_total+=expect.jobs;stale_total+=expect.stale_epochs;
    }
    println!("2048 seeded worlds: {jobs_total} queued mesh instances, {stale_total} stale epochs: exact independent identity/key oracle, unchanged heap/Arc owners");
}
