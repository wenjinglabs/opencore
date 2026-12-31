// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use renderer::{SectionRenderer,Limits};
use owner::{Key,Format,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame,MoveMode};
use mesh::{Palette,MAX_SECTION_VERTICES};
use fixtures::{registry,inputs,refs};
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
#[derive(Default,Clone,Copy)]struct Work{rebuild:usize,uploads:usize,draws:usize,hits:usize,refresh:usize,checked:usize,captured:usize,cold_checks:usize}
impl Work{fn add(&mut self,b:Work){self.rebuild+=b.rebuild;self.uploads+=b.uploads;self.draws+=b.draws;self.hits+=b.hits;self.refresh+=b.refresh;self.checked+=b.checked;self.captured+=b.captured;self.cold_checks+=b.cold_checks;}}
enum Path{Base(SectionRenderer),Cert(cert_renderer::SectionRenderer),Split(split_renderer::SectionRenderer)}
impl Path{
    fn new(mode:&str,low:bool)->Self{
        let l=if low{LOW}else{RICH};
        match mode{"base"=>Self::Base(SectionRenderer::new(l).unwrap()),"cert"=>Self::Cert(cert_renderer::SectionRenderer::new(l).unwrap()),_=>Self::Split(split_renderer::SectionRenderer::new(l).unwrap())}
    }
    fn draw(&mut self,s:&Game<'_>,p:&Palette)->Work{
        match self {
            Self::Base(r)=>{let w=r.draw(s,p,W,H).unwrap();Work{rebuild:w.rebuilt,uploads:w.upload_bytes,draws:w.draws,hits:w.hits,..Work::default()}},
            Self::Cert(r)=>{let w=r.draw(s,p,W,H).unwrap();Work{rebuild:w.work.rebuilt,uploads:w.work.upload_bytes,draws:w.work.draws,hits:w.work.hits,refresh:w.refreshed,checked:w.checked_borders,captured:w.captured_borders,cold_checks:0}},
            Self::Split(r)=>{let w=r.draw(s,p,W,H).unwrap();Work{rebuild:w.work.rebuilt,uploads:w.work.upload_bytes,draws:w.work.draws,hits:w.work.hits,refresh:w.refreshed,checked:w.checked_borders,captured:w.captured_borders,cold_checks:w.cold_checks}},
        }
    }
    fn mem(&self)->(usize,usize,usize,usize,usize){
        let(m,hot,cold)=match self{
            Self::Base(r)=>{let m=r.memory();(m,m.entry_backing_bytes,0)},
            Self::Cert(r)=>{let m=r.memory();(m,m.entry_backing_bytes,0)},
            Self::Split(r)=>{let m=r.memory();let(h,c)=r.metadata();(m,h,c)},
        };
        (m.scratch_backing_bytes,m.cached_gpu_payload+m.transient_gpu_payload,m.entry_backing_bytes,hot,cold)
    }
    fn destroy(&mut self){match self{Self::Base(r)=>r.destroy().unwrap(),Self::Cert(r)=>r.destroy().unwrap(),Self::Split(r)=>r.destroy().unwrap()}}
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
struct Sample{cpu:u64,wall:u128,digest:u64,work:Work,cpu_mesh:usize,gpu_payload:usize,meta:usize,hot:usize,cold:usize}
#[inline(never)]fn sample(fb:&Offscreen,reg:&owner::Registry,p:&Palette,fa:Frame,fb_frame:Frame,
    initial:&[(Key,Vec<u8>)],there:&[(Key,Vec<u8>)],back:&[(Key,Vec<u8>)],case:&str,mode:&str,n:usize,low:bool)->Sample{
    let mut s=Game::load(reg,fa,OL,Format::Mcc1,&refs(initial),match case{"shift"=>[15.5,1.01,8.5],"interior"=>[8.5,1.01,8.5],"seam_edit"=>[13.5,1.01,8.5],"low_edit"=>[-23.5,1.01,-23.5],_=>[15.5,1.01,15.5]}).unwrap();
    s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();s.select(7).unwrap();
    let to_b=refs(there);let to_a=refs(back);
    let mut path=Path::new(mode,low);if case!="cold"{fb.begin();path.draw(&s,p);unsafe{glFinish()};}
    let mut work=Work::default();
    let start=cpu();let w=Instant::now();
    for i in 0..n{
        match case{
            "edit"|"interior"|"seam_edit"|"low_edit"=>assert!(s.step(0.,0.,0.,0.,0.,if i%2==0{2}else{1}).unwrap()),
            "walk"=>{s.step(0.1,0.,if i%8<4{1.}else{-1.},0.,0.,0).unwrap();assert!(s.clear_body());},
            "shift"=>{let (f,r)=if i%2==0{(fb_frame,&to_b)}else{(fa,&to_a)};s.move_window(f.center(),MoveMode::KeepPose,Format::Mcc1,r).unwrap();},
            _=>{s.step(0.,0.,0.,0.,0.,0).unwrap();},
        }
        fb.begin();work.add(path.draw(&s,p));unsafe{glFinish()};
    }
    black_box(&work);let wall=w.elapsed().as_nanos();let cpu=cpu()-start;
    let (cpu_mesh,gpu_payload,meta,hot,cold)=path.mem();let pixels=fb.snapshot();let digest=digest(&pixels,&s);
    path.destroy();
    Sample{cpu,wall,digest,work,cpu_mesh,gpu_payload,meta,hot,cold}
}
fn main(){unsafe{
    let reg=registry();let p=Palette::new(&reg).unwrap();
    let fa=Frame::new(Key{x:-1,z:-1},R,0).unwrap();let ff=Frame::new(Key{x:0,z:-1},R,0).unwrap();
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);
    assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surface=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surface.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
    assert_ne!(eglMakeCurrent(d,surface,surface,ctx),0);
    let fb=Offscreen::new();
    println!("case,triplet,order,frames,arm,cpu_ns,wall_ns,rebuild,refresh,checked,captured,cold_checks,uploads,draws,hits,cpu_mesh,gpu,meta,hot,cold,digest");
    let orders=[[0,1,2],[2,1,0],[1,0,2],[2,0,1],[0,2,1],[1,2,0]];
    let names=["base","cert","split"];
    for(case,n,low)in [("cold",1,false),("stable",8,false),("interior",8,false),("seam_edit",8,false),("edit",8,false),("walk",8,false),("shift",4,false),("low_stable",8,true),("low_edit",8,true)]{
        let anchor=fa.anchor();
        let initial=if case=="interior"||case=="seam_edit"||case=="low_edit"{
            let(target,z)=match case{"interior"=>(12,8),"seam_edit"=>(17,8),_=>(-20,-24)};
            inputs(&reg,None,fa,R,Format::Mcc1,|x,y,zz|if y==0{3}else if y==2&&x==anchor[0]+target&&zz==anchor[2]+z{3}else if y==2&&x==anchor[0]-16&&zz==anchor[2]-16{8}else{0})
        }else{inputs(&reg,None,fa,R,Format::Mcc1,shape)};
        let there=inputs(&reg,Some(fa),ff,R,Format::Mcc1,shape);let back=inputs(&reg,Some(ff),fa,R,Format::Mcc1,shape);
        let run=|i:usize|sample(&fb,&reg,&p,fa,ff,&initial,&there,&back,case,names[i],n,low);
        for i in 0..3{let _=run(i);}
        for i in 0..12{
            let order=orders[i%6];let mut tests:[Option<Sample>;3]=[None,None,None];
            for j in order{tests[j]=Some(run(j));}
            let [Some(a),Some(b),Some(c)]=tests else{unreachable!()};
            assert_eq!(a.digest,b.digest);assert_eq!(b.digest,c.digest);
            assert_eq!(a.work.draws,b.work.draws);assert_eq!(b.work.draws,c.work.draws);
            assert_eq!(b.work.rebuild,c.work.rebuild);assert_eq!(b.work.refresh,c.work.refresh);assert_eq!(b.work.checked,c.work.checked);
            assert_eq!(b.work.captured,c.work.captured);assert_eq!(b.work.uploads,c.work.uploads);assert_eq!(b.work.hits,c.work.hits);
            assert_eq!(b.gpu_payload,c.gpu_payload);assert_eq!(b.cpu_mesh,c.cpu_mesh);assert_eq!(b.meta,c.meta);
            assert_eq!(c.hot,a.meta);assert_eq!(c.hot+c.cold,c.meta);
            assert_eq!(c.cold,if low{2*256}else{AREA*256});
            if !low{
                assert_eq!(a.work.rebuild,b.work.rebuild+b.work.refresh);assert_eq!(a.work.hits+b.work.refresh,b.work.hits);
                assert!(a.work.uploads>=b.work.uploads);assert_eq!(a.gpu_payload,b.gpu_payload);
            }
            if case=="stable"||case=="walk"{assert_eq!(c.work.cold_checks,0);}
            if case=="interior"{assert_eq!((a.work.rebuild,b.work.rebuild,b.work.refresh),(5*n,n,4*n));}
            if case=="seam_edit"{assert_eq!((a.work.rebuild,b.work.rebuild,b.work.refresh),(5*n,2*n,3*n));}
            let label=order.map(|j|["A","B","C"][j]).join("");
            for (j,s) in [a,b,c].into_iter().enumerate(){
                println!("{case},{i},{label},{n},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",names[j],s.cpu,s.wall,
                    s.work.rebuild,s.work.refresh,s.work.checked,s.work.captured,s.work.cold_checks,s.work.uploads,s.work.draws,s.work.hits,s.cpu_mesh,s.gpu_payload,s.meta,s.hot,s.cold,s.digest);
            }
        }
    }
    fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surface),0);assert_ne!(eglTerminate(d),0);
}}
