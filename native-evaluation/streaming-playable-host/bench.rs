// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
#[path="../voxel-opt/native/render.rs"]mod render;
mod renderer;
use render::Renderer;
use renderer::{SectionRenderer,Limits};
use owner::{Key,Format,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame,MoveMode};
use mesh::{Palette,Signature,MAX_SECTION_VERTICES};
use fixtures::{registry,inputs,refs};
use world::Vertex;
use std::{ffi::c_long,time::Instant,hint::black_box};
include!("../unified-slot-game/egl_helpers.rs");
const R:u8=2;const AREA:usize=25;
const OL:OwnerLimits=OwnerLimits{max_owned_payloads:51,max_owned_payload_bytes:50*HOT_BYTES+MAX_BYTES};
const RICH:Limits=Limits{max_sections:AREA,max_cache_entries:AREA,max_cached_bytes:4*1024*1024,max_scratch_vertices:MAX_SECTION_VERTICES};
const LOW:Limits=Limits{max_sections:AREA,max_cache_entries:2,max_cached_bytes:96*1024,max_scratch_vertices:MAX_SECTION_VERTICES};
type Game<'r>=Session<'r,true>;
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn shape(x:i32,y:i32,z:i32)->usize{
    if y==0{return 1+((x.div_euclid(16)^z.div_euclid(16)).unsigned_abs()as usize%6)}
    if y==2&&x==3&&z==-1{return 3}
    if x==7&&z==7&&(1..=3).contains(&y){return 8}
    if y==1&&(x.wrapping_mul(7)^z.wrapping_mul(19))&127==0{return 7}0
}
#[derive(Default,Clone,Copy)]struct Work{rebuild:usize,uploads:usize,draws:usize,hits:usize}
impl Work{fn add(&mut self,b:Work){self.rebuild+=b.rebuild;self.uploads+=b.uploads;self.draws+=b.draws;self.hits+=b.hits;}}
struct Flat{
    renderer:Renderer,vertices:Vec<Vertex>,scratch:Vec<Vertex>,keys:Vec<Signature>,next:Vec<Signature>,
    center:Option<Key>,rev:u64,
}
impl Flat{
    fn new()->Self{let mut renderer=Renderer::new().unwrap();renderer.resize(W,H);Self{renderer,vertices:Vec::new(),scratch:Vec::new(),keys:Vec::with_capacity(AREA),next:Vec::with_capacity(AREA),center:None,rev:0}}
    fn draw(&mut self,s:&Game<'_>,p:&Palette)->Work{
        let c=s.frame().center();self.next.clear();
        for x in c.x-i32::from(R)..=c.x+i32::from(R){for z in c.z-i32::from(R)..=c.z+i32::from(R){
            self.next.push(mesh::signature(s,p,Key{x,z}).unwrap());
        }}
        let mut work=Work::default();
        if self.center!=Some(c)||self.keys!=self.next{
            self.vertices.clear();
            for sig in &self.next{
                let key=sig.center.key;let (built,_)=mesh::build(s,p,key,&mut self.scratch,MAX_SECTION_VERTICES).unwrap();assert_eq!(built,*sig);
                let o=mesh::offset(s.frame(),key).unwrap();
                self.vertices.extend(self.scratch.iter().map(|v|{
                    Vertex{position:[v.position[0]+o[0],v.position[1],v.position[2]+o[2]],color:v.color}
                }));
            }
            self.center=Some(c);std::mem::swap(&mut self.keys,&mut self.next);self.rev+=1;
            work.rebuild=AREA;work.uploads=self.vertices.len()*24;
        }else{work.hits=AREA;}
        self.renderer.draw(&self.vertices,self.rev,&s.view_projection(W as f32/H as f32)).unwrap();
        work.draws=usize::from(!self.vertices.is_empty());work
    }
    fn mem(&self)->(usize,usize){((self.vertices.capacity()+self.scratch.capacity())*24,self.vertices.len()*24)}
}
enum Path{Flat(Flat),Stream(SectionRenderer)}
impl Path{
    fn new(mode:&str)->Self{if mode=="flat"{Self::Flat(Flat::new())}else{Self::Stream(SectionRenderer::new(if mode=="rich"{RICH}else{LOW}).unwrap())}}
    fn draw(&mut self,s:&Game<'_>,p:&Palette)->Work{
        match self{
            Self::Flat(f)=>f.draw(s,p),
            Self::Stream(r)=>{let w=r.draw(s,p,W,H).unwrap();Work{rebuild:w.rebuilt,uploads:w.upload_bytes,draws:w.draws,hits:w.hits}}
        }
    }
    fn mem(&self)->(usize,usize){match self{Self::Flat(f)=>f.mem(),Self::Stream(r)=>{let m=r.memory();(m.scratch_backing_bytes,m.cached_gpu_payload+m.transient_gpu_payload)}}}
    fn destroy(&mut self){match self{Self::Flat(f)=>f.renderer.destroy(),Self::Stream(r)=>r.destroy().unwrap()}}
}
fn digest(pixels:&Pixels,s:&Game<'_>)->u64{
    let mut h=0xcbf29ce484222325u64;
    let mut add=|b:u8|{h^=u64::from(b);h=h.wrapping_mul(0x100000001b3);};
    for &b in pixels.color.iter().chain(&pixels.depth){add(b);}
    let c=s.frame().center();
    for k in fixtures::incoming_keys(None,s.frame(),R){
        for id in s.view(k).unwrap().cells{for b in id.to_le_bytes(){add(b)}}
    }
    let (p,yaw,pitch,v)=s.pose();for f in [p[0],p[1],p[2],yaw,pitch,v]{for b in f.to_bits().to_le_bytes(){add(b)}}
    for b in c.x.to_le_bytes().into_iter().chain(c.z.to_le_bytes()){add(b)}
    h
}
struct Sample{cpu:u64,wall:u128,digest:u64,work:Work,cpu_mesh:usize,gpu_payload:usize}
#[inline(never)]fn sample(fb:&Offscreen,reg:&owner::Registry,p:&Palette,fa:Frame,fb_frame:Frame,
    initial:&[(Key,Vec<u8>)],there:&[(Key,Vec<u8>)],back:&[(Key,Vec<u8>)],case:&str,mode:&str,n:usize)->Sample{
    let mut s=Game::load(reg,fa,OL,Format::Mcc1,&refs(initial),if case=="shift"{[15.5,1.01,8.5]}else{[15.5,1.01,15.5]}).unwrap();
    s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();s.select(7).unwrap();
    let to_b=refs(there);let to_a=refs(back);
    let mut path=Path::new(mode);fb.begin();path.draw(&s,p);unsafe{glFinish()};
    let mut work=Work::default();
    let start=cpu();let w=Instant::now();
    for i in 0..n{
        match case{
            "edit"=>assert!(s.step(0.,0.,0.,0.,0.,if i%2==0{2}else{1}).unwrap()),
            "seam"=>{s.step(0.1,0.,if i%8<4{1.}else{-1.},0.,0.,0).unwrap();assert!(s.clear_body());},
            "shift"=>{let (f,r)=if i%2==0{(fb_frame,&to_b)}else{(fa,&to_a)};s.move_window(f.center(),MoveMode::KeepPose,Format::Mcc1,r).unwrap();},
            _=>{s.step(0.,0.,0.,0.,0.,0).unwrap();},
        }
        fb.begin();work.add(path.draw(&s,p));unsafe{glFinish()};
    }
    black_box(&work);let wall=w.elapsed().as_nanos();let cpu=cpu()-start;
    let (cpu_mesh,gpu_payload)=path.mem();let pixels=fb.snapshot();let digest=digest(&pixels,&s);
    path.destroy();
    Sample{cpu,wall,digest,work,cpu_mesh,gpu_payload}
}
fn main(){unsafe{
    let reg=registry();let p=Palette::new(&reg).unwrap();
    let fa=Frame::new(Key{x:-1,z:-1},R,0).unwrap();let ff=Frame::new(Key{x:0,z:-1},R,0).unwrap();
    let initial=inputs(&reg,None,fa,R,Format::Mcc1,shape);
    let there=inputs(&reg,Some(fa),ff,R,Format::Mcc1,shape);let back=inputs(&reg,Some(ff),fa,R,Format::Mcc1,shape);
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);
    assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surface=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surface.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
    assert_ne!(eglMakeCurrent(d,surface,surface,ctx),0);
    let fb=Offscreen::new();
    println!("case,base,candidate,pair,order,frames,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,a_rebuild,b_rebuild,a_upload_bytes,b_upload_bytes,a_draws,b_draws,a_hits,b_hits,a_cpu_mesh,b_cpu_mesh,a_gpu,b_gpu,digest");
    for(case,base,candidate,n)in [("stable","flat","rich",8),("edit","flat","rich",8),("seam","flat","rich",8),("shift","flat","rich",4),("stable","rich","low",8)]{
        let run=|mode|sample(&fb,&reg,&p,fa,ff,&initial,&there,&back,case,mode,n);
        let _=run(base);let _=run(candidate);
        for i in 0..12{
            let(a,b,order)=if i%2==0{(run(base),run(candidate),"AB")}else{let b=run(candidate);(run(base),b,"BA")};
            assert_eq!(a.digest,b.digest,"actual pixel/state digest {case} {base} {candidate}");
            println!("{case},{base},{candidate},{i},{order},{n},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",a.cpu,b.cpu,a.wall,b.wall,
                a.work.rebuild,b.work.rebuild,a.work.uploads,b.work.uploads,a.work.draws,b.work.draws,a.work.hits,b.work.hits,a.cpu_mesh,b.cpu_mesh,a.gpu_payload,b.gpu_payload,a.digest);
        }
    }
    fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surface),0);assert_ne!(eglTerminate(d),0);
}}
