// SPDX-License-Identifier: Apache-2.0
//! Minimal on-context-thread GLES 3.0 renderer for the original voxel slice.
//! No GL resources are shared between contexts, and Drop never issues GL calls.
use crate::world::Vertex;
use std::{ffi::c_void, mem::size_of, ptr};

type GlEnum=u32;
type GlInt=i32;
type GlUint=u32;
type GlSize=i32;
const NO_ERROR:GlEnum=0;
const MAJOR_VERSION:GlEnum=0x821b;
const MAX_VIEWPORT_DIMS:GlEnum=0x0d3a;
const VERTEX_SHADER:GlEnum=0x8b31;
const FRAGMENT_SHADER:GlEnum=0x8b30;
const COMPILE_STATUS:GlEnum=0x8b81;
const LINK_STATUS:GlEnum=0x8b82;
const ARRAY_BUFFER:GlEnum=0x8892;
const STATIC_DRAW:GlEnum=0x88e4;
const FLOAT:GlEnum=0x1406;
const DEPTH_TEST:GlEnum=0x0b71;
const CULL_FACE:GlEnum=0x0b44;
const BACK:GlEnum=0x0405;
const CCW:GlEnum=0x0901;
const LESS:GlEnum=0x0201;
const BLEND:GlEnum=0x0be2;
const SCISSOR_TEST:GlEnum=0x0c11;
const STENCIL_TEST:GlEnum=0x0b90;
const COLOR_BUFFER_BIT:GlEnum=0x4000;
const DEPTH_BUFFER_BIT:GlEnum=0x0100;
const TRIANGLES:GlEnum=0x0004;
/// Absolute upper bound of 24MiB vertex data, before GL driver overhead.
const MAX_VERTICES:usize=1_048_576;
const STRIDE:usize=6*size_of::<f32>();
unsafe extern "C" {
    fn glGetError()->GlEnum;
    fn glGetIntegerv(pname:GlEnum,value:*mut GlInt);
    fn glCreateShader(kind:GlEnum)->GlUint;
    fn glShaderSource(shader:GlUint,count:GlSize,source:*const *const i8,length:*const GlInt);
    fn glCompileShader(shader:GlUint);
    fn glGetShaderiv(shader:GlUint,pname:GlEnum,value:*mut GlInt);
    fn glDeleteShader(shader:GlUint);
    fn glCreateProgram()->GlUint;
    fn glAttachShader(program:GlUint,shader:GlUint);
    fn glLinkProgram(program:GlUint);
    fn glGetProgramiv(program:GlUint,pname:GlEnum,value:*mut GlInt);
    fn glDeleteProgram(program:GlUint);
    fn glGetUniformLocation(program:GlUint,name:*const i8)->GlInt;
    fn glUseProgram(program:GlUint);
    fn glGenVertexArrays(n:GlSize,arrays:*mut GlUint);
    fn glBindVertexArray(vao:GlUint);
    fn glDeleteVertexArrays(n:GlSize,arrays:*const GlUint);
    fn glGenBuffers(n:GlSize,buffers:*mut GlUint);
    fn glBindBuffer(target:GlEnum,buffer:GlUint);
    fn glBufferData(target:GlEnum,size:isize,data:*const c_void,usage:GlEnum);
    fn glDeleteBuffers(n:GlSize,buffers:*const GlUint);
    fn glEnableVertexAttribArray(index:GlUint);
    fn glVertexAttribPointer(index:GlUint,size:GlInt,kind:GlEnum,normalized:u8,stride:GlSize,pointer:*const c_void);
    fn glUniformMatrix4fv(location:GlInt,count:GlSize,transpose:u8,value:*const f32);
    fn glViewport(x:GlInt,y:GlInt,width:GlSize,height:GlSize);
    fn glEnable(cap:GlEnum);
    fn glDisable(cap:GlEnum);
    fn glCullFace(mode:GlEnum);
    fn glFrontFace(mode:GlEnum);
    fn glDepthFunc(func:GlEnum);
    fn glDepthMask(flag:u8);
    fn glColorMask(r:u8,g:u8,b:u8,a:u8);
    fn glClearColor(r:f32,g:f32,b:f32,a:f32);
    fn glClearDepthf(depth:f32);
    fn glClear(mask:GlEnum);
    fn glDrawArrays(mode:GlEnum,first:GlInt,count:GlSize);
}

