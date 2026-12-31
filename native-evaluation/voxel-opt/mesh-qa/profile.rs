#![allow(dead_code)]
#[path="../native/world.rs"] mod world;
#[path="../native/mesh.rs"] mod mesh;
use world::{World,Vertex,WIDTH,HEIGHT,DEPTH};
use mesh::*;
use std::{time::Instant,hint::black_box};
// Host wall-clock only. Compare complete world geometry rebuild, then one chunk
// (the unit of a cached local edit). Include capacities, not allocator RSS.
fn measure(w:&World,label:&str) {
    let mut old=Vec::new();let mut packed=Vec::new();
    w.mesh(&mut old);let mut total=0;
    for c in 0..CHUNK_COUNT{build_chunk(w,c,&mut packed);total+=packed.len();}
    let old_bytes=old.len()*size_of::<Vertex>();let old_cap=old.capacity()*size_of::<Vertex>();
    let new_bytes=total*size_of::<PackedVertex>();let new_cap=packed.capacity()*size_of::<PackedVertex>();
    let a=|old:&mut Vec<Vertex>|{let t=Instant::now();black_box(w).mesh(black_box(old));black_box(old.as_slice());t.elapsed().as_nanos()};
    let b=|packed:&mut Vec<PackedVertex>|{let t=Instant::now();for c in 0..CHUNK_COUNT{build_chunk(black_box(w),c,black_box(packed));black_box(packed.as_slice());}t.elapsed().as_nanos()};
    let mut first=Vec::new();let mut second=Vec::new();let mut incr=Vec::new();
    for r in 0..20{
        let (x,y)=if r%2==0{(a(&mut old),b(&mut packed))}else{let y=b(&mut packed);(a(&mut old),y)};
        let t=Instant::now();build_chunk(black_box(w),r%CHUNK_COUNT,black_box(&mut packed));black_box(packed.as_slice());let z=t.elapsed().as_nanos();
        first.push(x);second.push(y);incr.push(z);
        println!("sample,{label},{r},{},{x},{y},{z}",if r%2==0{"AB"}else{"BA"});
    }
    first.sort();second.sort();incr.sort();
    println!("summary,{label},{old_bytes},{new_bytes},{old_cap},{new_cap},{},{},{},{}",first[10],second[10],incr[10],total/6);
}
fn main(){
    println!("sample,name,round,order,old_world_ns,new_world_ns,new_one_chunk_ns");
    println!("summary,name,old_live_bytes,new_uploaded_bytes_all_chunks,old_cpu_scratch_capacity_bytes,new_one_cpu_scratch_capacity_bytes,old_upper_median_ns,new_full_upper_median_ns,new_edit_upper_median_ns,new_quads");
    let mut w=World::new(0x31415926);measure(&w,"terrain_31415926");
    let mut w2=World::new(2);measure(&w2,"terrain_2");
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w.set(x,y,z,if (x+y+z)%2==0{1}else{0});}}}measure(&w,"checkerboard");
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w2.set(x,y,z,2);}}}measure(&w2,"solid");
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w2.set(x,y,z,0);}}}measure(&w2,"empty");
}
