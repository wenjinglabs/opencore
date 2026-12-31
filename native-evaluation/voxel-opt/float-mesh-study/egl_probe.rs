// SPDX-License-Identifier: Apache-2.0
//! Actual software EGL float renderer exact-color differential, no mobile timing.
mod old {include!(env!("FLOAT_MESH_WORLD_SOURCE"));}
#[path="../native/world.rs"] mod world;
#[path="../native/render.rs"] mod render;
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
}
const W:i32=160;const H:i32=120;
fn frame()->Vec<u8>{
    let mut data=vec![0u8;(W*H*4)as usize];
    unsafe{glReadPixels(0,0,W,H,0x1908,0x1401,data.as_mut_ptr().cast())};
    assert_eq!(unsafe{glGetError()},0);data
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
            let s=glGetString(key);assert!(!s.is_null());println!("{name}: {}",std::ffi::CStr::from_ptr(s).to_string_lossy());
        }

        let mut a=Renderer::new().unwrap();let mut b=Renderer::new().unwrap();
        a.resize(W,H);b.resize(W,H);
        let mut source=old::World::new(0x45a977c1);
        let mut v0=Vec::new();let mut v1=Vec::new();let mut frames=0;
        let views=[
            [1./16.,0.,0.,0.,0.,0.,-1./32.,0.,0.,-1./16.,0.,0.,-1.,1.,0.,1.],
            [0.,0.,1./32.,0.,0.,1./12.,0.,0.,1./16.,0.,0.,0.,-1.,-1.,0.,1.],
            [-1./16.,0.,0.,0.,0.,1./12.,0.,0.,0.,0.,-1./32.,0.,1.,-1.,0.,1.],
        ];
        for stage in 0..8u64{
            if stage==1{source.set(15,12,16,5);}
            if stage==2{source.set(16,12,16,6);}
            if stage==3{source.set(15,12,16,0);}
            if stage==4{source.set(0,0,0,0);}
            if stage==5{for y in 0..old::HEIGHT{for z in 0..old::DEPTH{for x in 0..old::WIDTH{source.set(x,y,z,if(x+y+z)%2==0{1+((x+y+z)%6)as u8}else{0});}}}}
            if stage==6{for y in 0..old::HEIGHT{for z in 0..old::DEPTH{for x in 0..old::WIDTH{source.set(x,y,z,0);}}}}
            if stage==7{source.set(0,0,0,3);}
            let target=world::World::load(&source.save()).unwrap();
            source.mesh(&mut v0);target.mesh(&mut v1);
            let vertices:Vec<world::Vertex>=v0.iter().map(|v|world::Vertex{position:v.position,color:v.color}).collect();
            assert_eq!(vertices,v1);
            for matrix in views{
                a.draw(&vertices,stage+1,&matrix).unwrap();let rgba=frame();
                b.draw(&v1,stage+1,&matrix).unwrap();let other=frame();
                assert_eq!(rgba,other,"stage {stage} frame {frames}");
                if stage!=6&&stage!=7{assert!(rgba.chunks_exact(4).any(|p| p[..3]!=[110,171,230]),"inert frame");}
                frames+=1;
            }
        }
        println!("PASS {frames} actual software EGL frames, {} exact RGBA pixels",frames*W*H);
        a.destroy();b.destroy();
        assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
        assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    }
}
