// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use renderer::{SectionRenderer,Limits};
use owner::{Key,Format,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame,MoveMode};
use mesh::{Palette,MAX_SECTION_VERTICES};
use fixtures::{registry,inputs,refs};
use std::{ffi::c_long,time::Instant,hint::black_box};
include!("../unified-slot-game/egl_helpers.rs");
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
enum Path{Base(SectionRenderer),Index(index_renderer::SectionRenderer)}
impl Path{
    fn new(mode:&str,area:usize,low:bool)->Self{
        let l=Limits{max_sections:area,max_cache_entries:if low{2}else{area},max_cached_bytes:if low{96*1024}else{8*1024*1024},max_scratch_vertices:MAX_SECTION_VERTICES};
        if mode=="base"{Self::Base(SectionRenderer::new(l).unwrap())}else{Self::Index(index_renderer::SectionRenderer::new(l).unwrap())}
    }
    fn draw(&mut self,s:&Game<'_>,p:&Palette)->Work{
        let w=match self{Self::Base(r)=>r.draw(s,p,W,H).unwrap(),Self::Index(r)=>r.draw(s,p,W,H).unwrap()};
        Work{rebuild:w.rebuilt,uploads:w.upload_bytes,draws:w.draws,hits:w.hits}
    }
    fn mem(&self)->(usize,usize,usize,usize){
        let(m,index)=match self{Self::Base(r)=>(r.memory(),0),Self::Index(r)=>(r.memory(),r.index_bytes())};
        (m.scratch_backing_bytes,m.cached_gpu_payload+m.transient_gpu_payload,m.entry_backing_bytes,index)
    }
    fn destroy(&mut self){match self{Self::Base(r)=>r.destroy().unwrap(),Self::Index(r)=>r.destroy().unwrap()}}
}
fn digest(pixels:&Pixels,s:&Game<'_>,r:u8)->u64{
    let mut h=0xcbf29ce484222325u64;
    let mut add=|b:u8|{h^=u64::from(b);h=h.wrapping_mul(0x100000001b3);};
    for &b in pixels.color.iter().chain(&pixels.depth){add(b);}
    let c=s.frame().center();
    for k in fixtures::incoming_keys(None,s.frame(),r){
        for id in s.view(k).unwrap().cells{for b in id.to_le_bytes(){add(b)}}
    }
    let (p,yaw,pitch,v)=s.pose();for f in [p[0],p[1],p[2],yaw,pitch,v]{for b in f.to_bits().to_le_bytes(){add(b)}}
    for b in c.x.to_le_bytes().into_iter().chain(c.z.to_le_bytes()){add(b)}
    h
}
struct Sample{cpu:u64,wall:u128,digest:u64,work:Work,cpu_mesh:usize,gpu_payload:usize,meta:usize,index:usize}
#[inline(never)]fn sample(fb:&Offscreen,reg:&owner::Registry,p:&Palette,fa:Frame,fb_frame:Frame,
    initial:&[(Key,Vec<u8>)],there:&[(Key,Vec<u8>)],back:&[(Key,Vec<u8>)],case:&str,mode:&str,n:usize,r:u8,low:bool)->Sample{
    let area=(2*r as usize+1).pow(2);let ol=OwnerLimits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+MAX_BYTES};
    let mut s=Game::load(reg,fa,ol,Format::Mcc1,&refs(initial),match case{"shift"=>[15.5,1.01,8.5],"interior"=>[8.5,1.01,8.5],"seam_edit"=>[13.5,1.01,8.5],"low_edit"=>[-23.5,1.01,-23.5],_=>[15.5,1.01,15.5]}).unwrap();
    s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();s.select(7).unwrap();
    let to_b=refs(there);let to_a=refs(back);
    let mut path=Path::new(mode,area,low);if case!="cold"{fb.begin();path.draw(&s,p);unsafe{glFinish()};}
    let mut work=Work::default();
    let start=cpu();let w=Instant::now();
    for i in 0..n{
        match case{
            "edit"|"interior"|"seam_edit"|"low_edit"=>assert!(s.step(0.,0.,0.,0.,0.,if i%2==0{2}else{1}).unwrap()),
            "seam"=>{s.step(0.1,0.,if i%8<4{1.}else{-1.},0.,0.,0).unwrap();assert!(s.clear_body());},
            "shift"=>{let (f,r)=if i%2==0{(fb_frame,&to_b)}else{(fa,&to_a)};s.move_window(f.center(),MoveMode::KeepPose,Format::Mcc1,r).unwrap();},
            _=>{s.step(0.,0.,0.,0.,0.,0).unwrap();},
        }
        fb.begin();work.add(path.draw(&s,p));unsafe{glFinish()};
    }
    black_box(&work);let wall=w.elapsed().as_nanos();let cpu=cpu()-start;
    let (cpu_mesh,gpu_payload,meta,index)=path.mem();let pixels=fb.snapshot();let digest=digest(&pixels,&s,r);
    path.destroy();
    Sample{cpu,wall,digest,work,cpu_mesh,gpu_payload,meta,index}
}
fn main(){unsafe{
    let reg=registry();let p=Palette::new(&reg).unwrap();
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);
    assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surface=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surface.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
    assert_ne!(eglMakeCurrent(d,surface,surface,ctx),0);
    let fb=Offscreen::new();
    println!("case,radius,pair,order,frames,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,a_rebuild,b_rebuild,a_upload,b_upload,a_draws,b_draws,a_hits,b_hits,a_cpu_mesh,b_cpu_mesh,a_gpu,b_gpu,a_meta,b_meta,index_bytes,digest");
    for(case,r,n,low)in [("cold",2,1,false),("stable",1,8,false),("stable",2,8,false),("stable",3,8,false),("interior",2,8,false),("seam_edit",2,8,false),("shift",2,4,false),("shift",3,4,false),("low_stable",2,8,true),("low_edit",2,8,true)]{
        let fa=Frame::new(Key{x:-1,z:-1},r,0).unwrap();let ff=Frame::new(Key{x:0,z:-1},r,0).unwrap();
        let anchor=fa.anchor();
        let initial=if case=="interior"||case=="seam_edit"||case=="low_edit"{
            let(target,z)=match case{"interior"=>(12,8),"seam_edit"=>(17,8),_=>(-20,-24)};
            inputs(&reg,None,fa,r,Format::Mcc1,|x,y,zz|if y==0{3}else if y==2&&x==anchor[0]+target&&zz==anchor[2]+z{3}else{0})
        }else{inputs(&reg,None,fa,r,Format::Mcc1,shape)};
        let there=inputs(&reg,Some(fa),ff,r,Format::Mcc1,shape);let back=inputs(&reg,Some(ff),fa,r,Format::Mcc1,shape);
        let run=|mode|sample(&fb,&reg,&p,fa,ff,&initial,&there,&back,case,mode,n,r,low);
        let _=run("base");let _=run("index");
        for i in 0..12{
            let(a,b,order)=if i%2==0{(run("base"),run("index"),"AB")}else{let b=run("index");(run("base"),b,"BA")};
            assert_eq!(a.digest,b.digest,"actual pixel/state digest {case} r{r}");
            assert_eq!(a.work.rebuild,b.work.rebuild);assert_eq!(a.work.uploads,b.work.uploads);assert_eq!(a.work.hits,b.work.hits);assert_eq!(a.work.draws,b.work.draws);
            assert_eq!(a.cpu_mesh,b.cpu_mesh);assert_eq!(a.gpu_payload,b.gpu_payload);assert_eq!(a.meta,b.meta);assert_eq!(a.index,0);
            println!("{case},{r},{i},{order},{n},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",a.cpu,b.cpu,a.wall,b.wall,a.work.rebuild,b.work.rebuild,a.work.uploads,b.work.uploads,a.work.draws,b.work.draws,a.work.hits,b.work.hits,a.cpu_mesh,b.cpu_mesh,a.gpu_payload,b.gpu_payload,a.meta,b.meta,b.index,b.digest);
        }
    }
    fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surface),0);assert_ne!(eglTerminate(d),0);
}}
