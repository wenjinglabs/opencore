// SPDX-License-Identifier: Apache-2.0
//! Actual non-fault service public API link/host smoke; no test hooks.
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
mod original;mod presenter;mod service;
use owner::{BudgetLimits,HOT_BYTES,WIRE_BYTES};
use original::{Center,Shift};
use presenter::{Surface,RenderBudget,RenderMode};
use service::{SceneService,Lifecycle};
include!("egl_helpers.rs");include!("context.rs");
fn main(){
 let r=fixtures::registry(false);let ctx=Context::new();
 let mut s=SceneService::new(&r,41,Center{x:0,layer:0,z:0},[24.5,16.001,28.],
  BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2},
  Surface{width:W,height:H},RenderBudget{vertex_limit:16384,proof_scratch_bytes:393216,
    diagnostic_scratch_bytes:393216,diagnostic_old_new_gpu_bytes:786432,
    cache_cpu_bytes:0,cache_gpu_bytes:0,attachment_bytes:(W*H*16)as usize}).unwrap();
 let frame=s.draw().unwrap();assert_eq!(frame.mode,RenderMode::Diagnostic);assert!(s.front().unwrap().current);
 s.look(0.1,0.).unwrap();assert!(!s.front().unwrap().current);s.draw().unwrap();
 let t=s.begin_shift(Shift{dx:1,dy:0,dz:0}).unwrap();while s.stage_next(t).unwrap(){}
 s.commit(t).unwrap();s.draw().unwrap();assert!(s.front().unwrap().current);
 s.close().unwrap();assert_eq!(s.lifecycle(),Lifecycle::Closed);ctx.destroy();
 println!("synthetic original 3D non-fault service API / bounded diagnostic / complete offscreen receipt ok");
}
