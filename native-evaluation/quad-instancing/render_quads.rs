// SPDX-License-Identifier: Apache-2.0
//! Experimental 4-chunk GLES 3.0 instancing renderer with packed quad descriptors.
//! No GL resources are shared between contexts, and Drop never issues GL calls.
use crate::mesh::palette;
use crate::quad_mesh::Quad;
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
/// Same 1,048,576 equivalent vertex budget: at most ~1.33MiB descriptor data.
const MAX_QUADS:usize=1_048_576/6;
const STRIDE:usize=8;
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
    fn glVertexAttribIPointer(index:GlUint,size:GlInt,kind:GlEnum,stride:GlSize,pointer:*const c_void);
    fn glVertexAttribDivisor(index:GlUint,divisor:GlUint);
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
    fn glDrawArraysInstanced(mode:GlEnum,first:GlInt,count:GlSize,instancecount:GlSize);
}

const VERTEX_SOURCE:&[u8]=br#"#version 300 es
layout(location=0) in highp uvec4 a_origin;
layout(location=1) in highp uvec2 a_extent;
uniform vec3 u_palette[42];
uniform mat4 u_view_projection;
out mediump vec3 v_color;
const int TRI[6] = int[6](0,1,2,0,2,3);
const ivec4 ORDER[6] = ivec4[6](
    ivec4(0,1,2,3),ivec4(3,2,1,0),ivec4(3,2,1,0),
    ivec4(0,1,2,3),ivec4(1,2,3,0),ivec4(0,3,2,1)
);
void main() {
    int code = int(a_origin.w);
    int face = code % 6;
    int corner = ORDER[face][TRI[gl_VertexID]];
    int u = (corner == 1 || corner == 2) ? int(a_extent.x) : 0;
    int v = (corner == 2 || corner == 3) ? int(a_extent.y) : 0;
    ivec3 p = ivec3(a_origin.xyz);
    int axis = face / 2;
    if (axis == 0) { p.y += u; p.z += v; }
    else if (axis == 1) { p.x += u; p.z += v; }
    else { p.x += u; p.y += v; }
    gl_Position = u_view_projection * vec4(vec3(p),1.0);
    v_color = u_palette[code];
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

pub struct QuadRenderer {
    program:GlUint,
    vaos:[GlUint;4],
    vbos:[GlUint;4],
    uniform:GlInt,
    width:i32,height:i32,max_width:i32,max_height:i32,
    uploaded:[Option<u64>;4],
    counts:[i32;4],
    _thread:std::marker::PhantomData<std::rc::Rc<()>>,
}
impl QuadRenderer {
    /// Requires current ES 3.x context and the same GL thread for the object lifetime.
    pub fn new()->Result<Self,&'static str>{
        if size_of::<Quad>()!=STRIDE || std::mem::offset_of!(Quad,data)!=0 {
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
           max_width:max[0].min(8192),max_height:max[1].min(8192),uploaded:[None;4],counts:[0;4],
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
                // Each attribute advances once per quad instance, never per vertex.
                // Both offsets and strides are multiples of their byte component size.
                glVertexAttribIPointer(0,4,UNSIGNED_BYTE,STRIDE as i32,ptr::null());
                glVertexAttribDivisor(0,1);
                glEnableVertexAttribArray(1);
                glVertexAttribIPointer(1,2,UNSIGNED_BYTE,STRIDE as i32,4usize as *const c_void);
                glVertexAttribDivisor(1,1);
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
    pub fn draw(&mut self,chunks:&[Vec<Quad>;4],revisions:&[u64;4],view_projection:&[f32;16])->Result<(),&'static str>{
        if self.program==0||self.vaos.contains(&0)||self.vbos.contains(&0){return Err("renderer destroyed")}
        if self.width==0||self.height==0{return Ok(())}
        if !view_projection.iter().all(|x|x.is_finite()){return Err("invalid view projection")}
        let mut total=0usize;
        for i in 0..4{
            let len=chunks[i].len();
            total=total.checked_add(len).ok_or("mesh vertex count overflow")?;
            if total>MAX_QUADS{return Err("oversized quad mesh")}
            if self.uploaded[i]==Some(revisions[i]) {
                if self.counts[i] as usize!=len{return Err("mesh changed without revision")}
            }else{
                for v in &chunks[i]{
                    if !v.valid(){return Err("invalid quad descriptor")}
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
            self.counts[i]=vertices.len() as i32;self.uploaded[i]=Some(revisions[i]);
        }
        unsafe{
            glViewport(0,0,self.width,self.height);
            glDisable(BLEND);glDisable(SCISSOR_TEST);glDisable(STENCIL_TEST);
            glEnable(DEPTH_TEST);glDepthFunc(LESS);glDepthMask(1);glColorMask(1,1,1,1);
            glEnable(CULL_FACE);glCullFace(BACK);glFrontFace(CCW);
            glClearColor(0.43,0.67,0.90,1.0);glClearDepthf(1.0);
            glClear(COLOR_BUFFER_BIT|DEPTH_BUFFER_BIT);
            glUseProgram(self.program);glUniformMatrix4fv(self.uniform,1,0,view_projection.as_ptr());
            for i in 0..4{
                if self.counts[i]==0{continue}
                glBindVertexArray(self.vaos[i]);glDrawArraysInstanced(TRIANGLES,0,6,self.counts[i]);
            }
            glBindVertexArray(0);
        }
        check_gl("packed GLES frame draw failed")
    }
    /// Original context current on the GL thread only. On loss drop (no GL Drop).
    pub fn destroy(&mut self){
        unsafe{
            if self.vaos.iter().any(|&v|v!=0){glDeleteVertexArrays(4,self.vaos.as_ptr());self.vaos=[0;4]}
            if self.vbos.iter().any(|&v|v!=0){glDeleteBuffers(4,self.vbos.as_ptr());self.vbos=[0;4]}
            if self.program!=0{glUseProgram(0);glDeleteProgram(self.program);self.program=0}
        }
        self.uploaded=[None;4];self.counts=[0;4];
    }
}