const VERTEX_SOURCE:&[u8]=br#"#version 300 es
layout(location=0) in vec3 a_position;
layout(location=1) in vec3 a_color;
uniform mat4 u_view_projection;
out mediump vec3 v_color;
void main() {
    gl_Position = u_view_projection * vec4(a_position, 1.0);
    v_color = a_color;
}
"#;
const FRAGMENT_SOURCE:&[u8]=br#"#version 300 es
precision mediump float;
in mediump vec3 v_color;
out vec4 frag_color;
void main() {
    frag_color = vec4(clamp(v_color, 0.0, 1.0), 1.0);
}
"#;

fn check_gl(stage:&'static str)->Result<(),&'static str> {
    if unsafe{glGetError()} == NO_ERROR {Ok(())}
    else {
        // Drain a finite number to keep an error from poisoning all later frames.
        for _ in 0..8{if unsafe{glGetError()}==NO_ERROR {break}}
        Err(stage)
    }
}
fn compile(kind:GlEnum,source:&[u8])->Result<GlUint,&'static str>{
    let shader=unsafe{glCreateShader(kind)};
    if shader==0{return Err("shader allocation failed")}
    let source_ptr=source.as_ptr().cast::<i8>();let length=source.len() as GlInt;
    let mut status=0;
    unsafe {
        glShaderSource(shader,1,&source_ptr,&length);
        glCompileShader(shader);
        glGetShaderiv(shader,COMPILE_STATUS,&mut status);
    }
    if status!=1 || check_gl("shader compile GL error").is_err(){
        unsafe{glDeleteShader(shader)};
        return Err("ES 3 shader compilation failed")
    }
    Ok(shader)
}
fn program()->Result<GlUint,&'static str>{
    let vs=compile(VERTEX_SHADER,VERTEX_SOURCE)?;
    let fs=match compile(FRAGMENT_SHADER,FRAGMENT_SOURCE){
        Ok(shader)=>shader,
        Err(e)=>{unsafe{glDeleteShader(vs)};return Err(e)}
    };
    let p=unsafe{glCreateProgram()};
    let mut status=0;
    unsafe{
        if p!=0{
            glAttachShader(p,vs);glAttachShader(p,fs);glLinkProgram(p);
            glGetProgramiv(p,LINK_STATUS,&mut status);
        }
        glDeleteShader(vs);glDeleteShader(fs);
    }
    if p==0 || status!=1 || check_gl("link GL error").is_err(){
        if p!=0{unsafe{glDeleteProgram(p)}}
        return Err("ES 3 shader program link failed")
    }
    Ok(p)
}

