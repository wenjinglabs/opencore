// SPDX-License-Identifier: Apache-2.0
#[path="../native-world-slots/slots.rs"]mod slots;
pub use slots::legacy as world;
#[path="../voxel-opt/native/render.rs"]mod render;
mod session;mod controller;
use session::{Session,ActiveMesh};
use slots::{WorldSlots,Catalog,Approval};
use world::{World,WIDTH,HEIGHT,DEPTH};
use render::Renderer;
include!("egl_helpers.rs");
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
const APPROVED:[Approval<'static>;1]=[Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[230,141,47]}];
fn make_session(bytes:&[u8])->Session{
    let pack=slots::manifest::assemble(&[DEMO]).unwrap();let catalog=Catalog::new(&pack,&APPROVED).unwrap();
    Session::new(WorldSlots::from_legacy(bytes,catalog).unwrap()).unwrap()
}
fn flat()->World{
    let mut w=World::new(9);for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w.set(x,y,z,if y==0{1}else{0});}}}
    assert!(w.set(16,2,13,3));w
}
fn compare(a:&Pixels,b:&Pixels,label:&str){
    assert_eq!(a.color,b.color,"color {label}");assert_eq!(a.depth,b.depth,"quantized depth {label}");
}
fn draw(fb:&Offscreen,r:&mut Renderer,m:&mut ActiveMesh,s:&Session)->Pixels{
    m.update(s).unwrap();fb.begin();r.draw(m.vertices(),m.generation(),&s.controller.view_projection(W as f32/H as f32)).unwrap();fb.snapshot()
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
    let fb=Offscreen::new();let mut r=Renderer::new().unwrap();r.resize(W,H);
    let mut original=Renderer::new().unwrap();original.resize(W,H);
    let mut m=ActiveMesh::new();let mut frames=0;
    for seed in [1,7,101]{
        let legacy=World::new(seed);
        let bytes=legacy.save();let mut s=make_session(&bytes);s.migrate(1).unwrap();
        let mut vertices=Vec::new();legacy.mesh(&mut vertices);
        for (yaw,pitch) in [(0.,-0.24),(1.2,-0.6),(2.3,0.3),(-1.1,-1.0)]{
            s.switch(0).unwrap();s.controller.yaw=yaw;s.controller.pitch=pitch;m.invalidate();
            let a=draw(&fb,&mut r,&mut m,&s);
            fb.begin();original.draw(&vertices,seed as u64,&s.controller.view_projection(W as f32/H as f32)).unwrap();let reference=fb.snapshot();
            compare(&a,&reference,"legacy original mesh");
            s.switch(1).unwrap();s.controller.yaw=yaw;s.controller.pitch=pitch;
            let typed=draw(&fb,&mut r,&mut m,&s);compare(&typed,&reference,"typed migrated geometry");
            assert!(typed.depth.chunks_exact(4).any(|p|p!=[255;4]));
            frames+=2;
        }
    }
    // Actual custom block selected through original native package + explicit
    // material policy. Pixel at reticle proves original shaded RGB is used.
    let bytes=flat().save();let mut s=make_session(&bytes);s.migrate(1).unwrap();s.switch(1).unwrap();s.controller.pitch=0.;m.invalidate();
    let before=draw(&fb,&mut r,&mut m,&s);
    let pack=slots::manifest::assemble(&[DEMO]).unwrap();
    s.select_item(&pack,pack.item_by_name("native_demo:amber_tile").unwrap()).unwrap();
    assert!(!m.update(&s).unwrap(),"selection alone unchanged mesh");
    assert!(s.step(0.,0.,0.,0.,0.,2).unwrap());
    let after=draw(&fb,&mut r,&mut m,&s);
    let center=((H/2*W+W/2)*4)as usize;
    let want=[(230f32*0.72).round()as u8,(141f32*0.72).round()as u8,(47f32*0.72).round()as u8];
    assert!(after.color[center..center+3].iter().zip(want).all(|(&v,n)|v.abs_diff(n)<=1),"{:?} vs {want:?}",&after.color[center..center+4]);
    assert_ne!(before.color,after.color);assert_ne!(before.depth,after.depth);
    let saved=s.export(1).unwrap();let mut restored=make_session(&bytes);restored.import(1,&saved).unwrap();restored.switch(1).unwrap();restored.controller.pitch=0.;
    let reload=draw(&fb,&mut r,&mut m,&restored);compare(&reload,&after,"typed VXS2 restore exact custom color/depth");
    assert!(s.step(0.,0.,0.,0.,0.,3).unwrap());m.invalidate();
    let removed=draw(&fb,&mut r,&mut m,&s);compare(&removed,&before,"remove restored exact original face");
    assert_eq!(s.export(0).unwrap(),bytes);frames+=4;
    r.destroy();original.destroy();fb.destroy();
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS shared existing GLES3 renderer {frames} checked frames, {} pixels RGBA8+quantized depth, custom center RGB {:?} exact original shading and restore",frames*W*H,want);
}}
