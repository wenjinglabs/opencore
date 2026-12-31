// Monomorphize actual light/mesh key shapes for Android; no JNI or game assets.
#![crate_type="lib"]
#[cfg(not(feature="reentry"))] mod selector { include!("adaptive.rs"); }
#[cfg(feature="reentry")] mod selector { include!("adaptive_reentry.rs"); }
#[unsafe(no_mangle)]
pub fn adaptive_light(input: &[(i64,i32,i32)], k:usize)->Vec<(i64,i32,i32)> {
    let mut s=selector::Adaptive::new(k); for &v in input {s.push(v);} s.finish()
}
#[unsafe(no_mangle)]
pub fn adaptive_mesh(input:&[(i64,i32,i32,u32)], k:usize)->Vec<(i64,i32,i32,u32)> {
    let mut s=selector::Adaptive::new(k); for &v in input {s.push(v);} s.finish()
}
