#![allow(dead_code)]
include!("modules.rs");
#[path="../voxel-opt/native/render.rs"]mod render;
use render::Renderer;
use world::Vertex;
use fixtures::*;
include!("../unified-slot-game/egl_helpers.rs");
fn same(fb:&Offscreen,a:&mut Renderer,b:&mut Renderer,av:&[Vertex],bv:&[Vertex],rev:u64,m:&[f32;16],label:&str)->Pixels{
    fb.begin();a.draw(av,rev,m).unwrap();let pa=fb.snapshot();
    fb.begin();b.draw(bv,rev,m).unwrap();let pb=fb.snapshot();
    assert_eq!(pa.color,pb.color,"color {label}");assert_eq!(pa.depth,pb.depth,"depth {label}");pa
}
fn main(){unsafe{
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
    let mut rev=0;let mut frames=0;let mut av=Vec::new();let mut bv=Vec::new();let mut amber_px=0;let mut slate_px=0;
    for seed in [1,83]{
        for kind in ["terrain","finite_placed","empty","solid","checker","sparse","dense","mixed","boundary"]{
            let mut w=finite_world(seed);fill(&mut w,kind,seed);let t=candidate::FaceTable::<9>::new(&w).unwrap().unwrap();
            let initial=w.save().unwrap();
            typed_runtime::mesh_world_reference(&w,&mut av).unwrap();assert!(t.build(&w,&mut bv).unwrap());exact(&av,&bv);rev+=1;
            let selected=mats(&w)[7];
            let game=game::Game::from_play_world(w,selected);
            let view=game.view_projection(W as f32/H as f32);let mut w=game.world;
            for(i,m)in [top,side,view].into_iter().enumerate(){
                let p=same(&fb,&mut a,&mut b,&av,&bv,rev,&m,kind);
                if kind=="empty"{assert!(p.depth.chunks_exact(4).all(|d|d==[255;4]));}
                else if i<2{assert!(p.depth.chunks_exact(4).any(|d|d!=[255;4]),"nontrivial view {kind}");}
                if kind=="finite_placed"&&i==0{
                    let count=|rgb:[i32;3]|p.color.chunks_exact(4).filter(|v|(0..3).all(|c|(i32::from(v[c])-rgb[c]).abs()<=2)).count();
                    amber_px+=count([230,141,47]);slate_px+=count([73,91,109]);
                }
                frames+=1;
            }
            assert_eq!(w.save().unwrap(),initial);
            let ids=mats(&w);let old=w.get(15,23,15).unwrap();
            w.edit(15,23,15,if old==ids[8]{ids[7]}else{ids[8]}).unwrap();
            typed_runtime::mesh_world_reference(&w,&mut av).unwrap();assert!(t.build(&w,&mut bv).unwrap());exact(&av,&bv);rev+=1;
            let _=same(&fb,&mut a,&mut b,&av,&bv,rev,&top,"after slate/amber edit");frames+=1;
            let _=same(&fb,&mut a,&mut b,&av,&bv,rev,&side,"stable after edit");frames+=1;
        }
    }
    assert!(amber_px>0&&slate_px>0,"distinct actual approved material pixels seen");
    a.destroy();b.destroy();fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS actual finite GLES3 {frames} frame comparisons, {} pixels RGBA8/depth24 bit-identical, amber pixels {amber_px}, slate pixels {slate_px}",frames*W*H);
}}
