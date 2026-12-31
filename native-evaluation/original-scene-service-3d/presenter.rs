// SPDX-License-Identifier: Apache-2.0
//! Isolated real GLES double-offscreen presentation gate. Front is only
//! a *complete verified offscreen* target, not system display presentation.
use crate::{original::OriginalSession,owner::{Frame,Key,PayloadOwner},mesh3::{self,Palette,Signature,Path,MAX_SECTION_VERTICES},
    world::Vertex,diagnostic::Diagnostic,packed_gl::{ContextToken,MeshCache,Limits}};
use std::ffi::c_void;
type E=*mut c_void;
unsafe extern "C"{
 fn eglGetCurrentDisplay()->E;fn eglGetCurrentContext()->E;
 fn glGetError()->u32;fn glGenTextures(n:i32,p:*mut u32);fn glBindTexture(target:u32,tex:u32);
 fn glTexStorage2D(target:u32,l:i32,format:u32,w:i32,h:i32);fn glTexParameteri(target:u32,p:u32,v:i32);
 fn glDeleteTextures(n:i32,p:*const u32);fn glGenFramebuffers(n:i32,p:*mut u32);
 fn glBindFramebuffer(target:u32,fb:u32);fn glFramebufferTexture2D(target:u32,attachment:u32,texture_target:u32,texture:u32,level:i32);
 fn glCheckFramebufferStatus(target:u32)->u32;fn glDeleteFramebuffers(n:i32,p:*const u32);
 fn glDisable(cap:u32);fn glFinish();
 #[cfg(service_fault)]fn glBindBuffer(target:u32,buffer:u32);
}
const TEX:u32=0x0de1;const FB:u32=0x8d40;
const SECTIONS:usize=18;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum RenderError{Bounds,Context,Closed,Allocation,Mesh,Gl,Fault,RetirementUncertain,Overflow}
type R<T>=Result<T,RenderError>;
fn context()->Option<(E,E)>{
 let(d,c)=unsafe{(eglGetCurrentDisplay(),eglGetCurrentContext())};if d.is_null()||c.is_null(){None}else{Some((d,c))}
}
fn gl_ok()->R<()>{if unsafe{glGetError()}==0{Ok(())}else{Err(RenderError::Gl)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct RenderBudget{
 pub vertex_limit:usize,pub proof_scratch_bytes:usize,pub diagnostic_scratch_bytes:usize,
 pub diagnostic_old_new_gpu_bytes:usize,pub cache_cpu_bytes:usize,pub cache_gpu_bytes:usize,
 pub attachment_bytes:usize,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Surface{pub width:i32,pub height:i32}
impl RenderBudget{
 fn validate(self,s:Surface)->R<usize>{
  if s.width<=0||s.height<=0||s.width>512||s.height>512||self.vertex_limit<6||self.vertex_limit>MAX_SECTION_VERTICES{return Err(RenderError::Bounds)}
  let scratch=self.vertex_limit.checked_mul(24).ok_or(RenderError::Overflow)?;
  let attachments=(s.width as usize).checked_mul(s.height as usize).and_then(|v|v.checked_mul(16)).ok_or(RenderError::Overflow)?;
  // Two RGBA8+D24 targets conservatively charge 4 color+4 depth per
  // pixel per target. These are separately named logical bytes, not VRAM.
  if self.proof_scratch_bytes<scratch||self.diagnostic_scratch_bytes<scratch||
     self.diagnostic_old_new_gpu_bytes<scratch.checked_mul(2).ok_or(RenderError::Overflow)?||
     self.attachment_bytes<attachments||
     self.proof_scratch_bytes>8*1024*1024||self.diagnostic_scratch_bytes>8*1024*1024||
     self.diagnostic_old_new_gpu_bytes>16*1024*1024||self.cache_cpu_bytes>8*1024*1024||
     self.cache_gpu_bytes>64*1024*1024||self.attachment_bytes>8*1024*1024{return Err(RenderError::Bounds)}
  Ok(attachments)
 }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]struct Target{fb:u32,color:u32,depth:u32}
struct Targets{surface:Surface,context:(E,E),targets:[Target;2],front:Option<usize>,logical_bytes:usize}
impl Targets{
 fn new(surface:Surface,logical_bytes:usize)->R<Self>{
  let context=context().ok_or(RenderError::Context)?;gl_ok()?;
  let mut self_=Self{surface,context,targets:[Target::default();2],front:None,logical_bytes};
  for i in 0..2{
   let t=&mut self_.targets[i];
   unsafe{
    glGenTextures(1,&mut t.color);glGenTextures(1,&mut t.depth);glGenFramebuffers(1,&mut t.fb);
    if t.color!=0&&t.depth!=0&&t.fb!=0{
     for (tex,format) in [(t.color,0x8058),(t.depth,0x81a6)]{
      glBindTexture(TEX,tex);glTexStorage2D(TEX,1,format,surface.width,surface.height);
      glTexParameteri(TEX,0x2801,0x2600);glTexParameteri(TEX,0x2800,0x2600);
      glTexParameteri(TEX,0x2802,0x812f);glTexParameteri(TEX,0x2803,0x812f);
     }
     glBindTexture(TEX,t.depth);glTexParameteri(TEX,0x884c,0);
     glBindFramebuffer(FB,t.fb);
     glFramebufferTexture2D(FB,0x8ce0,TEX,t.color,0);
     glFramebufferTexture2D(FB,0x8d00,TEX,t.depth,0);
    }
   }
   let ok=t.color!=0&&t.depth!=0&&t.fb!=0&&unsafe{glCheckFramebufferStatus(FB)}==0x8cd5;
   let error=gl_ok();
   if !ok||error.is_err(){let _=self_.destroy();return Err(RenderError::Gl)}
  }
  unsafe{glBindFramebuffer(FB,0);glBindTexture(TEX,0)};if gl_ok().is_err(){let _=self_.destroy();return Err(RenderError::Gl)}
  Ok(self_)
 }
 fn valid(&self)->bool{context()==Some(self.context)&&self.targets.iter().all(|t|t.fb!=0)}
 fn begin_back(&self)->R<usize>{
  if !self.valid(){return Err(RenderError::Context)}
  let i=self.front.map_or(0,|i|1-i);
  unsafe{glBindFramebuffer(FB,self.targets[i].fb);glDisable(0x0bd0);}gl_ok()?;Ok(i)
 }
 fn finish_back(&self)->R<()>{
  // Host proof deliberately checks completion before publishing front.
  // Not a recommended production per-frame glFinish policy.
  unsafe{glFinish()};gl_ok()
 }
 fn publish(&mut self,i:usize){self.front=Some(i)}
 fn destroy(&mut self)->R<()>{
  if context()!=Some(self.context){return Err(RenderError::Context)}
  unsafe{glBindFramebuffer(FB,0);for t in &mut self.targets{
   if t.fb!=0{glDeleteFramebuffers(1,&t.fb)}
   if t.color!=0{glDeleteTextures(1,&t.color)}
   if t.depth!=0{glDeleteTextures(1,&t.depth)}
   *t=Target::default();
  }}
  self.front=None;self.logical_bytes=0;gl_ok()
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum RenderMode{FloatCache,Diagnostic}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Receipt{
 pub sequence:u64,pub owner_id:u64,pub owner_epoch:u64,pub scene_revision:u64,pub mode:RenderMode,
 pub sections:usize,pub draws:usize,pub hits:usize,pub rebuilds:usize,pub upload_bytes:usize,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct FrontStatus{pub receipt:Receipt,pub current:bool}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct RenderCounters{
 pub attempts:u64,pub complete:u64,pub failed:u64,pub proofs:u64,pub cache_frames:u64,pub diagnostic_frames:u64,pub switches:u64,
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Memory{
 pub attachment_logical_bytes:usize,pub proof_scratch_peak:usize,pub proof_inline_metadata:usize,
 pub renderer_cpu_named:usize,pub renderer_logical_gpu_live:usize,pub renderer_logical_gpu_peak:usize,pub mode:Option<RenderMode>,
 pub cache_cpu_peak:usize,pub cache_gpu_peak:usize,pub diagnostic_scratch_peak:usize,pub diagnostic_gpu_peak:usize,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct ProofKey{owner_id:u64,epoch:u64,frame:Frame}
#[derive(Clone,Copy)]struct Row{key:Key,sig:Signature,bytes:usize}
struct Proof{key:ProofKey,rows:[Option<Row>;SECTIONS],total:usize}
enum Render{None,Cache(MeshCache<false>),Diag(Diagnostic)}
impl Render{fn mode(&self)->Option<RenderMode>{match self{Self::None=>None,Self::Cache(_)=>Some(RenderMode::FloatCache),Self::Diag(_)=>Some(RenderMode::Diagnostic)}}}
pub struct Presenter{
 targets:Targets,token:ContextToken,palette:Palette,budget:RenderBudget,render:Render,
 proof:Option<Proof>,decision:Option<(ProofKey,RenderMode)>,front:Option<Receipt>,
 sequence:u64,counters:RenderCounters,proof_scratch_peak:usize,diag_peak:usize,
 cache_cpu_peak:usize,cache_gpu_peak:usize,diag_scratch_lifetime:usize,diag_gpu_lifetime:usize,
 fault:bool,cleanup_uncertain:bool,closed:bool,#[cfg(service_fault)]inject:u8,
}
fn inc(v:&mut u64){*v=v.saturating_add(1)}
impl Presenter{
 pub fn new(registry:&crate::owner::Registry,surface:Surface,budget:RenderBudget)->R<Self>{
  let logical=budget.validate(surface)?;
  let palette=Palette::new(registry).map_err(|_|RenderError::Mesh)?;
  let token=ContextToken::new().map_err(|_|RenderError::Context)?;
  let targets=Targets::new(surface,logical)?;
  Ok(Self{targets,token,palette,budget,render:Render::None,proof:None,decision:None,front:None,
   sequence:0,counters:RenderCounters::default(),proof_scratch_peak:0,diag_peak:0,cache_cpu_peak:0,cache_gpu_peak:0,diag_scratch_lifetime:0,diag_gpu_lifetime:0,fault:false,cleanup_uncertain:false,closed:false,
   #[cfg(service_fault)]inject:0})
 }
 pub fn counters(&self)->RenderCounters{self.counters}
 pub fn front_status(&self,s:&OriginalSession<'_>)->Option<FrontStatus>{
  // A receipt isn't a live target after context mismatch/target
  // retirement. Renderer-only fault may preserve an actual complete front.
  if !self.targets.valid()||self.targets.front.is_none(){return None}
  self.front.map(|receipt|FrontStatus{current:receipt.owner_id==s.owner_id()&&receipt.owner_epoch==s.epoch()&&receipt.scene_revision==s.revision(),receipt})
 }
 pub fn memory(&self)->Memory{
  let(cpu,live,peak)=match &self.render{
   Render::None=>(0,0,0),
   Render::Cache(c)=>{let m=c.memory();(m.cpu_named_bound,m.gpu_live,m.gpu_peak_old_plus_incoming)},
   Render::Diag(d)=>{let(c,g)=d.memory();(c,g,self.diag_peak)},
  };
  Memory{attachment_logical_bytes:self.targets.logical_bytes,proof_scratch_peak:self.proof_scratch_peak,proof_inline_metadata:std::mem::size_of::<Proof>(),
    renderer_cpu_named:cpu,renderer_logical_gpu_live:live,renderer_logical_gpu_peak:peak,mode:self.render.mode(),
    cache_cpu_peak:self.cache_cpu_peak,cache_gpu_peak:self.cache_gpu_peak,
    diagnostic_scratch_peak:self.diag_scratch_lifetime,diagnostic_gpu_peak:self.diag_gpu_lifetime}
 }
 pub fn faulted(&self)->bool{self.fault}
 fn prove(&mut self,o:&PayloadOwner<'_>,key:ProofKey)->R<()>{
  if self.proof.as_ref().is_some_and(|p|p.key==key){return Ok(())}
  if o.frame()!=key.frame||o.frame().keys().count()!=SECTIONS{return Err(RenderError::Bounds)}
  let mut scratch:Vec<Vertex>=Vec::new();
  scratch.try_reserve_exact(self.budget.vertex_limit).map_err(|_|RenderError::Allocation)?;
  let bytes=scratch.capacity().checked_mul(24).ok_or(RenderError::Overflow)?;
  if scratch.capacity()!=self.budget.vertex_limit||bytes>self.budget.proof_scratch_bytes{return Err(RenderError::Bounds)}
  self.proof_scratch_peak=self.proof_scratch_peak.max(bytes);
  let mut rows=[None;SECTIONS];let mut total=0usize;
  for(i,k)in o.frame().keys().enumerate(){
   let sig=mesh3::signature(o,&self.palette,k).map_err(|_|RenderError::Mesh)?;
   let st=mesh3::build(o,&self.palette,&sig,&mut scratch,self.budget.vertex_limit,Path::Indexed).map_err(|_|RenderError::Mesh)?;
   if scratch.len()!=st.known_faces as usize*6{return Err(RenderError::Mesh)}
   let bytes=scratch.len().checked_mul(24).ok_or(RenderError::Overflow)?;
   total=total.checked_add(bytes).ok_or(RenderError::Overflow)?;
   rows[i]=Some(Row{key:k,sig,bytes});
  }
  // Drop preflight scratch before renderer admission; only fixed exact
  // per-section signature/count proof retained; no duplicate geometry.
  drop(scratch);self.proof=Some(Proof{key,rows,total});self.decision=None;inc(&mut self.counters.proofs);Ok(())
 }
 fn choose(&mut self,key:ProofKey)->R<RenderMode>{
  if let Some((k,m))=self.decision{if k==key{return Ok(m)}}
  let p=self.proof.as_ref().ok_or(RenderError::Mesh)?;
  let cpu=MeshCache::<false>::cpu_required(SECTIONS,self.budget.vertex_limit).ok_or(RenderError::Overflow)?;
  let peak=if let Render::Cache(c)=&self.render{
   let mut n=c.memory().gpu_live;
   // Conservative: don't count eviction/deletion savings. Exact matching
   // current signatures incur no incoming upload; all other rows add.
   for r in p.rows.iter().flatten(){if c.resident_signature(r.key)!=Some(r.sig){n=n.checked_add(r.bytes).ok_or(RenderError::Overflow)?}}
   n
  }else{p.total};
  let mode=if self.budget.cache_gpu_bytes!=0&&cpu<=self.budget.cache_cpu_bytes&&peak<=self.budget.cache_gpu_bytes{
   RenderMode::FloatCache
  }else{RenderMode::Diagnostic};
  self.decision=Some((key,mode));Ok(mode)
 }
 fn retire(&mut self)->R<()>{
  if self.cleanup_uncertain{return Err(RenderError::RetirementUncertain)}
  let result=match &mut self.render{
   Render::None=>Ok(()),
   Render::Cache(c)=>c.destroy(&self.token).map_err(|_|()),
   Render::Diag(d)=>d.destroy().map_err(|_|()),
  };
  if result.is_err(){self.cleanup_uncertain=true;self.fault=true;return Err(RenderError::RetirementUncertain)}
  self.render=Render::None;self.diag_peak=0;Ok(())
 }
 fn select(&mut self,mode:RenderMode)->R<()>{
  if self.render.mode()==Some(mode){return Ok(())}
  self.retire()?;
  self.render=match mode{
   RenderMode::FloatCache=>Render::Cache(MeshCache::new(&self.palette,&self.token,Limits{entries:SECTIONS,
    expanded_vertices:self.budget.vertex_limit,cpu_backing_bytes:self.budget.cache_cpu_bytes,gpu_logical_bytes:self.budget.cache_gpu_bytes}).map_err(|_|RenderError::Gl)?),
   RenderMode::Diagnostic=>Render::Diag(Diagnostic::new(SECTIONS,self.budget.vertex_limit).map_err(|_|RenderError::Gl)?),
  };
  inc(&mut self.counters.switches);Ok(())
 }
 pub fn draw(&mut self,s:&OriginalSession<'_>)->R<Receipt>{
  inc(&mut self.counters.attempts);let result=self.draw_inner(s);
  if result.is_err(){inc(&mut self.counters.failed);}result
 }
 fn draw_inner(&mut self,s:&OriginalSession<'_>)->R<Receipt>{
  if self.closed{return Err(RenderError::Closed)}if self.cleanup_uncertain{return Err(RenderError::RetirementUncertain)}if self.fault{return Err(RenderError::Fault)}if !self.targets.valid(){return Err(RenderError::Context)}
  let seq=self.sequence.checked_add(1).ok_or(RenderError::Overflow)?;
  let surface=self.targets.surface;
  let scene=s.window().scene_view(surface.width,surface.height).map_err(|_|RenderError::Mesh)?;
  let key=ProofKey{owner_id:s.owner_id(),epoch:s.epoch(),frame:s.frame()};
  self.prove(scene.owner(),key)?;
  let mode=self.choose(key)?;
  if self.select(mode).is_err(){
   // Pinned constructor may have attempted cleanup of temporary GL names
   // before returning an error. No way to attest those names retired.
   self.cleanup_uncertain=true;self.fault=true;return Err(RenderError::RetirementUncertain)
  }
  let back=match self.targets.begin_back(){Ok(v)=>v,Err(e)=>{self.fault=true;return Err(e)}};
  #[cfg(service_fault)]let inject=std::mem::replace(&mut self.inject,0);
  #[cfg(service_fault)]if inject==1{unsafe{glBindBuffer(0xdead,0)}}
  // Distinguish an observable GL flag BEFORE any actual renderer call
  // (its tracked objects unchanged) from ambiguous errors inside renderer.
  if gl_ok().is_err(){self.fault=true;return Err(RenderError::Gl)}
  #[cfg(service_fault)]if inject==2{unsafe{glBindBuffer(0xdead,0)}}
  let work=match &mut self.render{
   Render::Cache(c)=>c.draw(&self.token,scene.owner(),&self.palette,scene.anchor(),scene.matrix(),surface.width,surface.height)
    .map(|w|(w.sections,w.draws,w.hits,w.rebuilds,w.upload_bytes)).map_err(|_|RenderError::Gl),
   Render::Diag(d)=>{
    let mut live=d.memory().1;let mut peak=live;
    for row in self.proof.as_ref().expect("proof").rows.iter().flatten(){if row.bytes>0{peak=peak.max(live+row.bytes);live=row.bytes}}
    if peak>self.budget.diagnostic_old_new_gpu_bytes{return Err(RenderError::Bounds)}
    let w=d.draw(scene.owner(),&self.palette,scene.anchor(),scene.matrix(),surface.width,surface.height,Path::Indexed)
      .map(|w|(w.sections,w.draws,0,w.sections,w.upload_bytes)).map_err(|_|RenderError::Gl);
    if w.is_ok(){self.diag_peak=self.diag_peak.max(peak);if d.memory().0>self.budget.diagnostic_scratch_bytes{self.cleanup_uncertain=true;self.fault=true;return Err(RenderError::RetirementUncertain)}}
    w
   }
   Render::None=>Err(RenderError::Gl),
  };
  // Capture named backing even if renderer returned an error; never
  // turn memory telemetry into a successful frame receipt.
  match &self.render{
   Render::Cache(c)=>{let m=c.memory();self.cache_cpu_peak=self.cache_cpu_peak.max(m.cpu_named_bound);
       self.cache_gpu_peak=self.cache_gpu_peak.max(m.gpu_peak_old_plus_incoming);}
   Render::Diag(d)=>{self.diag_scratch_lifetime=self.diag_scratch_lifetime.max(d.memory().0);
       self.diag_gpu_lifetime=self.diag_gpu_lifetime.max(self.diag_peak);}
   Render::None=>(),
  }
  let (sections,draws,hits,rebuilds,upload_bytes)=match work{Ok(w)=>w,Err(_)=>{
   // Pinned renderer may have discarded failed temporary GL cleanup;
   // tracked-name destroy alone cannot prove safe same-context retry.
   self.cleanup_uncertain=true;self.fault=true;return Err(RenderError::RetirementUncertain)
  }};
  if sections!=SECTIONS||self.targets.finish_back().is_err(){
   self.cleanup_uncertain=true;self.fault=true;return Err(RenderError::RetirementUncertain)
  }
  // Only after full draw and actual GL completion check publish back as
  // new front and exact owner/scene receipt. No fallible operations after.
  let receipt=Receipt{sequence:seq,owner_id:key.owner_id,owner_epoch:key.epoch,scene_revision:s.revision(),mode,sections,draws,hits,rebuilds,upload_bytes};
  self.targets.publish(back);self.front=Some(receipt);self.sequence=seq;inc(&mut self.counters.complete);
  match mode{RenderMode::FloatCache=>inc(&mut self.counters.cache_frames),RenderMode::Diagnostic=>inc(&mut self.counters.diagnostic_frames)}
  Ok(receipt)
 }
 /// Explicit renderer reset under same live creating context. Front stays
 /// intact and receipt remains stale/current according to owner revision.
 pub fn reset_renderer(&mut self)->R<()>{
  if self.closed{return Err(RenderError::Closed)}if self.cleanup_uncertain{return Err(RenderError::RetirementUncertain)}if !self.targets.valid(){return Err(RenderError::Context)}
  self.retire()?;self.decision=None;self.fault=false;Ok(())
 }
 pub fn close(&mut self)->R<()>{
  if self.closed{return Ok(())}if self.cleanup_uncertain{return Err(RenderError::RetirementUncertain)}if !self.targets.valid(){return Err(RenderError::Context)}
  self.retire()?;
  if self.targets.destroy().is_err(){self.front=None;self.cleanup_uncertain=true;self.fault=true;return Err(RenderError::RetirementUncertain)}
  self.front=None;self.proof=None;self.decision=None;self.closed=true;Ok(())
 }
 #[cfg(service_fault)]pub(crate) fn inject_gl_error_next(&mut self){self.inject=1}
 #[cfg(service_fault)]pub(crate) fn inject_gl_error_during_draw(&mut self){self.inject=2}
 #[cfg(service_fault)]pub(crate) fn front_handles(&self)->Option<(u32,u32,u32)>{
  self.targets.front.map(|i|{let t=self.targets.targets[i];(t.fb,t.color,t.depth)})
 }
}
