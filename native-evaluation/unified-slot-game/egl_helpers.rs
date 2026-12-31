// SPDX-License-Identifier: Apache-2.0
// Existing OpenCore host-only EGL color/quantized-depth readback helpers.
use std::{ffi::c_void,ptr};
type E=*mut c_void;
const W:i32=160;const H:i32=120;const TEX:u32=0x0de1;const FB:u32=0x8d40;
unsafe extern "C" {
    fn eglGetDisplay(native:E)->E;
    fn eglInitialize(display:E,major:*mut i32,minor:*mut i32)->u32;
    fn eglBindAPI(api:u32)->u32;
    fn eglChooseConfig(display:E,attrib:*const i32,configs:*mut E,config_size:i32,num:*mut i32)->u32;
    fn eglCreatePbufferSurface(display:E,config:E,attrib:*const i32)->E;
    fn eglCreateContext(display:E,config:E,share:E,attrib:*const i32)->E;
    fn eglMakeCurrent(display:E,draw:E,read:E,context:E)->u32;
    fn eglDestroySurface(display:E,surface:E)->u32;
    fn eglDestroyContext(display:E,context:E)->u32;
    fn eglTerminate(display:E)->u32;
    fn glGetString(name:u32)->*const i8;
    fn glReadPixels(x:i32,y:i32,width:i32,height:i32,format:u32,kind:u32,pixels:*mut c_void);
    fn glGetError()->u32;
    fn glGenTextures(n:i32,names:*mut u32);
    fn glBindTexture(target:u32,tex:u32);
    fn glTexStorage2D(target:u32,levels:i32,format:u32,w:i32,h:i32);
    fn glTexParameteri(target:u32,pname:u32,param:i32);
    fn glDeleteTextures(n:i32,names:*const u32);
    fn glGenFramebuffers(n:i32,names:*mut u32);
    fn glBindFramebuffer(target:u32,fb:u32);
    fn glFramebufferTexture2D(target:u32,attachment:u32,textarget:u32,texture:u32,level:i32);
    fn glCheckFramebufferStatus(target:u32)->u32;
    fn glDeleteFramebuffers(n:i32,names:*const u32);
    fn glCreateShader(kind:u32)->u32;
    fn glShaderSource(shader:u32,count:i32,src:*const *const i8,len:*const i32);
    fn glCompileShader(shader:u32);
    fn glGetShaderiv(shader:u32,pname:u32,value:*mut i32);
    fn glGetShaderInfoLog(shader:u32,cap:i32,len:*mut i32,log:*mut i8);
    fn glDeleteShader(shader:u32);
    fn glCreateProgram()->u32;
    fn glAttachShader(program:u32,shader:u32);
    fn glLinkProgram(program:u32);
    fn glGetProgramiv(program:u32,pname:u32,value:*mut i32);
    fn glDeleteProgram(program:u32);
    fn glUseProgram(program:u32);
    fn glGetUniformLocation(program:u32,name:*const i8)->i32;
    fn glUniform1i(location:i32,value:i32);
    fn glGenVertexArrays(n:i32,vaos:*mut u32);
    fn glBindVertexArray(vao:u32);
    fn glDeleteVertexArrays(n:i32,vaos:*const u32);
    fn glDisable(cap:u32);
    fn glDrawArrays(mode:u32,first:i32,count:i32);
    fn glViewport(x:i32,y:i32,w:i32,h:i32);
    fn glActiveTexture(unit:u32);
    fn glFinish();
}
fn check(stage:&str){assert_eq!(unsafe{glGetError()},0,"GL error {stage}")}
fn shader(kind:u32,src:&str)->u32{unsafe{
    let sh=glCreateShader(kind);assert_ne!(sh,0);
    let p=src.as_ptr().cast();let n=src.len() as i32;
    glShaderSource(sh,1,&p,&n);glCompileShader(sh);
    let mut status=0;glGetShaderiv(sh,0x8b81,&mut status);
    if status!=1 {
        let mut b=[0u8;2048];let mut n=0;
        glGetShaderInfoLog(sh,2048,&mut n,b.as_mut_ptr().cast());
        panic!("depth shader: {}",String::from_utf8_lossy(&b[..n.clamp(0,2048)as usize]));
    }
    sh
}}
const DEPTH_VS:&str=r#"#version 300 es
void main() {
    vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position=vec4(p*2.0-1.0,0.0,1.0);
}
"#;
const DEPTH_FS:&str=r#"#version 300 es
precision highp float;
precision highp int;
uniform highp sampler2D u_depth;
layout(location=0) out highp uvec4 out_bits;
void main() {
    float d=texelFetch(u_depth,ivec2(gl_FragCoord.xy),0).r;
    uint q=min(uint(clamp(d,0.0,1.0)*16777215.0+0.5),16777215u);
    out_bits=uvec4(q&255u,(q>>8u)&255u,(q>>16u)&255u,255u);
}
"#;
struct Offscreen{scene:u32,capture:u32,tex:[u32;3],program:u32,vao:u32,uniform:i32}
struct Pixels{color:Vec<u8>,depth:Vec<u8>}
impl Offscreen{
    fn new()->Self{unsafe{
        let mut tex=[0;3];glGenTextures(3,tex.as_mut_ptr());
        for (&t,format) in tex.iter().zip([0x8058,0x81a6,0x8d7c]){ // RGBA8, D24, RGBA8UI
            glBindTexture(TEX,t);glTexStorage2D(TEX,1,format,W,H);
            glTexParameteri(TEX,0x2801,0x2600);glTexParameteri(TEX,0x2800,0x2600);
            glTexParameteri(TEX,0x2802,0x812f);glTexParameteri(TEX,0x2803,0x812f);
        }
        glBindTexture(TEX,tex[1]);glTexParameteri(TEX,0x884c,0); // compare mode NONE
        let mut fbs=[0;2];glGenFramebuffers(2,fbs.as_mut_ptr());
        glBindFramebuffer(FB,fbs[0]);glFramebufferTexture2D(FB,0x8ce0,TEX,tex[0],0);
        glFramebufferTexture2D(FB,0x8d00,TEX,tex[1],0);
        assert_eq!(glCheckFramebufferStatus(FB),0x8cd5);
        glBindFramebuffer(FB,fbs[1]);glFramebufferTexture2D(FB,0x8ce0,TEX,tex[2],0);
        assert_eq!(glCheckFramebufferStatus(FB),0x8cd5);
        let (vs,fs)=(shader(0x8b31,DEPTH_VS),shader(0x8b30,DEPTH_FS));
        let p=glCreateProgram();glAttachShader(p,vs);glAttachShader(p,fs);glLinkProgram(p);
        let mut status=0;glGetProgramiv(p,0x8b82,&mut status);assert_eq!(status,1);
        glDeleteShader(vs);glDeleteShader(fs);let uniform=glGetUniformLocation(p,b"u_depth\0".as_ptr().cast());assert!(uniform>=0);
        let mut vao=0;glGenVertexArrays(1,&mut vao);assert_ne!(vao,0);check("offscreen init");
        Self{scene:fbs[0],capture:fbs[1],tex,program:p,vao,uniform}
    }}
    fn begin(&self){unsafe{glBindFramebuffer(FB,self.scene);glDisable(0x0bd0);}}
    fn snapshot(&self)->Pixels{unsafe{
        let mut color=vec![0;(W*H*4)as usize];let mut depth=vec![0;(W*H*4)as usize];
        glReadPixels(0,0,W,H,0x1908,0x1401,color.as_mut_ptr().cast());
        glBindFramebuffer(FB,self.capture);glViewport(0,0,W,H);
        glDisable(0x0b71);glDisable(0x0b44);glDisable(0x0be2);glDisable(0x0bd0);
        glUseProgram(self.program);glUniform1i(self.uniform,0);glActiveTexture(0x84c0);glBindTexture(TEX,self.tex[1]);
        glBindVertexArray(self.vao);glDrawArrays(4,0,3);glBindVertexArray(0);
        glReadPixels(0,0,W,H,0x8d99,0x1401,depth.as_mut_ptr().cast());check("color and depth snapshot");
        Pixels{color,depth}
    }}
    fn destroy(&self){unsafe{
        glBindFramebuffer(FB,0);glDeleteFramebuffers(2,[self.scene,self.capture].as_ptr());
        glDeleteTextures(3,self.tex.as_ptr());glDeleteVertexArrays(1,&self.vao);glUseProgram(0);glDeleteProgram(self.program);
    }}
}
