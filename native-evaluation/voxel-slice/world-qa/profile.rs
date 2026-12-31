// Original finite-world diagnostic; host timing only, no Android/gameplay FPS.
#[path="../native/world.rs"] mod world;
use world::*;
use std::{hint::black_box,time::Instant};
fn main(){
    let w=World::new(0x3141_5926);let mut mesh=Vec::<Vertex>::new();w.mesh(&mut mesh);
    let count=mesh.len(); let cap=mesh.capacity();
    let mut t=Vec::new();for _ in 0..100{
        let t0=Instant::now();black_box(&w).mesh(black_box(&mut mesh));
        t.push(t0.elapsed().as_nanos());assert_eq!(mesh.len(),count);
    }
    t.sort_unstable();
    println!("seed=0x31415926 world_cells={} block_bytes={} save_bytes={} vertices={} faces={} vertex_size={} mesh_live_bytes={} mesh_capacity_bytes={} host_median_rebuild_ns={} host_max_rebuild_ns={}",
    WIDTH*HEIGHT*DEPTH,WIDTH*HEIGHT*DEPTH,w.save().len(),count,count/6,size_of::<Vertex>(),count*size_of::<Vertex>(),cap*size_of::<Vertex>(),t[50],t[99]);
    assert_eq!(mesh.capacity(),cap);
}