pub struct Renderer{
    program:GlUint,
    vao:GlUint,
    vbo:GlUint,
    uniform:GlInt,
    width:i32,
    height:i32,
    max_width:i32,
    max_height:i32,
    uploaded:Option<u64>,
    vertex_count:i32,
    // State belonged to the creating GL thread/context. Prevent safe moves
    // to another thread; caller must also ensure context is current.
    _thread:std::marker::PhantomData<std::rc::Rc<()>>,
}
impl Renderer{
    /// Requires a current OpenGL ES 3.x context on this thread.
    pub fn new()->Result<Self,&'static str>{
        if size_of::<Vertex>()!=STRIDE||std::mem::offset_of!(Vertex,position)!=0||std::mem::offset_of!(Vertex,color)!=3*size_of::<f32>(){return Err("unexpected Vertex layout")}
        // GL_GET_MAJOR_VERSION without current ES3 context leaves zero or
        // signals INVALID_ENUM/INVALID_OPERATION. In either case fail closed.
        let mut major=0;
        unsafe{glGetIntegerv(MAJOR_VERSION,&mut major)}
        check_gl("ES 3 context unavailable")?;
        if major<3 {return Err("requires OpenGL ES 3.0")}
        let mut max=[0;2];
        unsafe{glGetIntegerv(MAX_VIEWPORT_DIMS,max.as_mut_ptr())}
        check_gl("GL viewport limit unavailable")?;
        if max[0]<1||max[1]<1{return Err("invalid GL viewport limit")}
        let p=program()?;
        let mut r=Self{program:p,vao:0,vbo:0,uniform:-1,width:1,height:1,
            max_width:max[0].min(8192),max_height:max[1].min(8192),uploaded:None,vertex_count:0,
            _thread:std::marker::PhantomData};
        unsafe {
            r.uniform=glGetUniformLocation(p,b"u_view_projection\0".as_ptr().cast());
            glGenVertexArrays(1,&mut r.vao);glGenBuffers(1,&mut r.vbo);
        }
        if r.uniform<0||r.vao==0||r.vbo==0{
            r.destroy();return Err("renderer resource allocation failed")
        }
        unsafe{
            glBindVertexArray(r.vao);glBindBuffer(ARRAY_BUFFER,r.vbo);
            glEnableVertexAttribArray(0);glVertexAttribPointer(0,3,FLOAT,0,STRIDE as i32,ptr::null());
            glEnableVertexAttribArray(1);glVertexAttribPointer(1,3,FLOAT,0,STRIDE as i32,(3*size_of::<f32>()) as *const c_void);
            glBindVertexArray(0);glBindBuffer(ARRAY_BUFFER,0);
        }
        if let Err(e)=check_gl("renderer VAO setup failed"){r.destroy();return Err(e)}
        Ok(r)
    }
    /// Bounds to the device viewport limit and 8192 pixels per dimension.
    /// A zero-size surface disables drawing until resized.
    pub fn resize(&mut self,w:i32,h:i32){
        self.width=w.clamp(0,self.max_width);
        self.height=h.clamp(0,self.max_height);
    }
    /// Caller owns the scene revision; changes to the vertex payload MUST
    /// advance it. The matrix is column-major as required by OpenGL.
    /// No per-frame allocation; no re-upload if the mesh revision is unchanged.
    pub fn draw(&mut self,vertices:&[Vertex],revision:u64,view_projection:&[f32;16])->Result<(),&'static str>{
        if self.program==0 || self.vao==0 || self.vbo==0{return Err("renderer destroyed")}
        if self.width==0||self.height==0{return Ok(())}
        if vertices.len()>MAX_VERTICES||vertices.len()%3!=0{return Err("invalid or oversized triangle mesh")}
        if !view_projection.iter().all(|x|x.is_finite()){return Err("invalid view projection")}
        let n=i32::try_from(vertices.len()).map_err(|_|"mesh vertex count overflow")?;
        if self.uploaded==Some(revision)&&self.vertex_count!=n{return Err("mesh changed without revision")}
        if self.uploaded!=Some(revision){
            let bytes=vertices.len().checked_mul(STRIDE).and_then(|n|isize::try_from(n).ok()).ok_or("mesh byte count overflow")?;
            self.uploaded=None; // a failed glBufferData never marks upload valid.
            unsafe{
                glBindBuffer(ARRAY_BUFFER,self.vbo);
                let data=if vertices.is_empty(){ptr::null()}else{vertices.as_ptr().cast::<c_void>()};
                glBufferData(ARRAY_BUFFER,bytes,data,STATIC_DRAW);
            }
            check_gl("vertex buffer upload failed")?;
            self.vertex_count=n;self.uploaded=Some(revision);
        }
        unsafe{
            glViewport(0,0,self.width,self.height);
            glDisable(BLEND);glDisable(SCISSOR_TEST);glDisable(STENCIL_TEST);
            glEnable(DEPTH_TEST);glDepthFunc(LESS);glDepthMask(1);
            glColorMask(1,1,1,1);
            glEnable(CULL_FACE);glCullFace(BACK);glFrontFace(CCW);
            glClearColor(0.43,0.67,0.90,1.0);glClearDepthf(1.0);
            glClear(COLOR_BUFFER_BIT|DEPTH_BUFFER_BIT);
            glUseProgram(self.program);glUniformMatrix4fv(self.uniform,1,0,view_projection.as_ptr());
            glBindVertexArray(self.vao);
            if self.vertex_count>0{glDrawArrays(TRIANGLES,0,self.vertex_count)}
            glBindVertexArray(0);
        }
        check_gl("GLES frame draw failed")
    }
    /// Must be called only on the owning GL thread with the original context
    /// current. On context loss simply drop this Rust value and create anew.
    pub fn destroy(&mut self){
        unsafe{
            if self.vao!=0{glDeleteVertexArrays(1,&self.vao);self.vao=0;}
            if self.vbo!=0{glDeleteBuffers(1,&self.vbo);self.vbo=0;}
            if self.program!=0{glUseProgram(0);glDeleteProgram(self.program);self.program=0;}
        }
        self.uploaded=None;self.vertex_count=0;
    }
}
