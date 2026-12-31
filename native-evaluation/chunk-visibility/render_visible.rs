// SPDX-License-Identifier: Apache-2.0
//! Experimental conservative draw-only frustum rejection; original packed geometry.
//! No GL resources are shared between contexts, and Drop never issues GL calls.
use crate::mesh::{PackedVertex,palette};
use crate::frustum::chunk_mask;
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
const UNSIGNED_BYTE:GlEnum=0x1401;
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
/// Absolute upper bound of 4MiB explicit vertex data before driver overhead.
const MAX_VERTICES:usize=1_048_576;
const STRIDE:usize=4;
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
    fn glUniform3fv(location:GlInt,count:GlSize,value:*const f32);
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
layout(location=0) in highp vec4 a_packed;
uniform vec3 u_palette[42];
uniform mat4 u_view_projection;
out mediump vec3 v_color;
void main() {
    gl_Position = u_view_projection * vec4(a_packed.xyz, 1.0);
    v_color = u_palette[int(a_packed.w)];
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

#[derive(Clone,Copy,Debug,Default)]
pub struct Submission {
    pub visible_mask:u8,pub drawn_mask:u8,pub draws:usize,pub vertices:usize,
}
pub struct VisibleRenderer {
    program:GlUint,
    vaos:[GlUint;4],
    vbos:[GlUint;4],
    uniform:GlInt,
    width:i32,height:i32,max_width:i32,max_height:i32,
    uploaded:[Option<u64>;4],
    counts:[i32;4],
    trusted_bounds:[bool;4],
    _thread:std::marker::PhantomData<std::rc::Rc<()>>,
}
impl VisibleRenderer {
    /// Requires current ES 3.x context and the same GL thread for the object lifetime.
    pub fn new()->Result<Self,&'static str>{
        if size_of::<PackedVertex>()!=STRIDE || std::mem::offset_of!(PackedVertex,data)!=0 {
            return Err("unexpected packed vertex layout")
        }
        let mut major=0;
        unsafe{glGetIntegerv(MAJOR_VERSION,&mut major)}
        check_gl("ES 3 context unavailable")?;
        if major<3{return Err("requires OpenGL ES 3.0")}
        let mut max=[0;2];unsafe{glGetIntegerv(MAX_VIEWPORT_DIMS,max.as_mut_ptr())}
        check_gl("GL viewport limit unavailable")?;
        if max[0]<1||max[1]<1{return Err("invalid GL viewport limit")}
        let colors:[[f32;3];42]=palette();
        if colors.iter().flatten().any(|&v|!v.is_finite()||!(0.0..=1.0).contains(&v)){return Err("invalid palette")}
        let p=program()?;
        let mut r=Self{program:p,vaos:[0;4],vbos:[0;4],uniform:-1,width:1,height:1,
           max_width:max[0].min(8192),max_height:max[1].min(8192),uploaded:[None;4],counts:[0;4],trusted_bounds:[false;4],
           _thread:std::marker::PhantomData};
        let palette_uniform;
        unsafe{
            r.uniform=glGetUniformLocation(p,b"u_view_projection\0".as_ptr().cast());
            palette_uniform=glGetUniformLocation(p,b"u_palette[0]\0".as_ptr().cast());
            glGenVertexArrays(4,r.vaos.as_mut_ptr());glGenBuffers(4,r.vbos.as_mut_ptr());
        }
        if r.uniform<0||palette_uniform<0||r.vaos.contains(&0)||r.vbos.contains(&0){
            r.destroy();return Err("packed renderer resource allocation failed")
        }
        unsafe {
            glUseProgram(p);
            glUniform3fv(palette_uniform,42,colors.as_ptr().cast::<f32>());
            for i in 0..4 {
                glBindVertexArray(r.vaos[i]);glBindBuffer(ARRAY_BUFFER,r.vbos[i]);
                glEnableVertexAttribArray(0);
                // Non-normalized byte -> float is exact for all [0,255] values.
                glVertexAttribPointer(0,4,UNSIGNED_BYTE,0,STRIDE as i32,ptr::null());
            }
            glBindVertexArray(0);glBindBuffer(ARRAY_BUFFER,0);
        }
        if let Err(e)=check_gl("packed VAO/palette setup failed"){r.destroy();return Err(e)}
        Ok(r)
    }
    pub fn resize(&mut self,w:i32,h:i32){
        self.width=w.clamp(0,self.max_width);self.height=h.clamp(0,self.max_height);
    }
    /// Revision changes must accompany vertex changes. Each of the four VBOs
    /// retains its own upload generation, independent of other chunks.
    /// Per-vertex validation and GL uploads are restricted to dirty chunks.
    pub fn draw(&mut self,chunks:&[Vec<PackedVertex>;4],revisions:&[u64;4],view_projection:&[f32;16])->Result<Submission,&'static str>{
        self.draw_mode(chunks,revisions,view_projection,true)
    }
    /// Experiment control: toggle only the conservative decision in the
    /// exact same function/program/VAO state. No production mode switch.
    #[inline(never)]
    pub fn draw_mode(&mut self,chunks:&[Vec<PackedVertex>;4],revisions:&[u64;4],view_projection:&[f32;16],cull:bool)->Result<Submission,&'static str>{
        if self.program==0||self.vaos.contains(&0)||self.vbos.contains(&0){return Err("renderer destroyed")}
        if self.width==0||self.height==0{return Ok(Submission::default())}
        if !view_projection.iter().all(|x|x.is_finite()){return Err("invalid view projection")}
        let mut total=0usize;
        let mut trust=self.trusted_bounds;
        for i in 0..4{
            let len=chunks[i].len();
            total=total.checked_add(len).ok_or("mesh vertex count overflow")?;
            if total>MAX_VERTICES||len%3!=0{return Err("invalid or oversized triangle mesh")}
            if self.uploaded[i]==Some(revisions[i]) {
                if self.counts[i] as usize!=len{return Err("mesh changed without revision")}
            }else{
                let (x0,z0)=((i%2) as u8*16,(i/2) as u8*16);
                trust[i]=true;
                for v in &chunks[i]{
                    let [x,y,z,m]=v.data;
                    if x>32||y>24||z>32||!(6..42).contains(&m){return Err("invalid packed vertex")}
                    // If a caller provides globally valid vertices outside the
                    // assigned chunk, keep drawing it instead of trusting an
                    // undersized AABB. This does not change baseline validation.
                    trust[i]&=x>=x0&&x<=x0+16&&z>=z0&&z<=z0+16;
                }
            }
        }
        for i in 0..4{
            if self.uploaded[i]==Some(revisions[i]){continue}
            let vertices=&chunks[i];
            let bytes=vertices.len().checked_mul(STRIDE).and_then(|n|isize::try_from(n).ok()).ok_or("mesh byte count overflow")?;
            self.uploaded[i]=None;
            unsafe{
                glBindBuffer(ARRAY_BUFFER,self.vbos[i]);
                let data=if vertices.is_empty(){ptr::null()}else{vertices.as_ptr().cast()};
                glBufferData(ARRAY_BUFFER,bytes,data,STATIC_DRAW);
            }
            check_gl("packed vertex upload failed")?;
            self.counts[i]=vertices.len() as i32;self.uploaded[i]=Some(revisions[i]);self.trusted_bounds[i]=trust[i];
        }
        let mut visible=if cull{chunk_mask(view_projection)}else{0b1111};
        for i in 0..4{if !self.trusted_bounds[i]{visible|=1<<i}}
        let mut submitted=Submission{visible_mask:visible,..Submission::default()};
        unsafe{
            glViewport(0,0,self.width,self.height);
            glDisable(BLEND);glDisable(SCISSOR_TEST);glDisable(STENCIL_TEST);
            glEnable(DEPTH_TEST);glDepthFunc(LESS);glDepthMask(1);glColorMask(1,1,1,1);
            glEnable(CULL_FACE);glCullFace(BACK);glFrontFace(CCW);
            glClearColor(0.43,0.67,0.90,1.0);glClearDepthf(1.0);
            glClear(COLOR_BUFFER_BIT|DEPTH_BUFFER_BIT);
            glUseProgram(self.program);glUniformMatrix4fv(self.uniform,1,0,view_projection.as_ptr());
            for i in 0..4{
                if self.counts[i]==0||visible&(1<<i)==0{continue}
                glBindVertexArray(self.vaos[i]);glDrawArrays(TRIANGLES,0,self.counts[i]);
                submitted.drawn_mask|=1<<i;submitted.draws+=1;submitted.vertices+=self.counts[i]as usize;
            }
            glBindVertexArray(0);
        }
        check_gl("visibility GLES frame draw failed")?;Ok(submitted)
    }
    /// Original context current on the GL thread only. On loss drop (no GL Drop).
    pub fn destroy(&mut self){
        unsafe{
            if self.vaos.iter().any(|&v|v!=0){glDeleteVertexArrays(4,self.vaos.as_ptr());self.vaos=[0;4]}
            if self.vbos.iter().any(|&v|v!=0){glDeleteBuffers(4,self.vbos.as_ptr());self.vbos=[0;4]}
            if self.program!=0{glUseProgram(0);glDeleteProgram(self.program);self.program=0}
        }
        self.uploaded=[None;4];self.counts=[0;4];self.trusted_bounds=[false;4];
    }
}
