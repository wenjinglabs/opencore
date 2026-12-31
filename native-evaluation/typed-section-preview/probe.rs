// SPDX-License-Identifier: Apache-2.0
//! Independent cell/face oracle and actual host-Mesa GLES3 color/depth gate.
#[path="../voxel-opt/native/world.rs"] mod world;
#[path="../voxel-opt/native/render.rs"] mod render;
mod preview;
use world::Vertex;
use render::Renderer;
use typed_core_safe::world::{StateId,StateSection};
use std::{ffi::c_void,ptr};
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
const DIR:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
// Independent closed fixtures: generate each face from a cell and integer
// corner tables, not the typed mesh output or Quad::corners.
const CORNER:[[[i32;3];4];6]=[
    [[1,0,0],[1,1,0],[1,1,1],[1,0,1]],
    [[0,0,0],[0,0,1],[0,1,1],[0,1,0]],
    [[0,1,0],[0,1,1],[1,1,1],[1,1,0]],
    [[0,0,0],[1,0,0],[1,0,1],[0,0,1]],
    [[0,0,1],[1,0,1],[1,1,1],[0,1,1]],
    [[0,0,0],[0,1,0],[1,1,0],[1,0,0]],
];
fn idx(p:[i32;3])->usize{(p[0]+16*p[2]+256*p[1])as usize}
fn reference(ids:&[u8;4096])->(Vec<Vertex>,u32){
    let mut v=Vec::new();let mut deferred=0;
    for y in 0..16{for z in 0..16{for x in 0..16{
        let p=[x,y,z];let state=ids[idx(p)];if state<=2{continue}
        for f in 0..6{
            let n=std::array::from_fn(|i|p[i]+DIR[f][i]);
            if n.iter().any(|&i|i<0||i>=16){deferred+=1;continue}
            if ids[idx(n)]>2{continue}
            let base:[f32;3]=match state{
                3=>[0.57,0.59,0.62],4=>[0.46,0.30,0.17],5=>[0.88,0.77,0.47],6=>[0.10,0.80,0.47],
                9..=11 if usize::from(state-9)==f/2=>[0.77,0.57,0.31],
                9..=11=>[0.45,0.26,0.12],_=>panic!("unsupported oracle")
            };
            let color=base.map(|v|v*[0.8,0.63,1.0,0.50,0.87,0.70][f]);
            for i in [0,1,2,0,2,3]{
                let position=std::array::from_fn(|a|(p[a]+CORNER[f][i][a])as f32);
                v.push(Vertex{position,color});
            }
        }
    }}}
    (v,deferred)
}
fn save(origin:[i32;3],ids:&[u8;4096])->Vec<u8>{
    StateSection::new(origin,ids.iter().map(|&i|StateId::from_byte(i).unwrap()).collect()).unwrap().save()
}
// Canonical oriented triangles: rotate only, never reverse; exact bitwise
// values compare both winding and colors. Also require no duplicate triangle.
fn canonical(v:&[Vertex])->Vec<[[u32;6];3]>{
    let mut out=Vec::new();
    for tri in v.chunks_exact(3){
        let key=|i:usize|{let p=tri[i];[p.position[0].to_bits(),p.position[1].to_bits(),p.position[2].to_bits(),p.color[0].to_bits(),p.color[1].to_bits(),p.color[2].to_bits()]};
        let t=[key(0),key(1),key(2)];let s=(0..3).min_by_key(|&i|t[i]).unwrap();
        out.push([t[s],t[(s+1)%3],t[(s+2)%3]]);
    }
    out.sort_unstable();assert!(out.windows(2).all(|w|w[0]!=w[1]));out
}
fn fixture_cases()->Vec<(&'static str,[u8;4096])>{
    let mut cases=vec![("all_air",[0;4096]),("all_uniform_solid",[3;4096])];
    let mut a=[0;4096];a[idx([8,8,8])]=6;cases.push(("single_interior",a));
    let mut a=[2;4096];a[idx([0,0,0])]=3;a[idx([15,15,15])]=5;cases.push(("boundary_only",a));
    let mut a=[1;4096];for (i,s) in [3,4,5,6,9,10,11].into_iter().enumerate(){a[idx([2+2*i as i32,7,8])]=s;}cases.push(("palette_and_log_axes",a));
    let mut a=[0;4096];for y in 1..15{for z in 1..15{for x in 1..15{if (x+y+z)%2==0{a[idx([x,y,z])]=[3,4,5,6,9,10,11][(x+y+z)as usize%7]}}}}cases.push(("interior_checker",a));
    let mut a=[0;4096];let mut rng=12345u32;for v in &mut a{rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;*v=[0,1,2,3,4,5,6,9,10,11][rng as usize%10];}cases.push(("random_mixed",a));
    cases
}
fn crc_update(b:&mut[u8]){
    let end=b.len()-4;let mut s=!0u32;for &v in &b[..end]{s^=u32::from(v);for _ in 0..8{s=(s>>1)^(0xedb8_8320&0u32.wrapping_sub(s&1));}}
    b[end..].copy_from_slice(&(!s).to_le_bytes());
}
fn assert_matrix(){
    // All eight section corners must fit for reasonable min zoom in both
    // portrait and landscape; clip-space z positive visibility and w > 0.
    for (w,h) in [(1080,2400),(2400,1080),(1,8192),(8192,1)]{
        for yaw in [0.0,0.4,1.2,-2.0,1.0e30]{for pitch in [-1.35,-0.4,0.0,0.9,1.35]{for zoom in [0.75,1.0,2.0]{
            let m=preview::matrix(w,h,yaw,pitch,zoom).unwrap();
            for x in [0.0f32,16.0]{for y in [0.,16.]{for z in [0.,16.]{
                let p=[x,y,z,1.0];let q:[f32;4]=std::array::from_fn(|r|(0..4).map(|i|m[i*4+r]*p[i]).sum());
                assert!(q[3]>0.0&&q[..3].iter().all(|x|x.abs()<q[3]),"not fit {:?}",q);
            }}}
        }}}
    }
    assert_eq!(preview::matrix(0,100,0.,0.,1.),Err(preview::CAMERA));
    for c in [f32::NAN,f32::INFINITY,f32::NEG_INFINITY]{
        assert_eq!(preview::matrix(W,H,c,0.,1.),Err(preview::CAMERA));assert_eq!(preview::matrix(W,H,0.,c,1.),Err(preview::CAMERA));assert_eq!(preview::matrix(W,H,0.,0.,c),Err(preview::CAMERA));
    }
}
fn main(){unsafe{
    assert_matrix();
    let cases=fixture_cases();let mut total_vertices=0;
    for (name,ids) in &cases{
        let (expected,d)=reference(ids);let got=preview::geometry(&save([-32,64,0],ids)).unwrap();
        assert_eq!((got.known,got.deferred,got.vertices.len()),(expected.len()/6,d,expected.len()));
        assert_eq!(canonical(&got.vertices),canonical(&expected),"CPU face oracle {name}");
        let far=preview::geometry(&save([29_999_984,-30_000_000,29_999_984],ids)).unwrap();
        assert_eq!(far.vertices,got.vertices);assert_eq!((far.known,far.deferred),(got.known,got.deferred));
        total_vertices+=expected.len();
        println!("geometry,{name},{},{},{},{}",got.known,got.deferred,got.vertices.len(),got.vertices.capacity()*24);
    }
    let mut malformed=save([0;3],&[0;4096]);malformed[0]=0;
    assert_eq!(preview::geometry(&malformed).err(),Some(10));
    malformed[0]=b'M';malformed[20]^=1;assert_eq!(preview::geometry(&malformed).err(),Some(11));
    malformed[20]=255;crc_update(&mut malformed);assert_eq!(preview::geometry(&malformed).err(),Some(13));
    for s in [7,8,12,39,40,63,64,71]{let mut a=[0;4096];a[100]=s;assert_eq!(preview::geometry(&save([0;3],&a)).err(),Some(16));}
    assert_eq!(preview::geometry(&[]).err(),Some(9));
    assert_eq!(preview::draw(0.,0.,1.),preview::INACTIVE);
    let data=save([0;3],&cases[2].1);
    assert_eq!(preview::create(&data),preview::GL_CREATE);
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);
    assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let make=||{let c=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!c.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,c),0);c};
    let mut ctx=make();let mut frames=0usize;
    for generation in 0..2{
        if generation==1{
            assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
            assert_eq!(preview::draw(0.,0.,1.),preview::INACTIVE);
            assert_ne!(eglDestroyContext(d,ctx),0);ctx=make();
            // DO NOT release old viewer after unshared-context replacement.
            // create is the generation boundary, discards old names without GL.
        }
        let fb=Offscreen::new();let mut oracle=Renderer::new().unwrap();oracle.resize(W,H);
        for (index,(name,ids)) in cases.iter().enumerate(){
            if index>0 {preview::release();assert_eq!(preview::draw(0.,0.,1.),preview::INACTIVE);}
            let bytes=save([0;3],ids);
            assert_eq!(voxel_create(&bytes),0);preview::resize(W,H);
            let (expected,_)=reference(ids);
            for (yaw,pitch,zoom) in [(0.,0.,1.),(1.1,0.6,0.8),(2.3,-0.6,1.3),(-2.5,1.2,1.0),(-0.8,-1.1,0.75)]{
                fb.begin();assert_eq!(preview::draw(yaw,pitch,zoom),0);let got=fb.snapshot();
                fb.begin();oracle.draw(&expected,index as u64+1,&preview::matrix(W,H,yaw,pitch,zoom).unwrap()).unwrap();let want=fb.snapshot();
                assert_eq!(got.color,want.color,"color {name} {yaw}");
                assert_eq!(got.depth,want.depth,"quantized depth {name} {yaw}");
                if expected.is_empty(){assert!(got.depth.chunks_exact(4).all(|p|p==[255;4]));}
                if *name=="single_interior"{assert!(got.depth.chunks_exact(4).any(|p|p!=[255;4]));}
                frames+=1;
            }
            println!("render,{generation},{name},5,{}",5*W*H);
            assert_eq!(preview::draw(f32::NAN,0.,1.),preview::CAMERA);
            preview::resize(0,0);assert_eq!(preview::draw(0.,0.,1.),0);preview::resize(W,H);
        }
        oracle.destroy();fb.destroy();
        if generation==1{preview::release();preview::release();}
    }
    assert_eq!(preview::draw(0.,0.,1.),preview::INACTIVE);
    assert_eq!(preview::voxel_typed_viewer_create(ptr::null(),4120),25);
    assert_eq!(preview::voxel_typed_viewer_create(ptr::null(),0),9);
    assert_eq!(preview::draw(0.,0.,1.),preview::INACTIVE);
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS_TYPED_PREVIEW vertices={total_vertices} frames={frames} pixels={} rgba8_and_quantized_depth24",frames*W as usize*H as usize);
}}
fn voxel_create(data:&[u8])->i32{unsafe{preview::voxel_typed_viewer_create(data.as_ptr(),data.len())}}
