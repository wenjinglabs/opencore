// SPDX-License-Identifier: Apache-2.0
//! Host-only EGL/ES3 exact framebuffer and quantized D24 oracle for visibility.
#[path="../voxel-opt/native/world.rs"] mod world;
#[path="../voxel-opt/native/game.rs"] mod game;
#[path="../voxel-opt/native/mesh.rs"] mod mesh;
#[path="../voxel-opt/native/render_packed.rs"] mod render_packed;
mod frustum;
mod render_visible;
use render_packed::PackedRenderer;
use render_visible::{VisibleRenderer,Submission};
use world::World;
use mesh::PackedVertex;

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
struct Chunks{data:[Vec<PackedVertex>;4],revs:[u64;4]}
impl Chunks{
    fn build(w:&World)->Self{
        let mut c=Self{data:std::array::from_fn(|_|Vec::new()),revs:[0;4]};c.rebuild(w,true);c
    }
    fn rebuild(&mut self,w:&World,first:bool){
        for i in 0..4{let rev=w.chunk_revision(i).unwrap();if first||self.revs[i]!=rev{
            mesh::build_chunk(w,i,&mut self.data[i]);self.revs[i]=rev;
        }}
    }
    fn baseline_counts(&self)->(usize,usize){(self.data.iter().filter(|v|!v.is_empty()).count(),self.data.iter().map(Vec::len).sum())}
}
fn snapshot(label:&str,fb:&Offscreen,a:&mut PackedRenderer,b:&mut VisibleRenderer,c:&Chunks,m:&[f32;16])->Submission{
    fb.begin();a.draw(&c.data,&c.revs,m).unwrap();let aa=fb.snapshot();
    fb.begin();let stats=b.draw(&c.data,&c.revs,m).unwrap();let bb=fb.snapshot();
    let cd=aa.color.chunks_exact(4).zip(bb.color.chunks_exact(4)).filter(|(a,b)|a!=b).count();
    let dd=aa.depth.chunks_exact(4).zip(bb.depth.chunks_exact(4)).filter(|(a,b)|a!=b).count();
    let md=aa.depth.chunks_exact(4).zip(bb.depth.chunks_exact(4)).filter(|(a,b)|(a[..3]==[255;3])!=(b[..3]==[255;3])).count();
    let (draws,vertices)=c.baseline_counts();
    assert!(stats.draws<=draws&&stats.vertices<=vertices);
    println!("pixel,{label},{cd},{dd},{md},{},{draws},{},{vertices},{},{:02x}",W*H,stats.draws,stats.vertices,stats.drawn_mask);
    assert_eq!(cd,0,"color mismatch {label}");
    assert_eq!(dd,0,"depth mismatch {label}");
    assert_eq!(md,0,"coverage mismatch {label}");
    stats
}
fn route(g:&mut game::Game)->Vec<[f32;16]>{
    let mut v=Vec::new();
    for (x,y,z) in [(4.5,9.,4.5),(12.5,8.,12.5),(16.5,7.01,16.5),(24.5,9.,24.5)]{
        g.position=[x,y,z];
        for k in 0..32{
            g.yaw=k as f32*std::f32::consts::TAU/32.;
            g.pitch=[-0.5,0.,0.5,0.15][k%4];
            v.push(g.view_projection(16./9.));
        }
    }
    v
}
fn map_top(left:f32,width:f32,front:f32,length:f32)->[f32;16]{
    [2./width,0.,0.,0.,0.,0.,-1./32.,0.,0.,-2./length,0.,0.,
     -1.-2.*left/width,1.+2.*front/length,0.,1.]
}
fn measure_a(fb:&Offscreen,r:&mut PackedRenderer,c:&Chunks,matrices:&[[f32;16]])->(u64,u128,usize,usize){
    let (draws,vertices)=c.baseline_counts();
    let w=Instant::now();let t=cpu();
    for m in matrices{
        fb.begin();r.draw(&c.data,&c.revs,m).unwrap();unsafe{glFinish();}
    }
    (cpu()-t,w.elapsed().as_nanos(),draws*matrices.len(),vertices*matrices.len())
}
fn measure_b(fb:&Offscreen,r:&mut VisibleRenderer,c:&Chunks,matrices:&[[f32;16]])->(u64,u128,usize,usize){
    let w=Instant::now();let t=cpu();let (mut draws,mut vertices)=(0,0);
    for m in matrices{
        fb.begin();let s=r.draw(&c.data,&c.revs,m).unwrap();unsafe{glFinish();}
        draws+=s.draws;vertices+=s.vertices;
    }
    (cpu()-t,w.elapsed().as_nanos(),draws,vertices)
}
fn bench(label:&str,fb:&Offscreen,a:&mut PackedRenderer,b:&mut VisibleRenderer,c:&Chunks,matrices:&[[f32;16]]){
    measure_a(fb,a,c,matrices);measure_b(fb,b,c,matrices);
    for pair in 0..16{
        let (aa,bb,order)=if pair%2==0{(measure_a(fb,a,c,matrices),measure_b(fb,b,c,matrices),"AB")}
        else{let bb=measure_b(fb,b,c,matrices);(measure_a(fb,a,c,matrices),bb,"BA")};
        println!("render,{label},{pair},{order},{},{},{},{},{},{},{},{},{}",matrices.len(),aa.0,bb.0,aa.1,bb.1,aa.2,bb.2,aa.3,bb.3);
    }
}
fn measure_mode(fb:&Offscreen,r:&mut VisibleRenderer,c:&Chunks,matrices:&[[f32;16]],cull:bool)->(u64,u128,usize,usize){
    let w=Instant::now();let t=cpu();let(mut draws,mut vertices)=(0,0);
    for m in matrices{
        fb.begin();let s=r.draw_mode(&c.data,&c.revs,m,std::hint::black_box(cull)).unwrap();unsafe{glFinish();}
        draws+=s.draws;vertices+=s.vertices;
    }
    (cpu()-t,w.elapsed().as_nanos(),draws,vertices)
}
fn bench_mode(label:&str,fb:&Offscreen,b:&mut VisibleRenderer,c:&Chunks,matrices:&[[f32;16]]){
    measure_mode(fb,b,c,matrices,false);measure_mode(fb,b,c,matrices,true);
    for pair in 0..24{
        let(a,z,order)=if pair%2==0{(measure_mode(fb,b,c,matrices,false),measure_mode(fb,b,c,matrices,true),"AB")}
            else{let z=measure_mode(fb,b,c,matrices,true);(measure_mode(fb,b,c,matrices,false),z,"BA")};
        println!("render_mode,{label},{pair},{order},{},{},{},{},{},{},{},{},{}",matrices.len(),a.0,z.0,a.1,z.1,a.2,z.2,a.3,z.3);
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
    for(name,key)in[("GL_RENDERER",0x1f01),("GL_VERSION",0x1f02)]{
        let s=glGetString(key);assert!(!s.is_null());println!("{name},{}",std::ffi::CStr::from_ptr(s.cast()).to_string_lossy());
    }
    let fb=Offscreen::new();
    let mut a=PackedRenderer::new().unwrap();a.resize(W,H);
    let mut b=VisibleRenderer::new().unwrap();b.resize(W,H);
    let mut game=game::Game::new(0x45a9_77c1);
    let mut chunks=Chunks::build(&game.world);
    let cameras=route(&mut game);
    let mut culled=0;
    for (i,m) in cameras.iter().enumerate(){
        let stats=snapshot(&format!("route_{i}"),&fb,&mut a,&mut b,&chunks,m);
        culled+=chunks.baseline_counts().0-stats.draws;
    }
    assert!(culled>0,"camera route exercises actual culls");

    let all=map_top(0.,32.,0.,32.);
    let stats=snapshot("all_visible",&fb,&mut a,&mut b,&chunks,&all);assert_eq!(stats.drawn_mask,15);
    // Touch or nearly touch shared chunk plane under orthographic clipping.
    for (i,left) in [-16.,-16.000002,-15.999998,0.,0.000001,15.999999,16.,16.000002,32.,31.999998].into_iter().enumerate(){
        snapshot(&format!("boundary_{i}"),&fb,&mut a,&mut b,&chunks,&map_top(left,16.,0.,16.));
    }
    let away=map_top(-80.,16.,-80.,16.);
    let s=snapshot("all_outside",&fb,&mut a,&mut b,&chunks,&away);assert_eq!(s.draws,0);
    // Perspective camera exactly on and either side of the chunk seam, near-plane clipping.
    for (i,x) in [15.999999,16.,16.000002].into_iter().enumerate(){
        game.position=[x,7.01,16.];game.pitch=0.;
        for yaw in [0.,std::f32::consts::FRAC_PI_2,std::f32::consts::PI]{
            game.yaw=yaw;snapshot(&format!("near_seam_{i}_{yaw}"),&fb,&mut a,&mut b,&chunks,&game.view_projection(16./9.));
        }
    }
    let negative_w=[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,-1.];
    snapshot("negative_w",&fb,&mut a,&mut b,&chunks,&negative_w);

    // Dirty edit while invisible: uploads remain unchanged even for skipped draw.
    assert!(game.world.set(23,12,23,4));chunks.rebuild(&game.world,false);
    snapshot("dirty_hidden",&fb,&mut a,&mut b,&chunks,&away);
    snapshot("dirty_revealed",&fb,&mut a,&mut b,&chunks,&all);

    // Misassigned yet globally valid triangle: nominal chunk3 is offscreen,
    // but actual vertices lie inside chunk0. Dirty-upload trust guard must retain it.
    let mut bad=Chunks{data:std::array::from_fn(|_|Vec::new()),revs:[901;4]};
    // CCW top face viewed from above; use original mesh's shaded material code.
    bad.data[3]=[[1,7,1,8],[1,7,8,8],[8,7,8,8],[1,7,1,8],[8,7,8,8],[8,7,1,8]].map(|data|PackedVertex{data}).to_vec();
    let corner=map_top(0.,12.,0.,12.);
    assert_eq!(frustum::chunk_mask(&corner)&8,0);
    let s=snapshot("mislabeled_chunk_fail_open",&fb,&mut a,&mut b,&bad,&corner);assert_eq!(s.drawn_mask,8);
    // Explicit no-frame NaN/inf checks: renderer rejects as before; oracle retains.
    let mut invalid=all;invalid[6]=f32::NAN;
    assert_eq!(frustum::chunk_mask(&invalid),15);
    assert!(a.draw(&chunks.data,&chunks.revs,&invalid).is_err()&&b.draw(&chunks.data,&chunks.revs,&invalid).is_err());

    if std::env::args().any(|a|a=="--bench"){
        // New renderer contexts reset arbitrary test generations; same measured geometry.
        a.destroy();b.destroy();
        a=PackedRenderer::new().unwrap();a.resize(W,H);b=VisibleRenderer::new().unwrap();b.resize(W,H);
        bench("all_visible",&fb,&mut a,&mut b,&chunks,&[all;16]);
        // All 128 precomputed route matrices (every pitch/yaw), not a selected subset.
        // Unchanged VBO data; decision in draw() timed.
        bench("camera_route",&fb,&mut a,&mut b,&chunks,&cameras);
    }
    if std::env::args().any(|a|a=="--mode-bench"){
        // Shared renderer, program and uploaded GPU buffers. Opt-in experiment
        // switch tests culling decision/draw skipping with identical code layout.
        b.destroy();b=VisibleRenderer::new().unwrap();b.resize(W,H);
        bench_mode("all_visible",&fb,&mut b,&chunks,&[all;16]);
        bench_mode("camera_route",&fb,&mut b,&chunks,&cameras);
    }
    a.destroy();b.destroy();fb.destroy();
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS_VISIBILITY_COLOR_DEPTH");
}}
