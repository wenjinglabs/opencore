// SPDX-License-Identifier: Apache-2.0
// Host-only caller-owned explicit pbuffer/context lifecycle, exact EGL config.
unsafe extern "C"{fn eglGetConfigAttrib(d:E,cfg:E,a:i32,v:*mut i32)->u32;fn eglGetError()->i32;fn eglQuerySurface(d:E,s:E,a:i32,v:*mut i32)->u32;}
#[derive(Clone,Copy)]struct Want{r:i32,g:i32,b:i32,a:i32,depth:i32,stencil:i32,sample_buffers:i32,samples:i32}
const RGBA8:Want=Want{r:8,g:8,b:8,a:8,depth:0,stencil:0,sample_buffers:0,samples:0};
struct Pbuffer{d:E,c:E,s:E,cfg:E}
fn egl_check(){assert_eq!(unsafe{eglGetError()},0x3000)}
impl Pbuffer{
 fn new(sz:Surface,w:Want)->Option<Self>{unsafe{let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);let attr=[0x3033,1,0x3040,0x40,0x3024,w.r,0x3023,w.g,0x3022,w.b,0x3021,w.a,0x3025,w.depth,0x3026,w.stencil,0x3032,w.sample_buffers,0x3031,w.samples,0x3038];let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),ptr::null_mut(),0,&mut n),0);assert!((0..=1024).contains(&n));let mut all=vec![ptr::null_mut();n as usize];assert_ne!(eglChooseConfig(d,attr.as_ptr(),all.as_mut_ptr(),n,&mut n),0);
  let cfg=all.into_iter().find(|&cfg|{[(0x3024,w.r),(0x3023,w.g),(0x3022,w.b),(0x3021,w.a),(0x3025,w.depth),(0x3026,w.stencil),(0x3032,w.sample_buffers),(0x3031,w.samples),(0x303f,0x308e)].into_iter().all(|(k,w)|{let mut v=0;eglGetConfigAttrib(d,cfg,k,&mut v)!=0&&v==w})});let Some(cfg)=cfg else{eglTerminate(d);return None};let s=eglCreatePbufferSurface(d,cfg,[0x3057,sz.width,0x3056,sz.height,0x3038].as_ptr());assert!(!s.is_null());let c=eglCreateContext(d,cfg,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!c.is_null());assert_ne!(eglMakeCurrent(d,s,s,c),0);egl_check();let gl=glGetString(0x1f01);assert!(!gl.is_null());eprintln!("GL_RENDERER,{}",std::ffi::CStr::from_ptr(gl.cast()).to_string_lossy());Some(Self{d,c,s,cfg})}}
 fn make(&self,draw:E,read:E,c:E){unsafe{assert_ne!(eglMakeCurrent(self.d,draw,read,c),0)}egl_check()}
 fn restore(&self){self.make(self.s,self.s,self.c)}
 fn surface(&self,s:Surface)->E{let p=unsafe{eglCreatePbufferSurface(self.d,self.cfg,[0x3057,s.width,0x3056,s.height,0x3038].as_ptr())};assert!(!p.is_null());egl_check();p}
 fn destroy_surface(&self,s:E){assert_ne!(unsafe{eglDestroySurface(self.d,s)},0);egl_check();}
 fn other_context(&self)->E{let p=unsafe{eglCreateContext(self.d,self.cfg,ptr::null_mut(),[0x3098,3,0x3038].as_ptr())};assert!(!p.is_null());egl_check();p}
 fn destroy_context(&self,c:E){assert_ne!(unsafe{eglDestroyContext(self.d,c)},0);egl_check();}
 fn destroy(self){unsafe{assert_ne!(eglMakeCurrent(self.d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(self.d,self.c),0);assert_ne!(eglDestroySurface(self.d,self.s),0);assert_ne!(eglTerminate(self.d),0);}egl_check();}
}
