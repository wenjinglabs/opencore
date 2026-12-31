// SPDX-License-Identifier: Apache-2.0
//! Actual software EGL complete rebuild+draw+finish host timing (not phone).
mod old {include!(env!("FLOAT_MESH_WORLD_SOURCE"));}
#[path="../native/world.rs"] mod world;
#[path="../native/render.rs"] mod render;
// Identical production renderer compiled for original Vertex layout.
mod render_old { use crate::old as world; include!(env!("FLOAT_MESH_RENDER_SOURCE")); }
use std::{ffi::c_void,ptr};
use render::Renderer;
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
fn frame()->Vec<u8>{
    let mut data=vec![0u8;(W*H*4)as usize];
    unsafe{glReadPixels(0,0,W,H,0x1908,0x1401,data.as_mut_ptr().cast())};
    assert_eq!(unsafe{glGetError()},0);data
}

use std::time::Instant;
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,ts:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
const FRAMES:usize=40;
fn matrix(i:usize)->[f32;16]{
    let shift=(i%7)as f32*0.01;
    [1./16.,0.,0.,0.,0.,0.,-1./32.,0.,0.,-1./16.,0.,0.,-1.+shift,1.,0.,1.]
}
fn edit(i:usize)->(i32,i32,i32,u8){
    let x=(i*7%29+1)as i32;let z=(i*11%29+1)as i32;
    (x,18,z,if i%2==0{3}else{5})
}
fn time_a(r:&mut render_old::Renderer,work:bool,rev:u64)->((u128,u128),Vec<u8>,Vec<u8>){
    let mut w=old::World::new(0x45a977c1);let mut v=Vec::new();w.mesh(&mut v);
    r.draw(&v,rev,&matrix(0)).unwrap();unsafe{glFinish()}
    let c=cpu();let start=Instant::now();
    for i in 0..FRAMES {
        if work{let (x,y,z,id)=edit(i);assert!(w.set(x,y,z,id));w.mesh(&mut v);}
        r.draw(&v,rev+if work{(i+1)as u64}else{0},&matrix(i)).unwrap();
        unsafe{glFinish()}
    }
    let t=(start.elapsed().as_nanos(),cpu()-c);
    (t,w.save(),frame())
}
fn time_b(r:&mut Renderer,work:bool,rev:u64)->((u128,u128),Vec<u8>,Vec<u8>){
    let mut w=world::World::new(0x45a977c1);let mut v=Vec::new();w.mesh(&mut v);
    r.draw(&v,rev,&matrix(0)).unwrap();unsafe{glFinish()}
    let c=cpu();let start=Instant::now();
    for i in 0..FRAMES {
        if work{let (x,y,z,id)=edit(i);assert!(w.set(x,y,z,id));w.mesh(&mut v);}
        r.draw(&v,rev+if work{(i+1)as u64}else{0},&matrix(i)).unwrap();
        unsafe{glFinish()}
    }
    let t=(start.elapsed().as_nanos(),cpu()-c);
    (t,w.save(),frame())
}
fn main(){
    unsafe{
        let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());
        let(mut a,mut b)=(0,0);assert_ne!(eglInitialize(d,&mut a,&mut b),0);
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


        let mut a=render_old::Renderer::new().unwrap();let mut b=Renderer::new().unwrap();
        a.resize(W,H);b.resize(W,H);
        println!("workload,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,frames");
        let mut rev=1000;
        for work in [false,true] {
            for pair in 0..12 {
                rev+=FRAMES as u64+100;
                let (x,y)=if pair%2==0{let x=time_a(&mut a,work,rev);let y=time_b(&mut b,work,rev);(x,y)}
                    else {let y=time_b(&mut b,work,rev);let x=time_a(&mut a,work,rev);(x,y)};
                assert_eq!(x.1,y.1);assert_eq!(x.2,y.2);
                println!("{},{pair},{},{},{},{},{},{FRAMES}",if work{"edit-rebuild-draw-finish"}else{"steady-draw-finish"},
                    if pair%2==0{"AB"}else{"BA"},x.0.0,y.0.0,x.0.1,y.0.1);
            }
        }
        a.destroy();b.destroy();
        assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
        assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    }
}
