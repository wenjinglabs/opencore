// SPDX-License-Identifier: Apache-2.0
//! Bounded 3D diagnostic draw using same original float shader. No cache,
//! gameplay or flattened retained full-world mesh.
include!("gl_common.rs");
use crate::{owner::PayloadOwner,mesh3::{self,Anchor,Palette,Path,Stats,MAX_SECTION_VERTICES}};
type EglOwner=(*mut c_void,*mut c_void);
unsafe extern "C"{fn eglGetCurrentContext()->*mut c_void;fn eglGetCurrentDisplay()->*mut c_void;}
fn owner()->Option<EglOwner>{let(d,c)=unsafe{(eglGetCurrentDisplay(),eglGetCurrentContext())};if d.is_null()||c.is_null(){None}else{Some((d,c))}}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Work{pub sections:usize,pub draws:usize,pub upload_bytes:usize,pub stats:Stats}
pub struct Diagnostic{
    p:GlUint,vao:GlUint,vbo:GlUint,matrix:GlInt,offset:GlInt,
    context:EglOwner,max_sections:usize,limit:usize,max_width:i32,max_height:i32,
    scratch:Vec<Vertex>,logical_vbo:usize,_thread:std::marker::PhantomData<std::rc::Rc<()>>,
}
impl Diagnostic{
    pub fn new(max_sections:usize,limit:usize)->Result<Self,&'static str>{
        if max_sections==0||max_sections>392||limit<6||limit>MAX_SECTION_VERTICES{return Err("diagnostic bound")}
        if size_of::<Vertex>()!=STRIDE||std::mem::offset_of!(Vertex,position)!=0||std::mem::offset_of!(Vertex,color)!=3*size_of::<f32>(){return Err("vertex layout")}
        let context=owner().ok_or("no current EGL")?;
        let mut major=0;unsafe{glGetIntegerv(MAJOR_VERSION,&mut major)};check_gl("ES3")?;if major<3{return Err("requires GLES3")}
        let mut max=[0;2];unsafe{glGetIntegerv(MAX_VIEWPORT_DIMS,max.as_mut_ptr())};check_gl("viewport limit")?;if max[0]<1||max[1]<1{return Err("viewport limit")}
        let p=program()?;let matrix=unsafe{glGetUniformLocation(p,b"u_view_projection\0".as_ptr().cast())};let offset=unsafe{glGetUniformLocation(p,b"u_section_offset\0".as_ptr().cast())};
        if matrix<0||offset<0||check_gl("uniforms").is_err(){unsafe{glDeleteProgram(p)};return Err("uniforms")}
        let mut d=Self{p,vao:0,vbo:0,matrix,offset,context,max_sections,limit,max_width:max[0].min(8192),max_height:max[1].min(8192),scratch:Vec::new(),logical_vbo:0,_thread:std::marker::PhantomData};
        unsafe{
            glGenVertexArrays(1,&mut d.vao);glGenBuffers(1,&mut d.vbo);
            if d.vao!=0&&d.vbo!=0{
                glBindVertexArray(d.vao);glBindBuffer(ARRAY_BUFFER,d.vbo);
                glEnableVertexAttribArray(0);glVertexAttribPointer(0,3,FLOAT,0,STRIDE as i32,ptr::null());
                glEnableVertexAttribArray(1);glVertexAttribPointer(1,3,FLOAT,0,STRIDE as i32,(3*size_of::<f32>())as *const c_void);
                glBindVertexArray(0);glBindBuffer(ARRAY_BUFFER,0);
            }
        }
        if d.vao==0||d.vbo==0||check_gl("buffer").is_err(){let _=d.destroy();return Err("buffer")}
        Ok(d)
    }
    pub fn memory(&self)->(usize,usize){(self.scratch.capacity()*STRIDE,self.logical_vbo)}
    pub fn draw(&mut self,o:&PayloadOwner<'_>,p:&Palette,a:&Anchor,m:&[f32;16],width:i32,height:i32,path:Path)->Result<Work,&'static str>{
        if owner()!=Some(self.context)||self.p==0{return Err("wrong context")}
        if width<=0||height<=0||width>self.max_width||height>self.max_height||!m.iter().all(|x|x.is_finite()){return Err("invalid view")}
        let frame=o.frame();if !a.matches(frame)||o.registry().fingerprint()!=p.fingerprint(){return Err("anchor or policy")}
        let count=frame.keys().count();if count==0||count>self.max_sections{return Err("section bound")}
        unsafe{
            glViewport(0,0,width,height);glDisable(BLEND);glDisable(SCISSOR_TEST);glDisable(STENCIL_TEST);
            glEnable(DEPTH_TEST);glDepthFunc(LESS);glDepthMask(1);glColorMask(1,1,1,1);
            glEnable(CULL_FACE);glCullFace(BACK);glFrontFace(CCW);
            glClearColor(0.43,0.67,0.90,1.0);glClearDepthf(1.0);glClear(COLOR_BUFFER_BIT|DEPTH_BUFFER_BIT);
            glUseProgram(self.p);glUniformMatrix4fv(self.matrix,1,0,m.as_ptr());glBindVertexArray(self.vao);
        }
        let mut work=Work::default();
        for k in frame.keys(){
            let sig=mesh3::signature(o,p,k).map_err(|_|"invalid signature")?;
            let st=mesh3::build(o,p,&sig,&mut self.scratch,self.limit,path).map_err(|_|"mesh failed")?;
            work.stats.add(st).map_err(|_|"stats bound")?;work.sections+=1;
            if self.scratch.is_empty(){continue}
            let bytes=self.scratch.len().checked_mul(STRIDE).ok_or("byte overflow")?;
            let off=a.offset(k).map_err(|_|"offset")?;
            self.logical_vbo=0;
            unsafe{glBindBuffer(ARRAY_BUFFER,self.vbo);glBufferData(ARRAY_BUFFER,isize::try_from(bytes).map_err(|_|"byte limit")?,self.scratch.as_ptr().cast(),STATIC_DRAW);}
            check_gl("upload")?;self.logical_vbo=bytes;
            unsafe{glUniform3f(self.offset,off[0],off[1],off[2]);glDrawArrays(TRIANGLES,0,self.scratch.len()as i32);}
            work.draws+=1;work.upload_bytes=work.upload_bytes.checked_add(bytes).ok_or("upload sum")?;
        }
        if work.draws==0&&self.logical_vbo>0{unsafe{glBindBuffer(ARRAY_BUFFER,self.vbo);glBufferData(ARRAY_BUFFER,0,ptr::null(),STATIC_DRAW);}check_gl("clear buffer")?;self.logical_vbo=0;}
        unsafe{glBindVertexArray(0);}
        check_gl("frame")?;Ok(work)
    }
    pub fn destroy(&mut self)->Result<(),&'static str>{
        if owner()!=Some(self.context){return Err("wrong context")}
        unsafe{
            glBindVertexArray(0);glUseProgram(0);
            if self.vao!=0{glDeleteVertexArrays(1,&self.vao);self.vao=0;}
            if self.vbo!=0{glDeleteBuffers(1,&self.vbo);self.vbo=0;}
            if self.p!=0{glDeleteProgram(self.p);self.p=0;}
        }
        self.scratch=Vec::new();self.logical_vbo=0;check_gl("destroy")
    }
}
