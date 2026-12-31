// SPDX-License-Identifier: Apache-2.0
// Host-only EGL pbuffer correctness smoke; no physical GPU/FPS claim.
#[path="../native/render.rs"] mod render;
#[path="../native/world.rs"] mod world;
#[path="../native/game.rs"] mod game;
use std::{ffi::c_void,ptr};
use render::Renderer;
use world::Vertex;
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
const IDENTITY:[f32;16]=[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.];
fn triangle(z:f32,color:[f32;3])->[Vertex;3]{
    [[-0.8,-0.8,z],[0.8,-0.8,z],[0.,0.8,z]].map(|position|Vertex{position,color})
}
fn pixel(x:i32,y:i32)->[u8;4]{
    let mut p=[0u8;4];unsafe{glReadPixels(x,y,1,1,0x1908,0x1401,p.as_mut_ptr().cast())};assert_eq!(unsafe{glGetError()},0);p
}
fn near(p:[u8;4],expected:[u8;4]){
    assert!(p.into_iter().zip(expected).all(|(v,e)|v.abs_diff(e)<=2),"{p:?} != {expected:?}")
}
fn main(){
    unsafe{
        let d=eglGetDisplay(ptr::null_mut()); assert!(!d.is_null());
        let(mut a,mut b)=(0,0);assert_ne!(eglInitialize(d,&mut a,&mut b),0,"EGL initialize");
        assert_ne!(eglBindAPI(0x30a0),0,"ES API");
        let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,24,0x3038];
        let mut config=ptr::null_mut();let mut count=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut count),0);assert_eq!(count,1);
        let mut depth=0;assert_ne!(eglGetConfigAttrib(d,config,0x3025,&mut depth),0);assert!(depth>=24);
        let surf=eglCreatePbufferSurface(d,config,[0x3057,64,0x3056,64,0x3038].as_ptr());assert!(!surf.is_null());
        let context=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!context.is_null());
        assert_ne!(eglMakeCurrent(d,surf,surf,context),0);
        for (name,key) in [("GL_RENDERER",0x1f01),("GL_VERSION",0x1f02)]{
            let s=glGetString(key);assert!(!s.is_null());println!("{name}: {}",std::ffi::CStr::from_ptr(s).to_string_lossy());
        }
        let mut r=Renderer::new().unwrap();r.resize(64,64);
        // Front triangle then rear: depth rejection must preserve front.
        let mut verts=Vec::from(triangle(-0.6,[1.,0.,0.]));
        verts.extend(triangle(0.4,[0.,1.,0.]));
        r.draw(&verts,1,&IDENTITY).unwrap();
        near(pixel(32,32),[255,0,0,255]);near(pixel(1,1),[110,171,230,255]);
        // Same-revision draw must retain GPU data, not reupload host color edits.
        verts[..3].iter_mut().for_each(|v|v.color=[0.,0.,1.]);
        r.draw(&verts,1,&IDENTITY).unwrap();near(pixel(32,32),[255,0,0,255]);
        r.draw(&verts,2,&IDENTITY).unwrap();near(pixel(32,32),[0,0,255,255]);
        assert!(r.draw(&verts[..3],2,&IDENTITY).is_err());
        let mut reverse=triangle(-0.6,[1.,0.,0.]); reverse.swap(0,1);
        r.draw(&reverse,3,&IDENTITY).unwrap();near(pixel(32,32),[110,171,230,255]);
        r.draw(&[],4,&IDENTITY).unwrap();near(pixel(32,32),[110,171,230,255]);
        // Real generated bounded world upload, with a matrix looking from far overhead.
        let mut mesh=Vec::new();world::World::new(123).mesh(&mut mesh);
        assert!(!mesh.is_empty());
        let top:[f32;16]=[1./16.,0.,0.,0.,0.,0.,-1./32.,0.,0.,-1./16.,0.,0.,-1.,1.,0.,1.];
        r.draw(&mesh,5,&top).unwrap();
        let center=pixel(32,32); assert_ne!(center,[110,171,230,255],"world center rendered");
        // Exercise the actual first-person player projection, not only fixed
        // diagnostic matrices; count visible terrain pixels and compare yaw.
        let mut g=game::Game::new(0x45a9_77c1);
        g.world.mesh(&mut mesh);
        r.draw(&mesh,6,&g.view_projection(1.)).unwrap();
        let mut frame1=vec![0u8;64*64*4];glReadPixels(0,0,64,64,0x1908,0x1401,frame1.as_mut_ptr().cast());
        let visible=frame1.chunks_exact(4).filter(|p|p[0].abs_diff(110)>2||p[1].abs_diff(171)>2||p[2].abs_diff(230)>2).count();
        assert!(visible>100,"first-person viewpoint must show terrain; only {visible} pixels");
        g.step(0.0,0.,0.,0.9,-0.15,0);
        r.draw(&mesh,6,&g.view_projection(1.)).unwrap();
        let mut frame2=vec![0u8;64*64*4];glReadPixels(0,0,64,64,0x1908,0x1401,frame2.as_mut_ptr().cast());
        assert_ne!(frame1,frame2,"view must change with first-person yaw");
        println!("first-person terrain pixels: {visible}/4096");
        if let Ok(path)=std::env::var("VOXEL_CAPTURE_PPM") {
            use std::io::Write;
            let mut f=std::fs::File::create(path).expect("capture file");
            f.write_all(b"P6\n64 64\n255\n").unwrap();
            for y in (0..64).rev(){for x in 0..64 {
                let base=(y*64+x)*4; f.write_all(&frame1[base..base+3]).unwrap();
            }}
        }
        r.destroy();r.destroy();assert!(r.draw(&verts,7,&IDENTITY).is_err());
        // Destroy the EGL context; a Rust value with no live GL references is dropped.
        assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
        assert_ne!(eglDestroyContext(d,context),0);assert_ne!(eglDestroySurface(d,surf),0);
        assert_ne!(eglTerminate(d),0);
    }
    println!("PASS original GLES3 pbuffer pixel/depth/CCW/revision/world/destroy smoke");
}
