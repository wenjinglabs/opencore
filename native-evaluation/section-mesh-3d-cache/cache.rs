// SPDX-License-Identifier: Apache-2.0
// Only included in generated pinned packed_gl; same exact float/packed
// shader/mesh functions, no production changes. One cache per context token.
use crate::owner::{Frame,Key};
use crate::mesh3::{Signature,Stats,Path};
use std::sync::atomic::{AtomicU64,Ordering};
static NEXT_CONTEXT_TOKEN:AtomicU64=AtomicU64::new(1);
/// Lifetime token created by EGL lifecycle owner on each new context. It must
/// not be reused after context loss/recreation (EGL handles may be recycled).
/// Actual current display/context checked on every entry, plus !Send.
pub struct ContextToken{id:u64,context:EglOwner,_thread:std::marker::PhantomData<std::rc::Rc<()>>}
impl ContextToken{pub fn new()->Result<Self,&'static str>{let context=owner().ok_or("no current EGL")?;let id=NEXT_CONTEXT_TOKEN.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|x|x.checked_add(1)).map_err(|_|"context token exhausted")?;Ok(Self{id,context,_thread:std::marker::PhantomData})}}
#[derive(Clone,Copy,Debug)]pub struct Limits{pub entries:usize,pub expanded_vertices:usize,pub cpu_backing_bytes:usize,pub gpu_logical_bytes:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum CacheError{Context,Policy,View,Capacity,Allocation,InvalidMesh,Gl,Poisoned,Invariant}
type CR<T>=Result<T,CacheError>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Cached{signature:Signature,stats:Stats,vbo:u32,vao:u32,vertices:i32,bytes:usize}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct CacheWork{pub sections:usize,pub hits:usize,pub rebuilds:usize,pub uploads:usize,pub evictions:usize,pub draws:usize,pub upload_bytes:usize,pub stats:Stats}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct CacheMemory{pub object_bytes:usize,pub scratch_backing:usize,pub metadata_backing:usize,pub staging_entry_bytes:usize,pub cpu_named_bound:usize,pub gpu_live:usize,pub gpu_peak_old_plus_incoming:usize,pub entries:usize,pub vbos:usize,pub uniform_source_bytes:usize}
/// PACKED=false exact float 24B, true exact compact 4B per vertex. Both use
/// identical complete signatures, draw order, cache, capacity and vertex budget.
/// No face instancing. All allocations bounded up front except GL names/store.
pub struct MeshCache<const PACKED:bool>{
 p:u32,matrix:i32,offset:i32,policy:[u8;32],context:EglOwner,token:u64,max_width:i32,max_height:i32,limit:Limits,
 bound:Option<(u64,Frame)>,entries:Vec<Cached>,float:Vec<Vertex>,packed:Vec<Packed>,live:usize,peak:usize,
 poisoned:bool,#[cfg(cache_fault)]fail_upload:bool,_thread:std::marker::PhantomData<std::rc::Rc<()>>,
}
impl<const PACKED:bool>MeshCache<PACKED>{
 pub const fn cpu_required(entries:usize,vertices:usize)->Option<usize>{
  let Some(meta)=entries.checked_mul(size_of::<Cached>())else{return None};let Some(mesh)=vertices.checked_mul(if PACKED{4}else{24})else{return None};let Some(n)=size_of::<Self>().checked_add(size_of::<Cached>())else{return None};let Some(n)=n.checked_add(meta)else{return None};n.checked_add(mesh)
 }
 pub fn new(palette:&Palette,token:&ContextToken,limit:Limits)->CR<Self>{
  if owner()!=Some(token.context){return Err(CacheError::Context)}
  if limit.entries==0||limit.entries>392||limit.expanded_vertices<6||limit.expanded_vertices>MAX_SECTION_VERTICES{return Err(CacheError::Capacity)}
  if Self::cpu_required(limit.entries,limit.expanded_vertices).is_none_or(|b|b>limit.cpu_backing_bytes){return Err(CacheError::Capacity)}
  if size_of::<Vertex>()!=24||std::mem::offset_of!(Vertex,color)!=12||std::mem::offset_of!(Vertex,position)!=0||size_of::<Packed>()!=4{return Err(CacheError::Invariant)}
  let mut entries=Vec::new();entries.try_reserve_exact(limit.entries).map_err(|_|CacheError::Allocation)?;
  let mut float=Vec::new();let mut packed=Vec::new();if PACKED{packed.try_reserve_exact(limit.expanded_vertices).map_err(|_|CacheError::Allocation)?;}else{float.try_reserve_exact(limit.expanded_vertices).map_err(|_|CacheError::Allocation)?;}
  if entries.capacity()!=limit.entries||float.capacity()+packed.capacity()!=limit.expanded_vertices{return Err(CacheError::Capacity)}
  let mut major=0;unsafe{glGetIntegerv(MAJOR_VERSION,&mut major)};check_gl("ES3").map_err(|_|CacheError::Gl)?;if major<3{return Err(CacheError::Gl)}
  let mut max=[0;2];unsafe{glGetIntegerv(MAX_VIEWPORT_DIMS,max.as_mut_ptr())};check_gl("viewport").map_err(|_|CacheError::Gl)?;if max[0]<1||max[1]<1{return Err(CacheError::Gl)}
  let p=if PACKED{packed_program::<false>()}else{program()}.map_err(|_|CacheError::Gl)?;
  let matrix=unsafe{glGetUniformLocation(p,b"u_view_projection\0".as_ptr().cast())};let offset=unsafe{glGetUniformLocation(p,b"u_section_offset\0".as_ptr().cast())};
  if matrix<0||offset<0||check_gl("uniform").is_err(){unsafe{glDeleteProgram(p)}return Err(CacheError::Gl)}
  if PACKED{let colors=unsafe{glGetUniformLocation(p,b"u_colors[0]\0".as_ptr().cast())};if colors<0{unsafe{glDeleteProgram(p)}return Err(CacheError::Gl)}unsafe{glUseProgram(p);glUniform3fv(colors,48,palette.exact_colors().as_ptr().cast());}if check_gl("color").is_err(){unsafe{glDeleteProgram(p)}return Err(CacheError::Gl)}}
  Ok(Self{p,matrix,offset,policy:palette.fingerprint(),context:token.context,token:token.id,max_width:max[0].min(8192),max_height:max[1].min(8192),limit,bound:None,entries,float,packed,live:0,peak:0,poisoned:false,#[cfg(cache_fault)]fail_upload:false,_thread:std::marker::PhantomData})
 }
 pub fn memory(&self)->CacheMemory{let object_bytes=size_of::<Self>();let scratch_backing=self.float.capacity()*24+self.packed.capacity()*4;let metadata_backing=self.entries.capacity()*size_of::<Cached>();let staging_entry_bytes=size_of::<Cached>();CacheMemory{object_bytes,scratch_backing,metadata_backing,staging_entry_bytes,cpu_named_bound:object_bytes+scratch_backing+metadata_backing+staging_entry_bytes,gpu_live:self.live,gpu_peak_old_plus_incoming:self.peak,entries:self.entries.len(),vbos:self.entries.iter().filter(|e|e.vbo!=0).count(),uniform_source_bytes:if PACKED{576}else{0}}}
 pub fn resident_signature(&self,key:Key)->Option<Signature>{self.entries.binary_search_by_key(&key,|e|e.signature.center.key).ok().map(|i|self.entries[i].signature)}
 fn valid_context(&self,t:&ContextToken)->bool{self.context==t.context&&self.token==t.id&&owner()==Some(self.context)&&self.p!=0}
 fn delete(e:Cached){unsafe{if e.vao!=0{glDeleteVertexArrays(1,&e.vao)}if e.vbo!=0{glDeleteBuffers(1,&e.vbo)}}}
 fn prune(&mut self,frame:Frame,id:u64)->CR<usize>{let mut count=0;let mut live=self.live;self.entries.retain(|e|{let keep=e.signature.center.owner_id==id&&frame.contains(e.signature.center.key);if !keep{Self::delete(*e);live-=e.bytes;count+=1}keep});self.live=live;self.bound=Some((id,frame));self.gl("prune")?;Ok(count)}
 fn gl(&mut self,stage:&'static str)->CR<()>{if check_gl(stage).is_err(){self.poisoned=true;Err(CacheError::Gl)}else{Ok(())}}
 #[cfg(cache_fault)]pub fn fail_next_upload_for_test(&mut self){self.fail_upload=true;}
 /// Prepare one replacement without publishing into cache. Existing stale
 /// VBO is still included in self.live during the new allocation/upload.
 fn build(&mut self,o:&PayloadOwner<'_>,p:&Palette,sig:Signature)->CR<Cached>{
  let st=if PACKED{mesh3::build_packed::<false>(o,p,&sig,&mut self.packed,self.limit.expanded_vertices)}else{mesh3::build(o,p,&sig,&mut self.float,self.limit.expanded_vertices,Path::Indexed)}.map_err(|_|CacheError::InvalidMesh)?;
  let (n,ptr,stride)=if PACKED{(self.packed.len(),self.packed.as_ptr().cast::<c_void>(),4)}else{(self.float.len(),self.float.as_ptr().cast::<c_void>(),24)};
  if n!=st.known_faces as usize*6{return Err(CacheError::Invariant)}let bytes=n.checked_mul(stride).ok_or(CacheError::Capacity)?;
  let mut entry=Cached{signature:sig,stats:st,vbo:0,vao:0,vertices:i32::try_from(n).map_err(|_|CacheError::Capacity)?,bytes};
  let peak=self.live.checked_add(bytes).ok_or(CacheError::Capacity)?;if peak>self.limit.gpu_logical_bytes{return Err(CacheError::Capacity)}
  if n==0{return Ok(entry)}
  unsafe{
   glGenVertexArrays(1,&mut entry.vao);glGenBuffers(1,&mut entry.vbo);
   if entry.vao!=0&&entry.vbo!=0{
    glBindVertexArray(entry.vao);glBindBuffer(ARRAY_BUFFER,entry.vbo);
    if PACKED{glEnableVertexAttribArray(0);glVertexAttribIPointer(0,4,UNSIGNED_BYTE,4,std::ptr::null());glVertexAttribDivisor(0,0);}else{glEnableVertexAttribArray(0);glVertexAttribPointer(0,3,FLOAT,0,24,std::ptr::null());glEnableVertexAttribArray(1);glVertexAttribPointer(1,3,FLOAT,0,24,12usize as *const c_void);}
    self.peak=self.peak.max(peak);glBufferData(ARRAY_BUFFER,bytes as isize,ptr,STATIC_DRAW);
   }
   glBindVertexArray(0);glBindBuffer(ARRAY_BUFFER,0);
  }
  let upload=self.gl("upload");if entry.vao==0||entry.vbo==0||upload.is_err(){Self::delete(entry);self.poisoned=true;let _=check_gl("upload cleanup");return Err(CacheError::Gl)}
  #[cfg(cache_fault)]if self.fail_upload{self.fail_upload=false;Self::delete(entry);self.gl("injected upload cleanup")?;return Err(CacheError::Gl)}
  Ok(entry)
 }
 pub fn draw(&mut self,token:&ContextToken,o:&PayloadOwner<'_>,p:&Palette,a:&Anchor,m:&[f32;16],width:i32,height:i32)->CR<CacheWork>{
  if !self.valid_context(token){return Err(CacheError::Context)}if self.poisoned{return Err(CacheError::Poisoned)}
  if width<=0||height<=0||width>self.max_width||height>self.max_height||!m.iter().all(|x|x.is_finite()){return Err(CacheError::View)}
  let frame=o.frame();if !a.matches(frame){return Err(CacheError::View)}if o.registry().fingerprint()!=p.fingerprint()||self.policy!=p.fingerprint(){return Err(CacheError::Policy)}
  let count=frame.keys().count();if count==0||count>self.limit.entries{return Err(CacheError::Capacity)}
  self.gl("preframe")?;let first=frame.keys().next().ok_or(CacheError::Invariant)?;let id=mesh3::signature(o,p,first).map_err(|_|CacheError::Invariant)?.center.owner_id;
  let mut w=CacheWork::default();if self.bound!=Some((id,frame)){w.evictions=self.prune(frame,id)?;}
  unsafe{glViewport(0,0,width,height);glDisable(BLEND);glDisable(SCISSOR_TEST);glDisable(STENCIL_TEST);glEnable(DEPTH_TEST);glDepthFunc(LESS);glDepthMask(1);glColorMask(1,1,1,1);glEnable(CULL_FACE);glCullFace(BACK);glFrontFace(CCW);glClearColor(0.43,0.67,0.90,1.0);glClearDepthf(1.0);glClear(COLOR_BUFFER_BIT|DEPTH_BUFFER_BIT);glUseProgram(self.p);glUniformMatrix4fv(self.matrix,1,0,m.as_ptr());}
  self.gl("frame setup")?;
  for key in frame.keys(){
   let sig=mesh3::signature(o,p,key).map_err(|_|CacheError::Invariant)?;if sig.center.owner_id!=id{return Err(CacheError::Invariant)}
   let pos=self.entries.binary_search_by_key(&key,|e|e.signature.center.key);
   let entry=if let Ok(i)=pos{if self.entries[i].signature==sig{w.hits+=1;self.entries[i]}else{let entry=self.build(o,p,sig)?;let old=self.entries[i];Self::delete(old);self.entries[i]=entry;self.live=self.live-old.bytes+entry.bytes;w.evictions+=1;w.rebuilds+=1;if entry.bytes>0{w.uploads+=1;w.upload_bytes+=entry.bytes;}self.gl("replace")?;entry}}
   else{let i=pos.unwrap_err();if self.entries.len()>=self.limit.entries{return Err(CacheError::Capacity)}let entry=self.build(o,p,sig)?;self.entries.insert(i,entry);self.live+=entry.bytes;w.rebuilds+=1;if entry.bytes>0{w.uploads+=1;w.upload_bytes+=entry.bytes;}entry};
   w.stats.add(entry.stats).map_err(|_|CacheError::Invariant)?;w.sections+=1;if entry.bytes==0{continue}
   let off=a.offset(key).map_err(|_|CacheError::Invariant)?;
   unsafe{glUniform3f(self.offset,off[0],off[1],off[2]);glBindVertexArray(entry.vao);glDrawArrays(TRIANGLES,0,entry.vertices);}w.draws+=1;
  }
  unsafe{glBindVertexArray(0)}self.gl("draw")?;debug_assert!(self.live<=self.limit.gpu_logical_bytes&&self.entries.len()<=self.limit.entries&&self.entries.windows(2).all(|v|v[0].signature.center.key<v[1].signature.center.key));Ok(w)
 }
 pub fn destroy(&mut self,token:&ContextToken)->CR<()>{if !self.valid_context(token){return Err(CacheError::Context)}unsafe{glBindVertexArray(0);glUseProgram(0)}for e in self.entries.drain(..){Self::delete(e)}unsafe{glDeleteProgram(self.p)}self.p=0;self.live=0;self.entries=Vec::new();self.float=Vec::new();self.packed=Vec::new();self.gl("destroy")}
}
