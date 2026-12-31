// SPDX-License-Identifier: Apache-2.0
//! Exact neighbor border-certificate mesh cache experiment. One shared program, clear/depth,
//! local offsets, GPU-only derived cache and one CPU scratch. No gameplay,
//! full-world retained mesh or silent skipping when cache budget is full.
include!("../streaming-playable-host/gl_common.rs");
use crate::certificate::Certificate;
use crate::{mesh::{self,Palette,Signature,Stats,MAX_SECTION_VERTICES},section_play::{Session,LookupCache}};
type EglOwner=(*mut c_void,*mut c_void);
unsafe extern "C"{fn eglGetCurrentContext()->*mut c_void;fn eglGetCurrentDisplay()->*mut c_void;}
fn owner()->Option<EglOwner>{let(d,c)=unsafe{(eglGetCurrentDisplay(),eglGetCurrentContext())};if d.is_null()||c.is_null(){None}else{Some((d,c))}}
pub use crate::renderer::{Limits,Work,Memory};
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct CertWork{
    pub work:Work,pub refreshed:usize,pub checked_borders:usize,pub captured_borders:usize,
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
struct Cached{certificate:Certificate,stats:Stats,buffer:Option<Buffer>}
impl Cached{
    fn bytes(&self)->usize{self.buffer.as_ref().map_or(0,Buffer::bytes)}
    fn destroy(&mut self){if let Some(b)=self.buffer.as_mut(){b.destroy()}}
}
pub struct SectionRenderer{
    p:GlUint,matrix:GlInt,offset:GlInt,max_width:i32,max_height:i32,
    context:EglOwner,limits:Limits,entries:Vec<Cached>,cached_bytes:usize,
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
        // Reserve bounded metadata before GPU allocation.
        let mut entries=Vec::new();entries.try_reserve_exact(limits.max_cache_entries).map_err(|_|"cache metadata allocation")?;
        if entries.capacity()>limits.max_cache_entries{return Err("cache metadata capacity")}
        let p=program()?;
        let matrix=unsafe{glGetUniformLocation(p,b"u_view_projection\0".as_ptr().cast())};
        let offset=unsafe{glGetUniformLocation(p,b"u_section_offset\0".as_ptr().cast())};
        if matrix<0||offset<0||check_gl("section uniforms").is_err(){unsafe{glDeleteProgram(p)};return Err("section uniforms")}
        let transient=match Buffer::new(){Ok(v)=>v,Err(e)=>{unsafe{glDeleteProgram(p)};return Err(e)}};
        Ok(Self{p,matrix,offset,max_width:max[0].min(8192),max_height:max[1].min(8192),context,limits,entries,cached_bytes:0,transient,scratch:Vec::new(),_thread:std::marker::PhantomData})
    }
    pub fn memory(&self)->Memory{
        Memory{entries:self.entries.len(),entry_backing_bytes:self.entries.capacity()*size_of::<Cached>(),
            cached_gpu_payload:self.cached_bytes,transient_gpu_payload:self.transient.bytes(),
            scratch_backing_bytes:self.scratch.capacity()*STRIDE}
    }
    fn prune<const STRIPS:bool,C:LookupCache>(&mut self,s:&Session<'_,STRIPS,C>,p:&Palette,work:&mut CertWork)->Result<(),&'static str>{
        let mut i=0;
        while i<self.entries.len(){
            let key=self.entries[i].certificate.signature().center.key;
            let keep=if s.frame().contains(key){
                let e=&mut self.entries[i];
                let check=e.certificate.refresh_session(s,p).map_err(|_|"invalid border certificate")?;
                work.checked_borders+=check.scanned;
                if check.reusable&&check.changed>0{
                    // Exact center and every changed border class unchanged.
                    // Advance stamps only after all comparisons succeeded.
                    work.refreshed+=1;
                }
                check.reusable
            }else{false};
            if keep{i+=1;continue;}
            let mut old=self.entries.swap_remove(i);
            self.cached_bytes-=old.bytes();old.destroy();work.work.evictions+=1;
        }
        check_gl("cache prune")
    }
    /// Exactly one clear per frame, all resident known faces rendered. Cache
    /// admission failure streams this section via one transient VBO. No
    /// geometry omitted for budget. Limit or GL failure returns error rather
    /// than claiming a successful partial frame.
    pub fn draw<const STRIPS:bool,C:LookupCache>(&mut self,s:&Session<'_,STRIPS,C>,p:&Palette,width:i32,height:i32)->Result<CertWork,&'static str>{
        if owner()!=Some(self.context)||self.p==0{return Err("wrong GL context")}
        if width<=0||height<=0||width>self.max_width||height>self.max_height{return Err("invalid viewport")}
        let m=s.view_projection(width as f32/height as f32);
        if !m.iter().all(|x|x.is_finite()){return Err("invalid matrix")}
        let radius=mesh::window_radius(s,self.limits.max_sections).map_err(|_|"resident section limit")?;
        let center=s.frame().center();let mut report=CertWork::default();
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
            if let Some(entry)=self.entries.iter().find(|e|*e.certificate.signature()==sig){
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
            let fits=self.entries.len()<self.limits.max_cache_entries&&
                self.cached_bytes.checked_add(bytes).is_some_and(|n|n<=self.limits.max_cached_bytes);
            if fits{
                // Deterministic retain-until-leaving/invalid admission; do not
                // thrash a small cache by evicting every valid entry per scan.
                let (certificate,scanned)=Certificate::capture_session(s,p,&sig).map_err(|_|"invalid captured border")?;
                report.captured_borders+=scanned;
                let buffer=if bytes==0{None}else{
                    let mut b=Buffer::new()?;
                    if let Err(e)=b.upload(&self.scratch){b.destroy();return Err(e)}
                    b.draw();work.draws+=1;work.cached_uploads+=1;work.upload_bytes+=bytes;Some(b)
                };
                self.cached_bytes+=bytes;self.entries.push(Cached{certificate,stats,buffer});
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
        debug_assert!(self.entries.len()<=self.limits.max_cache_entries&&self.cached_bytes<=self.limits.max_cached_bytes);
        Ok(report)
    }
    /// Explicit owner-context cleanup only. Context loss: drop Rust state,
    /// let EGL destroy obsolete GL names; never delete into another context.
    pub fn destroy(&mut self)->Result<(),&'static str>{
        if owner()!=Some(self.context){return Err("wrong GL context")}
        for e in &mut self.entries{e.destroy()}self.entries.clear();self.cached_bytes=0;
        self.transient.destroy();self.scratch=Vec::new();
        if self.p!=0{unsafe{glUseProgram(0);glDeleteProgram(self.p)}self.p=0;}
        check_gl("section renderer destroy")
    }
}
