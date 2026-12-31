// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
include!("terrain_modules.rs");
// Rust ABI, test-only objects, not a C/JNI library or physical benchmark.
#[unsafe(no_mangle)]#[inline(never)]pub fn terrain_fill_a(t:original_a::Terrain,k:Key,out:&mut [u16;HOT_CELLS]){t.cells(k,out)}
#[unsafe(no_mangle)]#[inline(never)]pub fn terrain_fill_b(t:original_b::Terrain,k:Key,out:&mut [u16;HOT_CELLS]){t.cells(k,out)}
#[unsafe(no_mangle)]#[inline(never)]pub fn terrain_fill_c(t:original_c::Terrain,k:Key,out:&mut [u16;HOT_CELLS]){t.cells(k,out)}
macro_rules! session_probe{($name:ident,$m:ident)=>{
#[unsafe(no_mangle)]#[inline(never)]pub fn $name(seed:u32)->u64{
 let r=registry(true);let c=CASES[0];
 let mut s=$m::OriginalSession::new(&r,seed,center!($m,c.center),spawn(c.center),PAYLOAD).unwrap();
 let token=s.begin_shift(shift!($m,c.shift)).unwrap();while s.stage_next(token).unwrap(){}s.commit(token).unwrap();
 std::hint::black_box(s.revision()^s.budget().peak_bytes as u64^s.counters().staged)
}
}}
session_probe!(terrain_session_a,original_a);
session_probe!(terrain_session_b,original_b);
session_probe!(terrain_session_c,original_c);
