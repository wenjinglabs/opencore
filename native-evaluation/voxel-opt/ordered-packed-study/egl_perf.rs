// SPDX-License-Identifier: Apache-2.0
// Host-only EGL pbuffer correctness smoke; no physical GPU/FPS claim.
#[path="../native/render.rs"] mod render;
#[path="../native/render_packed.rs"] mod render_packed;
#[path="../native/mesh.rs"] mod mesh;
#[path="../native/world.rs"] mod world;
#[path="../native/game.rs"] mod game;
mod ordered;
use std::{ffi::c_void,ptr};
use render::Renderer;
use world::{Vertex,World};
use render_packed::PackedRenderer;
type E=*mut c_void;
unsafe extern "C" {
    fn eglGetDisplay(native:E)->E;
    fn eglInitialize(display:E,major:*mut i32,minor:*mut i32)->u32;
    fn eglBindAPI(api:u32)->u32;
    fn eglChooseConfig(display:E,attrib:*const i32,configs:*mut E,config_size:i32,num:*mut i32)->u32;
    fn eglGetConfigAttrib(display:E,config:E,attribute:i32,value:*mut i32)->u32;
    fn eglCreatePbufferSurface(display:E,config:E,attrib:*const i32)->E;
    fn eglCreateContext(display:E,config:E,share:E,attrib:*const i32)->E;
    fn eglMakeCurrent(display:E,draw:E,read:E,context:E)->u32;
    fn eglDestroySurface(display:E,surface:E)->u32;
    fn eglDestroyContext(display:E,context:E)->u32;
    fn eglTerminate(display:E)->u32;
    fn glGetString(name:u32)->*const i8;
    fn glReadPixels(x:i32,y:i32,width:i32,height:i32,format:u32,kind:u32,pixels:*mut c_void);
    fn glGetError()->u32;
    fn glFinish();
}
const W:i32=160;const H:i32=120;
const SKY:[u8;3]=[110,171,230];
fn frame()->Vec<u8>{
    let mut data=vec![0u8;(W*H*4)as usize];
    unsafe{glReadPixels(0,0,W,H,0x1908,0x1401,data.as_mut_ptr().cast())};
    assert_eq!(unsafe{glGetError()},0);data
}

use std::time::Instant;
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,ts:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn matrix(i:usize)->[f32;16]{
 let shift=(i%7)as f32*0.01;[1./16.,0.,0.,0.,0.,0.,-1./32.,0.,0.,-1./16.,0.,0.,-1.+shift,1.,0.,1.]
}
fn scene(checker:bool)->World{
 let mut w=World::new(0x45a977c1);
 if checker {for y in 0..world::HEIGHT{for z in 0..world::DEPTH{for x in 0..world::WIDTH{
 w.set(x,y,z,if(x+y+z)%2==0{1+((x+y+z)%6)as u8}else{0});}}}}
 w
}
fn edit(w:&mut World,i:usize){let(x,z)=((i*7%29+1)as i32,(i*11%29+1)as i32);let old=w.get(x,18,z);assert!(w.set(x,18,z,if old==0{3}else{0}));}
fn a(r:&mut Renderer,checker:bool,work:bool,n:usize,rev:u64)->((u128,u128),Vec<u8>,Vec<u8>,usize){
 let mut w=scene(checker);let mut v=Vec::new();w.mesh(&mut v);r.draw(&v,rev,&matrix(0)).unwrap();unsafe{glFinish()}
 let c=cpu();let t=Instant::now();for i in 0..n{if work{edit(&mut w,i);w.mesh(&mut v);}
 r.draw(&v,rev+if work{(i+1)as u64}else{0},&matrix(i)).unwrap();unsafe{glFinish()}}
 let time=(t.elapsed().as_nanos(),cpu()-c);(time,w.save(),frame(),v.capacity()*24)
}
fn b(r:&mut PackedRenderer,checker:bool,work:bool,n:usize,rev:u64)->((u128,u128),Vec<u8>,Vec<u8>,usize){
 let mut w=scene(checker);let mut v=std::array::from_fn(|_|Vec::new());ordered::build(&w,&mut v[0]);r.draw(&v,&[rev;4],&matrix(0)).unwrap();unsafe{glFinish()}
 let c=cpu();let t=Instant::now();for i in 0..n{if work{edit(&mut w,i);ordered::build(&w,&mut v[0]);}
 r.draw(&v,&[rev+if work{(i+1)as u64}else{0},rev,rev,rev],&matrix(i)).unwrap();unsafe{glFinish()}}
 let time=(t.elapsed().as_nanos(),cpu()-c);(time,w.save(),frame(),v[0].capacity()*4)
}
fn main(){
    unsafe{
        let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());
        let(mut major,mut minor)=(0,0);assert_ne!(eglInitialize(d,&mut major,&mut minor),0);
        assert_ne!(eglBindAPI(0x30a0),0);
        let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,24,0x3038];
        let mut config=ptr::null_mut();let mut count=0;
        assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut count),0);assert_eq!(count,1);
        let mut depth=0;assert_ne!(eglGetConfigAttrib(d,config,0x3025,&mut depth),0);assert!(depth>=24);
        let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
        let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
        assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
        for (name,key) in [("GL_RENDERER",0x1f01),("GL_VERSION",0x1f02)] {
            let s=glGetString(key);assert!(!s.is_null());eprintln!("{name}: {}",std::ffi::CStr::from_ptr(s).to_string_lossy());
        }

 let mut ra=Renderer::new().unwrap();ra.resize(W,H);
 let mut rb=PackedRenderer::new().unwrap();rb.resize(W,H);
 println!("scene,work,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,frames,a_capacity_bytes,b_capacity_bytes");
 let mut rev=1000u64;
 for checker in [false,true]{for work in [false,true]{
   let n=if checker{8}else{30};
   for pair in 0..12{rev+=100;let(x,y)=if pair%2==0{let x=a(&mut ra,checker,work,n,rev);let y=b(&mut rb,checker,work,n,rev);(x,y)}
      else{let y=b(&mut rb,checker,work,n,rev);let x=a(&mut ra,checker,work,n,rev);(x,y)};
      assert_eq!(x.1,y.1);assert_eq!(x.2,y.2);
      println!("{},{},{pair},{},{},{},{},{},{n},{},{}",if checker{"checker"}else{"terrain"},if work{"edit"}else{"steady"},
       if pair%2==0{"AB"}else{"BA"},x.0.0,y.0.0,x.0.1,y.0.1,x.3,y.3);
   }
 }}
 ra.destroy();rb.destroy();
        assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
        assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
 }
}
