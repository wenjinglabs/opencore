// SPDX-License-Identifier: Apache-2.0
// Exact original GLES3 helper/shader base; only per-section local offset added.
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
/// Absolute upper bound of 24MiB vertex data, before GL driver overhead.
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
    fn glVertexAttribIPointer(index:GlUint,size:GlInt,kind:GlEnum,stride:GlSize,pointer:*const c_void);
    fn glUniform3fv(location:GlInt,count:GlSize,value:*const f32);
    fn glUniformMatrix4fv(location:GlInt,count:GlSize,transpose:u8,value:*const f32);
    fn glUniform3f(location:GlInt,x:f32,y:f32,z:f32);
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
layout(location=0) in highp uvec4 a_vertex;
uniform highp vec3 u_face_colors[48];
uniform mat4 u_view_projection;
uniform vec3 u_section_offset;
out mediump vec3 v_color;
void main() {
    gl_Position = u_view_projection * vec4(vec3(a_vertex.xyz) + u_section_offset, 1.0);
    v_color = u_face_colors[int(a_vertex.w)];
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

