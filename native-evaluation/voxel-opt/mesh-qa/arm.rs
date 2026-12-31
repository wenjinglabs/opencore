#![allow(dead_code)]
#[path="../native/world.rs"] mod world;
#[path="../native/mesh.rs"] mod mesh;
#[unsafe(no_mangle)] pub fn build(w:&world::World,c:usize,o:&mut Vec<mesh::PackedVertex>){mesh::build_chunk(w,c,o)}
