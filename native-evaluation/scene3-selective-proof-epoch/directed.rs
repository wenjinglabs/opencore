// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;
mod proof_metrics{
 use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
 static REUSED:AtomicUsize=AtomicUsize::new(0);static BUILT:AtomicUsize=AtomicUsize::new(0);
 pub(crate)fn reset(){REUSED.store(0,Relaxed);BUILT.store(0,Relaxed)}
 pub(crate)fn reuse(){REUSED.fetch_add(1,Relaxed);}
 pub(crate)fn build(){BUILT.fetch_add(1,Relaxed);}
 pub(crate)fn counts()->(usize,usize){(REUSED.load(Relaxed),BUILT.load(Relaxed))}
}
include!("egl_helpers.rs");include!("context.rs");
fn main(){let r=fixtures::registry(false);let ctx=Context::new();presenter::directed_proof_check(&r);ctx.destroy();println!("PASS all actual selective proof row authority gates");}
