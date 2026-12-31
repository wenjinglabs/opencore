#![allow(dead_code)]
include!("modules.rs");
// Rust ABI-only diagnostics; no production/JNI export contract.
#[unsafe(no_mangle)]#[inline(never)]pub fn f256_motion_probe(seed:u32)->u64{
 let r=registry();let p=pack();let mut s=new(&p,&r);for i in 0..(1000+seed as usize%500){control(&mut s,"mixed",i)}state_digest(&s)
}
#[unsafe(no_mangle)]#[inline(never)]pub fn f256_body_probe(s:&Session,min:[i32;3],max:[i32;3])->bool{s.game().window().study_collision_box(min,max)}
