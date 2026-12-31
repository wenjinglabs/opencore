#!/usr/bin/env python3
"""Generate explicit opt-in admission variant over exact service/stress; no base edits."""
import argparse,hashlib,subprocess,sys,shutil
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent
S=D/'original-scene-stress-3d';BASE=D/'original-scene-service-3d'
PINS={
 S/'prepare.py':'02d6c00bd8a78fdbc23c5db29a6115d53717e7d327cf49ceb0d0c7773785d8d8',
 S/'stress.rs':'8f862c64b676b77fe1375403ae6f309cd9f66d03f5cfaff3a8d65884e96b686b',
 BASE/'presenter.rs':'3e11c5758d148a215fcce0592f90758b1da3f0fc7b4ed0ea1bbf2281c5dfee1d',
 BASE/'service.rs':'51a5868aaa6fd2969c00f99c26bd19c19dd5341bec926dba93ba19c8a22e832e',
}
def exact(text,old,new):
 if text.count(old)!=1:raise SystemExit('pinned splice source mismatch')
 return text.replace(old,new)
p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
for f,h in PINS.items():
 if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('source pin mismatch')
subprocess.run([sys.executable,str(S/'prepare.py'),str(out)],check=True)
f=out/'presenter.rs';s=f.read_text()
s=exact(s,'use std::ffi::c_void;','use std::ffi::c_void;\nmod admission;pub use admission::Admission;use admission::History;')
# Path attribute avoids ambiguity from generated sibling module.
s=exact(s,'mod admission;','#[path="admission.rs"]mod admission;')
s=exact(s,' proof:Option<Proof>,decision:Option<(ProofKey,RenderMode)>,front:Option<Receipt>,',' proof:Option<Proof>,decision:Option<(ProofKey,RenderMode)>,front:Option<Receipt>,\n admission:Admission,history:History<ProofKey>,')
s=exact(s,'proof:None,decision:None,front:None,','proof:None,decision:None,front:None,admission:Admission::Immediate,history:History::new(),')
s=exact(s,' pub fn counters(&self)->RenderCounters{self.counters}',' pub fn new_with_admission(registry:&crate::owner::Registry,surface:Surface,budget:RenderBudget,admission:Admission)->R<Self>{\n  let mut p=Self::new(registry,surface,budget)?;p.admission=admission;Ok(p)\n }\n pub fn counters(&self)->RenderCounters{self.counters}')
s=exact(s,' fn choose(&mut self,key:ProofKey)->R<RenderMode>{\n  if let Some((k,m))=self.decision{if k==key{return Ok(m)}}',''' fn choose(&mut self,key:ProofKey,ready:bool)->R<RenderMode>{
  // Exact previously decided cache may still draw the unchanged committed
  // front while CPU staging is pending. Never newly admit from a pending
  // draw, and do not publish a cold diagnostic decision that would block
  // later eligible admission in this epoch. Full proof already completed.
  if self.admission==Admission::Stable3&&
     (!self.history.admitted(key)||(!ready&&self.decision!=Some((key,RenderMode::FloatCache)))){
    return Ok(RenderMode::Diagnostic)
  }
  if let Some((k,m))=self.decision{if k==key{return Ok(m)}}''')
s=exact(s,'  let mode=self.choose(key)?;','  let ready=s.phase()==crate::original::Phase::Ready;\n  let mode=self.choose(key,ready)?;')
s=exact(s,'  self.targets.publish(back);self.front=Some(receipt);self.sequence=seq;inc(&mut self.counters.complete);','  self.targets.publish(back);self.front=Some(receipt);self.sequence=seq;inc(&mut self.counters.complete);\n  if self.admission==Admission::Stable3&&ready{self.history.complete(key)}')
s=exact(s,'  self.retire()?;self.decision=None;self.fault=false;Ok(())','  self.retire()?;self.decision=None;self.history.reset();self.fault=false;Ok(())')
s=exact(s,'  self.front=None;self.proof=None;self.decision=None;self.closed=true;Ok(())','  self.front=None;self.proof=None;self.decision=None;self.history.reset();self.closed=true;Ok(())')
f.write_text(s)
f=out/'service.rs';s=f.read_text()
s=exact(s,' pub fn lifecycle(&self)->Lifecycle{',''' pub fn new_with_admission(r:&'r Registry,seed:u32,center:Center,feet:[f32;3],payload:BudgetLimits,surface:Surface,render:RenderBudget,admission:crate::presenter::Admission)->R<Self>{
  let session=OriginalSession::new(r,seed,center,feet,payload)?;
  let presenter=Presenter::new_with_admission(r,surface,render,admission)?;
  Ok(Self{session:Some(session),presenter,last_cpu:Counters::default()})
 }
 pub fn lifecycle(&self)->Lifecycle{''')
f.write_text(s)
# Reuse exact stress route, checks, accounting, timing, fault hooks and output.
# Change solely construction option, public report discriminator, and
# main's matched policy order. Dedicated gates are appended independently.
f=out/'stress.rs';s=f.read_text()
s=exact(s,'use presenter::{Surface,RenderBudget,RenderMode,RenderError,Receipt,Memory};','use presenter::{Surface,RenderBudget,RenderMode,RenderError,Receipt,Memory,Admission};')
s=exact(s,'fn run(r:&Registry,cap:usize,expected:Option<&[Trace]>','fn run(r:&Registry,cap:usize,policy:Admission,expected:Option<&[Trace]>')
s=exact(s,'let mut s=SceneService::new(r,41,CENTERS[0],spawn(CENTERS[0]),PAYLOAD,SURFACE,budgets(cap)).unwrap();','let mut s=SceneService::new_with_admission(r,41,CENTERS[0],spawn(CENTERS[0]),PAYLOAD,SURFACE,budgets(cap),policy).unwrap();')
s=exact(s,'fn output(cap:usize,s:&Stats,rows:&[Row]){','fn output(cap:usize,policy:Admission,s:&Stats,rows:&[Row]){\n let policy=if policy==Admission::Immediate{"immediate"}else{"stable3"};')
s=exact(s,'\\"type\\":\\"draw\\",\\"cap\\":{},','\\"type\\":\\"draw\\",\\"policy\\":\\"{}\\",\\"cap\\":{},')
s=exact(s,' cap,row.tick,r.sequence',' policy,cap,row.tick,r.sequence')
s=exact(s,'\\"type\\":\\"summary\\",\\"cap\\":{},','\\"type\\":\\"summary\\",\\"policy\\":\\"{}\\",\\"cap\\":{},')
s=exact(s,' cap,s.step_count,s.turns',' policy,cap,s.step_count,s.turns')
s=s[:s.index('fn main(){')]+(R/'main.rs').read_text()
f.write_text(s)
shutil.copyfile(R/'admission.rs',out/'admission.rs')
