// SPDX-License-Identifier: Apache-2.0
//! Exact border certificates: bounded hot/cold side-by-side cache vectors. One shared program, clear/depth,
//! local offsets, GPU-only derived cache and one CPU scratch. No gameplay,
//! full-world retained mesh or silent skipping when cache budget is full.
include!("../streaming-playable-host/gl_common.rs");
#[path="split_certificate.rs"]mod proof;
use proof::ColdBorders;
use crate::{mesh::{self,Palette,Signature,Stats,MAX_SECTION_VERTICES},section_play::{Session,LookupCache}};
type EglOwner=(*mut c_void,*mut c_void);
unsafe extern "C"{fn eglGetCurrentContext()->*mut c_void;fn eglGetCurrentDisplay()->*mut c_void;}
fn owner()->Option<EglOwner>{let(d,c)=unsafe{(eglGetCurrentDisplay(),eglGetCurrentContext())};if d.is_null()||c.is_null(){None}else{Some((d,c))}}
pub use crate::renderer::{Limits,Work,Memory};
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct SplitWork{
    pub work:Work,pub refreshed:usize,pub checked_borders:usize,pub captured_borders:usize,pub cold_checks:usize,
}
struct Buffer{vao:GlUint,vbo:GlUint,n:i32}
impl Buffer{
    fn new()->Result<Self,&'static str>{
        let mut b=Self{vao:0,vbo:0,n:0};
        unsafe{glGenVertexArrays(1,&mut b.vao);glGenBuffers(1,&mut b.vbo);}
        if b.vao==0||b.vbo==0{b.destroy();return Err("section buffer allocation")}
        unsafe{
            glBindVertexArray(b.vao);glBindBuffer(ARRAY_BUFFER,b.vbo);
            glEnableVertexAttribArray(0);glVertexAttribPointer(0,3,FLOAT,0,STRIDE as i32,ptr::null());
            glEnableVertexAttribArray(1);glVertexAttribPointer(1,3,FLOAT,0,STRIDE as i32,(3*size_of::<f32>())as *const c_void);
            glBindVertexArray(0);glBindBuffer(ARRAY_BUFFER,0);
        }
        if let Err(e)=check_gl("section VAO setup"){b.destroy();return Err(e)}
        Ok(b)
    }
    fn upload(&mut self,v:&[Vertex])->Result<(),&'static str>{
        if v.len()>MAX_SECTION_VERTICES||v.len()%3!=0{return Err("section mesh bound")}
        let bytes=v.len().checked_mul(STRIDE).and_then(|v|isize::try_from(v).ok()).ok_or("section byte count")?;
        self.n=0; // failed upload never usable
        unsafe{
            glBindBuffer(ARRAY_BUFFER,self.vbo);
            glBufferData(ARRAY_BUFFER,bytes,if v.is_empty(){ptr::null()}else{v.as_ptr().cast()},STATIC_DRAW);
        }
        check_gl("section upload")?;self.n=v.len()as i32;Ok(())
    }
    fn bytes(&self)->usize{self.n as usize*STRIDE}
    fn draw(&self){if self.n>0{unsafe{glBindVertexArray(self.vao);glDrawArrays(TRIANGLES,0,self.n);}}}
    fn destroy(&mut self){unsafe{
        if self.vao!=0{glDeleteVertexArrays(1,&self.vao);self.vao=0;}
        if self.vbo!=0{glDeleteBuffers(1,&self.vbo);self.vbo=0;}
        self.n=0;
    }}
}
struct Cached{signature:Signature,stats:Stats,buffer:Option<Buffer>}
impl Cached{
    fn bytes(&self)->usize{self.buffer.as_ref().map_or(0,Buffer::bytes)}
    fn destroy(&mut self){if let Some(b)=self.buffer.as_mut(){b.destroy()}}
}
/// Owns the two bounded allocations together. No independent mutation of
/// their ordering; every insertion/removal/clear changes both identically.
/// Only hot vector is searched and scanned on exact stable-signature hits.
struct Cache{
    hot:Vec<Cached>,cold:Vec<ColdBorders>,
}
impl Cache{
    fn new(limit:usize)->Result<Self,&'static str>{
        let mut hot=Vec::new();let mut cold=Vec::new();
        hot.try_reserve_exact(limit).map_err(|_|"hot cache allocation")?;
        cold.try_reserve_exact(limit).map_err(|_|"cold cache allocation")?;
        if hot.capacity()!=limit||cold.capacity()!=limit{return Err("split metadata capacity")}
        Ok(Self{hot,cold})
    }
    fn len(&self)->usize{debug_assert_eq!(self.hot.len(),self.cold.len());self.hot.len()}
    fn bytes(&self)->usize{self.hot.capacity()*size_of::<Cached>()+self.cold.capacity()*size_of::<ColdBorders>()}
    fn hot_bytes(&self)->usize{self.hot.capacity()*size_of::<Cached>()}
    fn cold_bytes(&self)->usize{self.cold.capacity()*size_of::<ColdBorders>()}
    fn push(&mut self,entry:Cached,proof:ColdBorders){
        // Both allocations were reserved before GL allocation. No fallible
        // operation/reallocation between coupled insertions.
        assert!(self.len()<self.hot.capacity()&&self.len()<self.cold.capacity());
        self.hot.push(entry);self.cold.push(proof);debug_assert_eq!(self.hot.len(),self.cold.len());
    }
    fn remove(&mut self,i:usize)->Cached{
        assert!(i<self.len());
        let old=self.hot.swap_remove(i);self.cold.swap_remove(i);debug_assert_eq!(self.hot.len(),self.cold.len());old
    }
    fn clear(&mut self){self.hot.clear();self.cold.clear();}
    fn refresh<const STRIPS:bool,C:LookupCache>(&mut self,i:usize,s:&Session<'_,STRIPS,C>,p:&Palette,report:&mut SplitWork)->Result<bool,&'static str>{
        assert!(i<self.len());
        let old=&self.hot[i].signature;
        let now=mesh::signature(s,p,old.center.key).map_err(|_|"invalid resident signature")?;
        // Hot exact-match fast path: never index/load the cold proof.
        if old==&now{return Ok(true)}
        if old.center!=now.center||old.policy!=now.policy||now.policy!=p.fingerprint()||
            old.neighbors[2].is_some()||old.neighbors[3].is_some()||now.neighbors[2].is_some()||now.neighbors[3].is_some(){return Ok(false)}
        // Changed-neighbor path only. Preserve even the check order of the
        // combined exact certificate, including missing transitions.
        report.cold_checks+=1;
        let check=self.cold[i].check_session(s,p,old,&now).map_err(|_|"invalid border certificate")?;
        report.checked_borders+=check.scanned;
        if check.reusable{
            // Every changed class identical; atomic hot stamp update only.
            self.hot[i].signature=now;report.refreshed+=1;
        }
        Ok(check.reusable)
    }
    #[cfg(split_oracle)]
    fn verify<const STRIPS:bool,C:LookupCache>(&self,s:&Session<'_,STRIPS,C>,p:&Palette)->Result<usize,&'static str>{
        // Independent full recapture for every current pair; test-only,
        // never used by actual renderer draw or benchmark.
        if self.hot.len()!=self.cold.len(){return Err("split vector length drift")}
        let mut count=0;
        for (hot,cold)in self.hot.iter().zip(&self.cold){
            let now=mesh::signature(s,p,hot.signature.center.key).map_err(|_|"oracle signature")?;
            if now!=hot.signature{return Err("stale hot signature")}
            let (expected,_)=ColdBorders::capture_session(s,p,&now).map_err(|_|"oracle capture")?;
            if &expected!=cold{return Err("cold proof index drift")}
            count+=1;
        }
        if count!=self.len(){return Err("split length drift")}Ok(count)
    }
}
pub struct SectionRenderer{
    p:GlUint,matrix:GlInt,offset:GlInt,max_width:i32,max_height:i32,
    context:EglOwner,limits:Limits,cache:Cache,cached_bytes:usize,
    transient:Buffer,scratch:Vec<Vertex>,
    _thread:std::marker::PhantomData<std::rc::Rc<()>>,
}
impl SectionRenderer{
    pub fn new(limits:Limits)->Result<Self,&'static str>{
        // This prototype bounds resident rendering to radius3 (49 sections)
        // and cache logical payload ≤8MiB. No silent truncation of geometry.
        if limits.max_sections==0||limits.max_sections>49||limits.max_cache_entries>limits.max_sections||
           limits.max_cached_bytes>8*1024*1024||limits.max_scratch_vertices<6||limits.max_scratch_vertices>MAX_SECTION_VERTICES{
            return Err("invalid renderer limits")
        }
        let context=owner().ok_or("no current EGL")?;
        if size_of::<Vertex>()!=STRIDE||std::mem::offset_of!(Vertex,position)!=0||std::mem::offset_of!(Vertex,color)!=3*size_of::<f32>(){
            return Err("unexpected Vertex layout")
        }
        let mut major=0;unsafe{glGetIntegerv(MAJOR_VERSION,&mut major)};check_gl("ES3 context")?;
        if major<3{return Err("requires GLES3")}
        let mut max=[0;2];unsafe{glGetIntegerv(MAX_VIEWPORT_DIMS,max.as_mut_ptr())};check_gl("viewport limit")?;
        if max[0]<1||max[1]<1{return Err("invalid viewport")}
        // Reserve both bounded backing vectors once before GL allocation.
        let cache=Cache::new(limits.max_cache_entries)?;
        let p=program()?;
        let matrix=unsafe{glGetUniformLocation(p,b"u_view_projection\0".as_ptr().cast())};
        let offset=unsafe{glGetUniformLocation(p,b"u_section_offset\0".as_ptr().cast())};
        if matrix<0||offset<0||check_gl("section uniforms").is_err(){unsafe{glDeleteProgram(p)};return Err("section uniforms")}
        let transient=match Buffer::new(){Ok(v)=>v,Err(e)=>{unsafe{glDeleteProgram(p)};return Err(e)}};
        Ok(Self{p,matrix,offset,max_width:max[0].min(8192),max_height:max[1].min(8192),context,limits,cache,cached_bytes:0,transient,scratch:Vec::new(),_thread:std::marker::PhantomData})
    }
    pub fn memory(&self)->Memory{
        Memory{entries:self.cache.len(),entry_backing_bytes:self.cache.bytes(),
            cached_gpu_payload:self.cached_bytes,transient_gpu_payload:self.transient.bytes(),
            scratch_backing_bytes:self.scratch.capacity()*STRIDE}
    }
    /// Explicit hot and cold reserved backing; no realloc after setup.
    pub fn metadata(&self)->(usize,usize){(self.cache.hot_bytes(),self.cache.cold_bytes())}
    pub fn object_bytes(&self)->usize{size_of::<Self>()}
    #[cfg(split_oracle)]
    pub fn verify_alignment<const STRIPS:bool,C:LookupCache>(&self,s:&Session<'_,STRIPS,C>,p:&Palette)->Result<usize,&'static str>{
        self.cache.verify(s,p)
    }
    fn prune<const STRIPS:bool,C:LookupCache>(&mut self,s:&Session<'_,STRIPS,C>,p:&Palette,work:&mut SplitWork)->Result<(),&'static str>{
        let mut i=0;
        while i<self.cache.len(){
            let key=self.cache.hot[i].signature.center.key;
            let keep=if s.frame().contains(key){self.cache.refresh(i,s,p,work)?}else{false};
            if keep{i+=1;continue;}
            let mut old=self.cache.remove(i);
            self.cached_bytes-=old.bytes();old.destroy();work.work.evictions+=1;
        }
        check_gl("cache prune")
    }
    /// Exactly one clear per frame, all resident known faces rendered. Cache
    /// admission failure streams this section via one transient VBO. No
    /// geometry omitted for budget. Limit or GL failure returns error rather
    /// than claiming a successful partial frame.
    pub fn draw<const STRIPS:bool,C:LookupCache>(&mut self,s:&Session<'_,STRIPS,C>,p:&Palette,width:i32,height:i32)->Result<SplitWork,&'static str>{
        if owner()!=Some(self.context)||self.p==0{return Err("wrong GL context")}
        if width<=0||height<=0||width>self.max_width||height>self.max_height{return Err("invalid viewport")}
        let m=s.view_projection(width as f32/height as f32);
        if !m.iter().all(|x|x.is_finite()){return Err("invalid matrix")}
        let radius=mesh::window_radius(s,self.limits.max_sections).map_err(|_|"resident section limit")?;
        let center=s.frame().center();let mut report=SplitWork::default();
        self.prune(s,p,&mut report)?;
        let work=&mut report.work;
        unsafe{
            glViewport(0,0,width,height);glDisable(BLEND);glDisable(SCISSOR_TEST);glDisable(STENCIL_TEST);
            glEnable(DEPTH_TEST);glDepthFunc(LESS);glDepthMask(1);glColorMask(1,1,1,1);
            glEnable(CULL_FACE);glCullFace(BACK);glFrontFace(CCW);
            glClearColor(0.43,0.67,0.90,1.0);glClearDepthf(1.0);glClear(COLOR_BUFFER_BIT|DEPTH_BUFFER_BIT);
            glUseProgram(self.p);glUniformMatrix4fv(self.matrix,1,0,m.as_ptr());
        }
        for x in center.x-radius..=center.x+radius{for z in center.z-radius..=center.z+radius{
            let key=crate::owner::Key{x,z};
            let sig=mesh::signature(s,p,key).map_err(|_|"invalid section signature")?;
            let offset=mesh::offset(s.frame(),key).map_err(|_|"invalid anchor offset")?;
            unsafe{glUniform3f(self.offset,offset[0],offset[1],offset[2]);}
            if let Some(entry)=self.cache.hot.iter().find(|e|e.signature==sig){
                work.hits+=1;work.stats.add(entry.stats);
                if let Some(b)=entry.buffer.as_ref(){b.draw();work.draws+=1;}
                continue;
            }
            // No borrowed views retained beyond build. Owner is immutable
            // throughout synchronous frame, exact signature again checked.
            let (built,stats)=mesh::build(s,p,key,&mut self.scratch,self.limits.max_scratch_vertices).map_err(|_|"section mesh failed")?;
            if built!=sig{return Err("section signature changed")}
            work.rebuilt+=1;work.stats.add(stats);
            let bytes=self.scratch.len()*STRIDE;
            let fits=self.cache.len()<self.limits.max_cache_entries&&
                self.cached_bytes.checked_add(bytes).is_some_and(|n|n<=self.limits.max_cached_bytes);
            if fits{
                // Deterministic retain-until-leaving/invalid admission; do not
                // thrash a small cache by evicting every valid entry per scan.
                let (certificate,scanned)=ColdBorders::capture_session(s,p,&sig).map_err(|_|"invalid captured border")?;
                report.captured_borders+=scanned;
                let buffer=if bytes==0{None}else{
                    let mut b=Buffer::new()?;
                    if let Err(e)=b.upload(&self.scratch){b.destroy();return Err(e)}
                    b.draw();work.draws+=1;work.cached_uploads+=1;work.upload_bytes+=bytes;Some(b)
                };
                self.cached_bytes+=bytes;self.cache.push(Cached{signature:sig,stats,buffer},certificate);
            }else{
                work.streamed+=1;
                if bytes>0{
                    self.transient.upload(&self.scratch)?;self.transient.draw();work.draws+=1;work.upload_bytes+=bytes;
                }
            }
        }}
        // If a later fully cached frame needs no transient upload, release
        // old logical transient payload instead of retaining its high water.
        if work.streamed==0&&self.transient.bytes()>0{self.transient.upload(&[])?;}
        unsafe{glBindVertexArray(0);}
        check_gl("section frame")?;
        debug_assert!(self.cache.len()<=self.limits.max_cache_entries&&self.cached_bytes<=self.limits.max_cached_bytes);
        Ok(report)
    }
    /// Explicit owner-context cleanup only. Context loss: drop Rust state,
    /// let EGL destroy obsolete GL names; never delete into another context.
    pub fn destroy(&mut self)->Result<(),&'static str>{
        if owner()!=Some(self.context){return Err("wrong GL context")}
        for e in &mut self.cache.hot{e.destroy()}self.cache.clear();self.cached_bytes=0;
        self.transient.destroy();self.scratch=Vec::new();
        if self.p!=0{unsafe{glUseProgram(0);glDeleteProgram(self.p)}self.p=0;}
        check_gl("section renderer destroy")
    }
}
