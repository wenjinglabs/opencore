#![allow(dead_code)]
include!("modules.rs");
/// Link target contains actual generic 9 table when used by future Rust API.
pub fn finite_mesh(w:&slots::PlayableTypedWorld,out:&mut Vec<world::Vertex>)->Result<bool,slots::Error>{
    let Some(t)=candidate::FaceTable::<9>::new(w)?else{return Ok(false)};t.build(w,out)
}
