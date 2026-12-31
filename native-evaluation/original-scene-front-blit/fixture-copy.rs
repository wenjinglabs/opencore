// SPDX-License-Identifier: Apache-2.0
use owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES};use original::{Center,Shift,MoveToken};use presenter::{Surface,RenderBudget,CopyContext,CopyTarget,CopyTargetToken,CopyError,CopyReceipt};use service::{SceneService,ServiceError};
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};const V:usize=16384;
fn budget(surface:Surface,cache:usize)->RenderBudget{RenderBudget{vertex_limit:V,proof_scratch_bytes:V*24,diagnostic_scratch_bytes:V*24,diagnostic_old_new_gpu_bytes:2*V*24,cache_cpu_bytes:512*1024,cache_gpu_bytes:cache,attachment_bytes:(surface.width*surface.height*16)as usize}}
fn initial()->[f32;3]{[19.2,14.001,28.]}
fn spawn(c:Center)->[f32;3]{let y=(14-(c.layer*16).rem_euclid(32)).rem_euclid(32)as f32+0.001;let z=(12-((c.z-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.2,y,z]}
fn create<'r>(r:&'r Registry,ctx:&CopyContext,surface:Surface,cache:usize)->SceneService<'r>{SceneService::new_presentable(r,41,Center{x:0,layer:0,z:0},initial(),PAYLOAD,surface,budget(surface,cache),ctx).unwrap()}
fn target(s:&mut SceneService<'_>,ctx:&CopyContext,surface:Surface)->CopyTarget{s.new_copy_target(ctx,surface,(surface.width*surface.height*8)as usize).unwrap()}
fn fill(s:&mut SceneService<'_>,t:MoveToken){let mut n=0;while s.stage_next(t).unwrap(){n+=1;assert!(n<=18)}}
