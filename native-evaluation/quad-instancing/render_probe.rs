// SPDX-License-Identifier: Apache-2.0
//! Host-only EGL + ES3 real framebuffer/color/depth oracle and render timings.
#[path="../voxel-opt/native/world.rs"] mod world;
#[path="../voxel-opt/native/game.rs"] mod game;
#[path="../voxel-opt/native/mesh.rs"] mod mesh;
#[path="../voxel-opt/native/render_packed.rs"] mod render_packed;
#[path="quad_mesh.rs"] mod quad_mesh;
#[path="render_quads.rs"] mod render_quads;
use render_packed::PackedRenderer;
use render_quads::QuadRenderer;
use world::{World,WIDTH,HEIGHT,DEPTH};
use mesh::PackedVertex;
use quad_mesh::Quad;
use std::{ffi::{c_void,c_long},ptr,time::Instant};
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
#[repr(C)] struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Ts)->i32;}
fn cpu()->u64 {let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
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
struct Chunks {a:[Vec<PackedVertex>;4],b:[Vec<Quad>;4],revs:[u64;4]}
impl Chunks{
    fn build(w:&World)->Self{
        let mut s=Self{a:std::array::from_fn(|_|Vec::new()),b:std::array::from_fn(|_|Vec::new()),revs:[0;4]};
        s.rebuild(w,true);s
    }
    fn rebuild(&mut self,w:&World,force:bool){
        for i in 0..4{
            let rev=w.chunk_revision(i).unwrap();
            if force||self.revs[i]!=rev{
                mesh::build_chunk(w,i,&mut self.a[i]);quad_mesh::build_chunk(w,i,&mut self.b[i]);self.revs[i]=rev;
                assert_eq!(self.a[i].len(),self.b[i].len()*6);
                for (p,q) in self.a[i].chunks_exact(6).zip(&self.b[i]){assert!(p.iter().map(|v|v.data).eq(q.expand().unwrap()));}
            }
        }
    }
    fn bytes(&self)->(usize,usize){
        (self.a.iter().map(|v|v.len()*4).sum(),self.b.iter().map(|v|v.len()*8).sum())
    }
}
fn compare(label:&str,fb:&Offscreen,a:&mut PackedRenderer,b:&mut QuadRenderer,c:&Chunks,m:&[f32;16])->Pixels{
    fb.begin();a.draw(&c.a,&c.revs,m).unwrap();let pa=fb.snapshot();
    fb.begin();b.draw(&c.b,&c.revs,m).unwrap();let pb=fb.snapshot();
    let color_mismatch=pa.color.chunks_exact(4).zip(pb.color.chunks_exact(4)).filter(|(a,b)|a!=b).count();
    let depth_mismatch=pa.depth.chunks_exact(4).zip(pb.depth.chunks_exact(4)).filter(|(a,b)|a!=b).count();
    let mask_mismatch=pa.depth.chunks_exact(4).zip(pb.depth.chunks_exact(4)).filter(|(a,b)|(a[..3]==[255;3])!=(b[..3]==[255;3])).count();
    println!("pixel,{label},{color_mismatch},{depth_mismatch},{mask_mismatch},{}",W*H);
    assert_eq!(color_mismatch,0,"color mismatch {label}");
    assert_eq!(depth_mismatch,0,"depth mismatch {label}");
    assert_eq!(mask_mismatch,0,"coverage mismatch {label}");
    pa
}
fn mixed_world(mut w:World,checker:bool)->World{
    let mut rng=0x56a4c31bu32;
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;
        w.set(x,y,z,if checker{if (x+y+z)%2==0{1}else{0}}else{(rng%7)as u8});
    }}}
    w
}
fn measure_a(fb:&Offscreen,r:&mut PackedRenderer,c:&Chunks,m:&[f32;16],revs:&mut[u64;4],upload:bool,n:usize)->(u64,u128){
    let w=Instant::now();let start=cpu();
    for _ in 0..n{
        if upload{revs.iter_mut().for_each(|v|*v=v.wrapping_add(1));}
        fb.begin();r.draw(&c.a,revs,m).unwrap();unsafe{glFinish();}
    }
    (cpu()-start,w.elapsed().as_nanos())
}
fn measure_b(fb:&Offscreen,r:&mut QuadRenderer,c:&Chunks,m:&[f32;16],revs:&mut[u64;4],upload:bool,n:usize)->(u64,u128){
    let w=Instant::now();let start=cpu();
    for _ in 0..n{
        if upload{revs.iter_mut().for_each(|v|*v=v.wrapping_add(1));}
        fb.begin();r.draw(&c.b,revs,m).unwrap();unsafe{glFinish();}
    }
    (cpu()-start,w.elapsed().as_nanos())
}
fn bench(label:&str,fb:&Offscreen,a:&mut PackedRenderer,b:&mut QuadRenderer,c:&Chunks,m:&[f32;16],n:usize){
    let mut ar=[100;4];let mut br=[100;4];
    for (tag,upload) in [("stable",false),("upload",true)] {
        measure_a(fb,a,c,m,&mut ar,upload,2);measure_b(fb,b,c,m,&mut br,upload,2);
        let (ab,bb)=if upload{c.bytes()}else{(0,0)};
        for pair in 0..12{
            let (aa,bbtime,order)=if pair%2==0{
                (measure_a(fb,a,c,m,&mut ar,upload,n),measure_b(fb,b,c,m,&mut br,upload,n),"AB")
            }else{
                let btime=measure_b(fb,b,c,m,&mut br,upload,n);(measure_a(fb,a,c,m,&mut ar,upload,n),btime,"BA")
            };
            println!("render,{label},{tag},{pair},{order},{n},{},{},{},{},{ab},{bb}",aa.0,bbtime.0,aa.1,bbtime.1);
        }
    }
}
fn main(){unsafe{
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);
    assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
    assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    for (name,key) in [("GL_RENDERER",0x1f01),("GL_VERSION",0x1f02)]{
        let s=glGetString(key);assert!(!s.is_null());println!("{name},{}",std::ffi::CStr::from_ptr(s.cast()).to_string_lossy());
    }
    let fb=Offscreen::new();
    let mut a=PackedRenderer::new().unwrap();a.resize(W,H);
    let mut b=QuadRenderer::new().unwrap();b.resize(W,H);
    let mut game=game::Game::new(0x45a9_77c1);let mut chunks=Chunks::build(&game.world);
    let top=[1./16.,0.,0.,0.,0.,0.,-1./32.,0.,0.,-1./16.,0.,0.,-1.,1.,0.,1.];
    let first=game.view_projection(W as f32/H as f32);
    compare("terrain_first_person",&fb,&mut a,&mut b,&chunks,&first);
    compare("terrain_overhead",&fb,&mut a,&mut b,&chunks,&top);
    game.step(0.,0.,0.,0.85,-0.2,0);
    compare("terrain_turn",&fb,&mut a,&mut b,&chunks,&game.view_projection(W as f32/H as f32));
    assert!(game.world.set(9,9,10,3));chunks.rebuild(&game.world,false);
    compare("interior_edit",&fb,&mut a,&mut b,&chunks,&top);
    assert!(game.world.set(15,9,10,4));chunks.rebuild(&game.world,false);
    compare("seam_edit",&fb,&mut a,&mut b,&chunks,&top);

    // Camera-independent explicit overlapping front/back quads, separate chunks,
    // differing materials and depths. Both draw orders must show the near face.
    let near=Quad{data:[8,6,8,10,16,12,0,0]};
    let far=Quad{data:[8,6,24,22,16,12,0,0]};
    let map=[1./16.,0.,0.,0.,0.,1./12.,0.,0.,0.,0.,1./16.,0.,-1.,-1.,-1.,1.];
    for (order,q) in [[near,far],[far,near]].into_iter().enumerate(){
        let mut c=Chunks{a:std::array::from_fn(|_|Vec::new()),b:std::array::from_fn(|_|Vec::new()),revs:[20+order as u64;4]};
        for (i,q) in q.into_iter().enumerate(){c.a[i]=q.expand().unwrap().map(|data|PackedVertex{data}).to_vec();c.b[i].push(q);}
        let p=compare("explicit_depth_occlusion",&fb,&mut a,&mut b,&c,&map);
        let center=((H/2*W+W/2)*4)as usize;let want=mesh::palette()[10].map(|v|(v*255.).round() as u8);
        assert!(p.color[center..center+3].iter().zip(want).all(|(&v,w)|v.abs_diff(w)<=1));
        // d = (z/16 - 1 + 1)/2 = 0.25 for near quad.
        let raw=u32::from(p.depth[center])+(u32::from(p.depth[center+1])<<8)+(u32::from(p.depth[center+2])<<16);
        assert!((raw as i64-4194304).abs()<=2,"unexpected depth {raw}");
    }

    let noisy=mixed_world(World::new(1),false);let mut dense=Chunks::build(&noisy);
    dense.revs=[30;4];compare("noisy",&fb,&mut a,&mut b,&dense,&top);
    let checker=mixed_world(World::new(2),true);let mut checkered=Chunks::build(&checker);
    checkered.revs=[40;4];compare("checkerboard",&fb,&mut a,&mut b,&checkered,&top);
    let empty=Chunks{a:std::array::from_fn(|_|Vec::new()),b:std::array::from_fn(|_|Vec::new()),revs:[42;4]};
    let clear=compare("empty_clear",&fb,&mut a,&mut b,&empty,&top);
    assert!(clear.depth.chunks_exact(4).all(|d|d==[255;4]),"clear far depth must be exact");
    assert!(clear.color.chunks_exact(4).all(|c|c[..3].iter().zip([110u8,171,230]).all(|(&x,y)|x.abs_diff(y)<=1)));
    // Sanity of dirty upload cache and fail-closed dirty descriptor validation.
    let mut invalid=Quad{data:[32,24,32,255,1,1,0,0]};let rejected=invalid.valid();assert!(!rejected);
    invalid.data=[0,0,0,10,0,1,0,0];assert!(!invalid.valid());
    let mut bad=std::array::from_fn(|_|Vec::new());bad[0].push(invalid);
    assert!(b.draw(&bad,&[41;4],&top).is_err());

    if std::env::args().any(|a|a=="--bench"){
        // These include glFinish and are software-Mesa wall/submit-thread CPU,
        // never claimed as hardware GPU timings or gameplay FPS.
        bench("terrain",&fb,&mut a,&mut b,&chunks,&first,8);
        bench("checkerboard",&fb,&mut a,&mut b,&checkered,&top,3);
    }
    a.destroy();b.destroy();b.destroy();fb.destroy();
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS_COLOR_DEPTH_QUAD_ORACLE");
}}
