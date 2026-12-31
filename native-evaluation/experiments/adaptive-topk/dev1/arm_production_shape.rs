#![crate_type="lib"]
#![allow(dead_code)]
mod selector { include!("adaptive_reentry.rs"); }
#[path="pinned-streaming-src/base/section_mask.rs"] pub mod mask;
#[unsafe(no_mangle)]
pub fn adaptive_light(input: &[(i64,i32,i32)], k:usize)->Vec<(i64,i32,i32)> {
    let mut s=selector::Adaptive::new(k);for &v in input{s.push(v);}s.finish()
}
#[unsafe(no_mangle)]
pub fn adaptive_mesh_full(input:&[(i64,i32,i32,mask::SectionMask)], k:usize)->Vec<(i64,i32,i32,mask::SectionMask)> {
    let mut s=selector::Adaptive::new(k);for &v in input{s.push(v);}s.finish()
}
const _:()=assert!(size_of::<(i64,i32,i32,mask::SectionMask)>()==48);
