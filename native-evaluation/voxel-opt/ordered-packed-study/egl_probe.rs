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
}
const W:i32=320;const H:i32=240;
const SKY:[u8;3]=[110,171,230];
fn frame()->Vec<u8>{
    let mut data=vec![0u8;(W*H*4)as usize];
    unsafe{glReadPixels(0,0,W,H,0x1908,0x1401,data.as_mut_ptr().cast())};
    assert_eq!(unsafe{glGetError()},0);data
}
fn compare(label:&str,baseline:&mut Renderer,packed:&mut PackedRenderer,
           base_vertices:&[Vertex],chunks:&[Vec<mesh::PackedVertex>;4],rev:u64,revs:&[u64;4],matrix:&[f32;16])->usize{
    baseline.draw(base_vertices,rev,matrix).unwrap();let a=frame();
    packed.draw(chunks,revs,matrix).unwrap();let b=frame();
    let diff=a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(x,y)|x!=y).count();
    println!("{label}: exact={} / {}, differ={diff}",W as usize*H as usize-diff,W*H);
    diff
}
fn rebuild(world:&World,base:&mut Vec<Vertex>,chunks:&mut [Vec<mesh::PackedVertex>;4],revs:&mut[u64;4]){
    world.mesh(base);ordered::build(world,&mut chunks[0]);revs[0]+=1;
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
        let mut baseline=Renderer::new().unwrap();baseline.resize(W,H);
        let mut packed=PackedRenderer::new().unwrap();packed.resize(W,H);
        let mut game=game::Game::new(0x45a9_77c1);
        let mut base=Vec::new();let mut chunks=std::array::from_fn(|_|Vec::new());let mut revs=[0;4];
        rebuild(&game.world,&mut base,&mut chunks,&mut revs);
        let top=[1./16.,0.,0.,0.,0.,0.,-1./32.,0.,0.,-1./16.,0.,0.,-1.,1.,0.,1.];
        let mut mismatches=0;let mut frames=0;
        for (name,matrix) in [("first-person",game.view_projection(W as f32/H as f32)),("overhead",top)] {
            mismatches+=compare(name,&mut baseline,&mut packed,&base,&chunks,revs[0],&revs,&matrix);frames+=1;
        }
        for i in 0..48{
            game.step(0.0,0.,0.,0.1308997,if i%8>=4{0.04}else{-0.04},0);
            mismatches+=compare(&format!("camera {i}"),&mut baseline,&mut packed,&base,&chunks,revs[0],&revs,&game.view_projection(W as f32/H as f32));frames+=1;
        }
        for (x,y,z,b) in [(9,18,10,3),(15,18,10,4),(16,18,10,6),(0,0,0,0),(15,18,10,0)]{
            assert!(game.world.set(x,y,z,b));rebuild(&game.world,&mut base,&mut chunks,&mut revs);
            mismatches+=compare("edit",&mut baseline,&mut packed,&base,&chunks,revs[0],&revs,&top);frames+=1;
        }
        for stage in 0..4{
            for y in 0..world::HEIGHT{for z in 0..world::DEPTH{for x in 0..world::WIDTH{
                let b=match stage{0=>if(x+y+z)%2==0{1+((x+y+z)%6)as u8}else{0},
                    1=>1+((x+y+z)%6)as u8,2=>0,_=>if (x*19+y*7+z*11)%17==0{1+((x+y+z)%6)as u8}else{0}};
                game.world.set(x,y,z,b);
            }}}
            rebuild(&game.world,&mut base,&mut chunks,&mut revs);
            for matrix in [top,game.view_projection(W as f32/H as f32)]{
                mismatches+=compare("scene",&mut baseline,&mut packed,&base,&chunks,revs[0],&revs,&matrix);frames+=1;
            }
        }
        println!("frames={frames} pixels={} mismatches={mismatches}",frames*W*H);
        assert_eq!(mismatches,0,"ordered packed render is not pixel-exact");
        packed.destroy();packed.destroy();baseline.destroy();
        assert!(packed.draw(&chunks,&revs,&top).is_err());
        assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
        assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    }
    println!("PASS ordered packed actual GLES3 RGBA exact");
}
