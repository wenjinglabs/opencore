// SPDX-License-Identifier: Apache-2.0
// Included only in generated pinned packed_gl, after exact full cache. Same
// actual Owner3D full signatures, mesh/GL primitives; selective admission,
// one bounded reusable streaming store. No geometry omitted for cache budget.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Admission{Immediate,SecondSight}
#[derive(Clone,Copy,Debug)]pub struct SelectLimits{pub max_sections:usize,pub entries:usize,pub probation_entries:usize,pub expanded_vertices:usize,pub cpu_backing_bytes:usize,pub resident_gpu_bytes:usize,pub stream_gpu_bytes:usize,pub total_gpu_bytes:usize}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct SelectWork{pub work:CacheWork,pub admitted:usize,pub admitted_upload_bytes:usize,pub streamed:usize,pub stream_uploads:usize,pub stream_upload_bytes:usize,pub eligible:usize,pub probation:usize}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct SelectMemory{pub scratch_backing:usize,pub cache_metadata:usize,pub probation_backing:usize,pub object_and_staging:usize,pub cpu_named_bound:usize,pub resident_live:usize,pub stream_live:usize,pub total_live:usize,pub peak_resident_old_plus_incoming:usize,pub peak_stream_old_plus_incoming:usize,pub peak_total_old_plus_incoming:usize,pub cache_entries:usize,pub cache_vbos:usize,pub probation_records:usize,pub uniform_source_bytes:usize}
pub struct SelectiveCache<const PACKED:bool>{
 inner:MeshCache<PACKED>,admission:Admission,limits:SelectLimits,previous:Vec<Signature>,next:Vec<Signature>,
 stream_vao:u32,stream_vbo:u32,stream_live:usize,stream_peak:usize,total_peak:usize,
}
impl<const PACKED:bool>SelectiveCache<PACKED>{
 pub const fn cpu_required(entries:usize,probe:usize,vertices:usize)->Option<usize>{
  let Some(inner)=MeshCache::<PACKED>::cpu_required(entries,vertices)else{return None};let extra=size_of::<Self>()-size_of::<MeshCache<PACKED>>();let Some(n)=inner.checked_add(extra)else{return None};let Some(b)=probe.checked_mul(2*size_of::<Signature>())else{return None};n.checked_add(b)
 }
 pub fn new(p:&Palette,t:&ContextToken,admission:Admission,l:SelectLimits)->CR<Self>{
  if l.max_sections==0||l.max_sections>392||l.entries==0||l.entries>l.max_sections||l.probation_entries>l.max_sections||l.resident_gpu_bytes.checked_add(l.stream_gpu_bytes).is_none_or(|n|n>l.total_gpu_bytes){return Err(CacheError::Capacity)}
  if (admission==Admission::Immediate&&l.probation_entries!=0)||(admission==Admission::SecondSight&&l.probation_entries==0){return Err(CacheError::Capacity)}
  if Self::cpu_required(l.entries,l.probation_entries,l.expanded_vertices).is_none_or(|n|n>l.cpu_backing_bytes){return Err(CacheError::Capacity)}
  let mut previous=Vec::new();let mut next=Vec::new();previous.try_reserve_exact(l.probation_entries).map_err(|_|CacheError::Allocation)?;next.try_reserve_exact(l.probation_entries).map_err(|_|CacheError::Allocation)?;
  if previous.capacity()!=l.probation_entries||next.capacity()!=l.probation_entries{return Err(CacheError::Capacity)}
  let mut inner=MeshCache::new(p,t,Limits{entries:l.entries,expanded_vertices:l.expanded_vertices,cpu_backing_bytes:MeshCache::<PACKED>::cpu_required(l.entries,l.expanded_vertices).ok_or(CacheError::Capacity)?,gpu_logical_bytes:l.resident_gpu_bytes})?;
  let (vao,vbo)=Self::gen_handles();if vao==0||vbo==0||check_gl("stream allocation").is_err(){Self::delete_handles(vao,vbo);let _=inner.destroy(t);return Err(CacheError::Gl)}
  Ok(Self{inner,admission,limits:l,previous,next,stream_vao:vao,stream_vbo:vbo,stream_live:0,stream_peak:0,total_peak:0})
 }
 fn gen_handles()->(u32,u32){let(mut vao,mut vbo)=(0,0);unsafe{
  glGenVertexArrays(1,&mut vao);glGenBuffers(1,&mut vbo);
  if vao!=0&&vbo!=0{glBindVertexArray(vao);glBindBuffer(ARRAY_BUFFER,vbo);
   if PACKED{glEnableVertexAttribArray(0);glVertexAttribIPointer(0,4,UNSIGNED_BYTE,4,std::ptr::null());glVertexAttribDivisor(0,0);}else{glEnableVertexAttribArray(0);glVertexAttribPointer(0,3,FLOAT,0,24,std::ptr::null());glEnableVertexAttribArray(1);glVertexAttribPointer(1,3,FLOAT,0,24,12usize as *const c_void);}
   glBindVertexArray(0);glBindBuffer(ARRAY_BUFFER,0);
  }
 }(vao,vbo)}
 fn delete_handles(vao:u32,vbo:u32){unsafe{if vao!=0{glDeleteVertexArrays(1,&vao)}if vbo!=0{glDeleteBuffers(1,&vbo)}}}
 pub fn memory(&self)->SelectMemory{let m=self.inner.memory();let probation_backing=(self.previous.capacity()+self.next.capacity())*size_of::<Signature>();let object_and_staging=size_of::<Self>()+m.staging_entry_bytes;SelectMemory{scratch_backing:m.scratch_backing,cache_metadata:m.metadata_backing,probation_backing,object_and_staging,cpu_named_bound:object_and_staging+m.scratch_backing+m.metadata_backing+probation_backing,resident_live:m.gpu_live,stream_live:self.stream_live,total_live:m.gpu_live+self.stream_live,peak_resident_old_plus_incoming:m.gpu_peak_old_plus_incoming,peak_stream_old_plus_incoming:self.stream_peak,peak_total_old_plus_incoming:self.total_peak,cache_entries:m.entries,cache_vbos:m.vbos,probation_records:self.previous.len(),uniform_source_bytes:m.uniform_source_bytes}}
 pub fn resident_signature(&self,k:Key)->Option<Signature>{self.inner.resident_signature(k)}
 fn qualified(&self,s:&Signature)->bool{self.admission==Admission::Immediate||self.previous.binary_search_by_key(&s.center.key,|p|p.center.key).ok().is_some_and(|i|self.previous[i]==*s)}
 fn remember(&mut self,s:Signature){if self.admission==Admission::SecondSight&&self.next.len()<self.limits.probation_entries{debug_assert!(self.next.last().is_none_or(|p|p.center.key<s.center.key));self.next.push(s);}}
 fn prepare_mesh(&mut self,o:&PayloadOwner<'_>,p:&Palette,s:Signature)->CR<(Cached,*const c_void)>{
  let st=if PACKED{mesh3::build_packed::<false>(o,p,&s,&mut self.inner.packed,self.limits.expanded_vertices)}else{mesh3::build(o,p,&s,&mut self.inner.float,self.limits.expanded_vertices,Path::Indexed)}.map_err(|_|CacheError::InvalidMesh)?;
  let(n,ptr,stride)=if PACKED{(self.inner.packed.len(),self.inner.packed.as_ptr().cast::<c_void>(),4)}else{(self.inner.float.len(),self.inner.float.as_ptr().cast::<c_void>(),24)};
  if n!=st.known_faces as usize*6{return Err(CacheError::Invariant)}let bytes=n.checked_mul(stride).ok_or(CacheError::Capacity)?;
  Ok((Cached{signature:s,stats:st,vbo:0,vao:0,vertices:i32::try_from(n).map_err(|_|CacheError::Capacity)?,bytes},ptr))
 }
 fn can_admit(&self,pos:Result<usize,usize>,bytes:usize)->bool{
  (pos.is_ok()||self.inner.entries.len()<self.limits.entries)&&self.inner.live.checked_add(bytes).is_some_and(|n|n<=self.limits.resident_gpu_bytes&&n.checked_add(self.stream_live).is_some_and(|t|t<=self.limits.total_gpu_bytes))
 }
 fn admit(&mut self,mut e:Cached,ptr:*const c_void,pos:Result<usize,usize>)->CR<usize>{
  if !self.can_admit(pos,e.bytes){return Err(CacheError::Capacity)}
  if e.bytes>0{let (vao,vbo)=Self::gen_handles();e.vao=vao;e.vbo=vbo;if vao==0||vbo==0||self.inner.gl("admit handles").is_err(){Self::delete_handles(vao,vbo);self.inner.poisoned=true;let _=check_gl("admit cleanup");return Err(CacheError::Gl)}
   let proposed=self.inner.live+e.bytes;self.inner.peak=self.inner.peak.max(proposed);self.total_peak=self.total_peak.max(proposed+self.stream_live);
   unsafe{glBindBuffer(ARRAY_BUFFER,vbo);glBufferData(ARRAY_BUFFER,e.bytes as isize,ptr,STATIC_DRAW);glBindBuffer(ARRAY_BUFFER,0);}
   if self.inner.gl("admit upload").is_err(){Self::delete_handles(vao,vbo);let _=check_gl("admit cleanup");return Err(CacheError::Gl)}
   #[cfg(cache_fault)]if self.inner.fail_upload{self.inner.fail_upload=false;Self::delete_handles(vao,vbo);self.inner.gl("injected admission cleanup")?;return Err(CacheError::Gl)}
  }
  let evicted=match pos{Ok(i)=>{let old=self.inner.entries[i];MeshCache::<PACKED>::delete(old);self.inner.entries[i]=e;self.inner.live=self.inner.live-old.bytes+e.bytes;1},Err(i)=>{self.inner.entries.insert(i,e);self.inner.live+=e.bytes;0}};self.inner.gl("admit publish")?;Ok(evicted)
 }
 /// Reuse exactly one temporary store, never publish it as a resident mesh.
 /// Cache cap exhaustion alone selects this path; only actual stream/mesh cap
 /// or GL error fails a frame. Old live store counted until successful upload.
 fn stream(&mut self,e:Cached,ptr:*const c_void,offset:[f32;3])->CR<()>{
  if e.bytes==0{return Ok(())}
  let proposed=self.stream_live.checked_add(e.bytes).ok_or(CacheError::Capacity)?;let total=self.inner.live.checked_add(proposed).ok_or(CacheError::Capacity)?;
  if proposed>self.limits.stream_gpu_bytes||total>self.limits.total_gpu_bytes{return Err(CacheError::Capacity)}
  self.stream_peak=self.stream_peak.max(proposed);self.total_peak=self.total_peak.max(total);
  unsafe{glBindBuffer(ARRAY_BUFFER,self.stream_vbo);glBufferData(ARRAY_BUFFER,e.bytes as isize,ptr,STATIC_DRAW);glBindBuffer(ARRAY_BUFFER,0);}
  self.inner.gl("stream upload")?;self.stream_live=e.bytes;
  self.render(e.vertices,self.stream_vao,offset);Ok(())
 }
 fn render(&self,vertices:i32,vao:u32,off:[f32;3]){if vertices!=0{unsafe{glUniform3f(self.inner.offset,off[0],off[1],off[2]);glBindVertexArray(vao);glDrawArrays(TRIANGLES,0,vertices)}}}
 fn drop_stale(&mut self,pos:Result<usize,usize>)->CR<usize>{if let Ok(i)=pos{let e=self.inner.entries.remove(i);MeshCache::<PACKED>::delete(e);self.inner.live-=e.bytes;self.inner.gl("retire stale")?;Ok(1)}else{Ok(0)}}
 #[cfg(cache_fault)]pub fn fail_next_admission_for_test(&mut self){self.inner.fail_upload=true;}
 pub fn draw(&mut self,t:&ContextToken,o:&PayloadOwner<'_>,p:&Palette,a:&Anchor,m:&[f32;16],width:i32,height:i32)->CR<SelectWork>{
  if !self.inner.valid_context(t){return Err(CacheError::Context)}if self.inner.poisoned{return Err(CacheError::Poisoned)}
  if width<=0||height<=0||width>self.inner.max_width||height>self.inner.max_height||!m.iter().all(|x|x.is_finite()){return Err(CacheError::View)}
  let f=o.frame();if !a.matches(f){return Err(CacheError::View)}if o.registry().fingerprint()!=p.fingerprint()||self.inner.policy!=p.fingerprint(){return Err(CacheError::Policy)}
  let count=f.keys().count();if count==0||count>self.limits.max_sections{return Err(CacheError::Capacity)}self.next.clear();
  self.inner.gl("preframe")?;let id=mesh3::signature(o,p,f.keys().next().ok_or(CacheError::Invariant)?).map_err(|_|CacheError::Invariant)?.center.owner_id;
  let mut w=SelectWork::default();if self.inner.bound!=Some((id,f)){w.work.evictions=self.inner.prune(f,id)?;}
  unsafe{glViewport(0,0,width,height);glDisable(BLEND);glDisable(SCISSOR_TEST);glDisable(STENCIL_TEST);glEnable(DEPTH_TEST);glDepthFunc(LESS);glDepthMask(1);glColorMask(1,1,1,1);glEnable(CULL_FACE);glCullFace(BACK);glFrontFace(CCW);glClearColor(0.43,0.67,0.90,1.0);glClearDepthf(1.0);glClear(COLOR_BUFFER_BIT|DEPTH_BUFFER_BIT);glUseProgram(self.inner.p);glUniformMatrix4fv(self.inner.matrix,1,0,m.as_ptr());}
  self.inner.gl("frame setup")?;
  for k in f.keys(){
   let s=mesh3::signature(o,p,k).map_err(|_|CacheError::Invariant)?;if s.center.owner_id!=id{return Err(CacheError::Invariant)}
   let pos=self.inner.entries.binary_search_by_key(&k,|e|e.signature.center.key);
   let off=a.offset(k).map_err(|_|CacheError::Invariant)?;
   let (st,bytes)=if let Some(e)=pos.ok().and_then(|i|self.inner.entries.get(i)).copied().filter(|e|e.signature==s){w.work.hits+=1;self.render(e.vertices,e.vao,off);(e.stats,e.bytes)}else{
    let(e,ptr)=self.prepare_mesh(o,p,s)?;w.work.rebuilds+=1;let qualified=self.qualified(&s);w.eligible+=usize::from(qualified);
    if qualified&&self.can_admit(pos,e.bytes){
     w.work.evictions+=self.admit(e,ptr,pos)?;w.admitted+=1;if e.bytes>0{w.work.uploads+=1;w.work.upload_bytes+=e.bytes;w.admitted_upload_bytes+=e.bytes;}
     let i=self.inner.entries.binary_search_by_key(&k,|e|e.signature.center.key).map_err(|_|CacheError::Invariant)?;let cached=self.inner.entries[i];self.render(cached.vertices,cached.vao,off);
    }else{
     self.stream(e,ptr,off)?;w.work.evictions+=self.drop_stale(pos)?;w.streamed+=1;self.remember(s);if e.bytes>0{w.work.uploads+=1;w.work.upload_bytes+=e.bytes;w.stream_uploads+=1;w.stream_upload_bytes+=e.bytes;}
    }(e.stats,e.bytes)
   };
   w.work.sections+=1;w.work.stats.add(st).map_err(|_|CacheError::Invariant)?;w.work.draws+=usize::from(bytes>0);
  }
  if w.stream_uploads==0&&self.stream_live>0{unsafe{glBindBuffer(ARRAY_BUFFER,self.stream_vbo);glBufferData(ARRAY_BUFFER,0,std::ptr::null(),STATIC_DRAW);glBindBuffer(ARRAY_BUFFER,0);}self.inner.gl("stream empty")?;self.stream_live=0;}
  unsafe{glBindVertexArray(0)}self.inner.gl("draw")?;
  // Only complete successful frames advance probation. It is admission-only;
  // no cache hit ever depends on these records. A failed frame can retain
  // prior exact completed entries, but cannot seed new probation.
  std::mem::swap(&mut self.previous,&mut self.next);self.next.clear();w.probation=self.previous.len();
  debug_assert!(self.inner.live<=self.limits.resident_gpu_bytes&&self.stream_live<=self.limits.stream_gpu_bytes&&self.inner.live+self.stream_live<=self.limits.total_gpu_bytes);Ok(w)
 }
 pub fn destroy(&mut self,t:&ContextToken)->CR<()>{if !self.inner.valid_context(t){return Err(CacheError::Context)}Self::delete_handles(self.stream_vao,self.stream_vbo);self.stream_vao=0;self.stream_vbo=0;self.stream_live=0;self.previous=Vec::new();self.next=Vec::new();self.inner.destroy(t)}
}
