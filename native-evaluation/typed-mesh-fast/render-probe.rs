// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
#[path="../voxel-opt/native/render.rs"]mod render;
use render::Renderer;
use fixtures::{Temp,fill,materials};
use world::Vertex;
use std::path::Path;
include!("../unified-slot-game/egl_helpers.rs");
fn same(fb:&Offscreen,a:&mut Renderer,b:&mut Renderer,av:&[Vertex],bv:&[Vertex],rev:u64,m:&[f32;16],label:&str)->Pixels{
    fb.begin();a.draw(av,rev,m).unwrap();let pa=fb.snapshot();
    fb.begin();b.draw(bv,rev,m).unwrap();let pb=fb.snapshot();
    assert_eq!(pa.color,pb.color,"color {label}");
    assert_eq!(pa.depth,pb.depth,"quantized depth {label}");pa
}
fn main(){unsafe{
    let root=std::env::args().nth(1).unwrap();let root=Path::new(&root);
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);
    assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
    assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    let g=glGetString(0x1f01);assert!(!g.is_null());println!("GL_RENDERER,{}",std::ffi::CStr::from_ptr(g.cast()).to_string_lossy());
    let fb=Offscreen::new();let mut a=Renderer::new().unwrap();let mut b=Renderer::new().unwrap();a.resize(W,H);b.resize(W,H);
    let top=[1./16.,0.,0.,0.,0.,0.,-1./32.,0.,0.,-1./16.,0.,0.,-1.,1.,0.,1.];
    let side=[1./16.,0.,0.,0.,0.,1./12.,0.,0.,0.,0.,-1./32.,0.,-1.,-1.,0.,1.];
    let mut rev=0u64;let mut frames=0;let mut av=Vec::new();let mut bv=Vec::new();
    for seed in [1,83]{
        for case in ["terrain","empty","solid","checker","sparse","dense","mixed","boundary"]{
            let temp=Temp::new(root);let mut active=temp.active(seed);fill(&mut active,case,seed);
            active.mesh_reference(&mut av).unwrap();active.mesh(&mut bv).unwrap();
            rev+=1;
            for (i,m) in [top,side,active.game.view_projection(W as f32/H as f32)].into_iter().enumerate(){
                let p=same(&fb,&mut a,&mut b,&av,&bv,rev,&m,case);
                if case=="empty"{assert!(p.depth.chunks_exact(4).all(|d|d==[255;4]));}
                else if i<2{assert!(p.depth.chunks_exact(4).any(|d|d!=[255;4]),"nontrivial view {case}");}
                frames+=1;
            }
            // Edit a visible top-boundary/material cell. Both renderer upload
            // caches see new revision, then repeated camera still exact.
            let ids=materials(&active);let old=active.game.world.get(15,23,15).unwrap();
            active.game.world.edit(15,23,15,if old==ids[7]{ids[0]}else{ids[7]}).unwrap();
            active.mesh_reference(&mut av).unwrap();active.mesh(&mut bv).unwrap();rev+=1;
            let _=same(&fb,&mut a,&mut b,&av,&bv,rev,&top,"after edit");frames+=1;
            let _=same(&fb,&mut a,&mut b,&av,&bv,rev,&side,"stable edited");frames+=1;
        }
    }
    a.destroy();b.destroy();fb.destroy();
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS actual typed GLES3 {frames} frame comparisons, {} pixels RGBA8 and quantized depth24 bit-identical",frames*W*H);
}}
