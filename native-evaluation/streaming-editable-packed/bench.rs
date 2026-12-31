// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
mod fixture;
use owner::Registry;use section_play::{Session,MoveMode};
use renderer::{SectionRenderer as Float,Limits,Work,Memory};
use compact_renderer::SectionRenderer as Packed;
use std::{time::Instant,hint::black_box,ffi::c_long};
include!("../unified-slot-game/egl_helpers.rs");
const L:Limits=Limits{max_sections:9,max_cache_entries:9,max_cached_bytes:2*1024*1024,max_scratch_vertices:mesh::MAX_SECTION_VERTICES};
type Game<'r>=Session<'r,true>;
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut ts=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut ts)},0);ts.sec as u64*1_000_000_000+ts.ns as u64}
enum Path{Float(Float),Pack(Packed)}
impl Path{
    fn new(pack:bool,equal:bool,p:&compact_mesh::Palette)->Self{
        if pack{Self::Pack(Packed::new(Limits{max_cached_bytes:if equal{L.max_cached_bytes/6}else{L.max_cached_bytes},..L},p).unwrap())}
        else{Self::Float(Float::new(L).unwrap())}
    }
    fn draw(&mut self,s:&Game<'_>,p:&mesh::Palette,cp:&compact_mesh::Palette)->Work{match self{Self::Float(r)=>r.draw(s,p,W,H).unwrap(),Self::Pack(r)=>r.draw(s,cp,W,H).unwrap()}}
    fn memory(&self)->Memory{match self{Self::Float(r)=>r.memory(),Self::Pack(r)=>r.memory()}}
    fn destroy(&mut self){match self{Self::Float(r)=>r.destroy().unwrap(),Self::Pack(r)=>r.destroy().unwrap()}}
}
#[derive(Clone,Copy)]struct Timed{cpu:u64,wall:u128,work:Work,m:Memory}
struct Sample{frames:Vec<Timed>,pixels:Pixels,digest:u64,wire:Vec<u8>,edits:usize}
fn digest(s:&Game<'_>,pixels:&Pixels)->u64{
    let mut h=0xcbf29ce484222325u64;
    let mut feed=|b:u8|{h^=u64::from(b);h=h.wrapping_mul(0x100000001b3);};
    for &b in pixels.color.iter().chain(&pixels.depth){feed(b)}
    for &f in &s.global_position(){for b in f.to_bits().to_le_bytes(){feed(b)}}
    let(_,yaw,pitch,vertical)=s.pose();for f in [yaw,pitch,vertical]{for b in f.to_bits().to_le_bytes(){feed(b)}}
    let c=s.frame().center();for v in [c.x,c.z]{for b in v.to_le_bytes(){feed(b)}}
    for x in c.x-1..=c.x+1{for z in c.z-1..=c.z+1{
        let k=owner::Key{x,z};for id in s.view(k).unwrap().cells{for b in id.to_le_bytes(){feed(b)}}
        let e=s.entry(k).unwrap();for b in e.stamp.revision.to_le_bytes(){feed(b)}feed(u8::from(e.dirty));
    }}
    for b in s.delta_revision().to_le_bytes(){feed(b)}
    h
}
#[inline(never)]
fn sample(fb:&Offscreen,reg:&Registry,p:&mesh::Palette,cp:&compact_mesh::Palette,wire:&[u8],case:&str,pack:bool,equal:bool,n:usize)->Sample{
    let pose=if case=="sparse_edit"{fixture::SEAM}else{fixture::SPAWN};
    let(tmp,mut s)=fixture::open(reg,wire,pose);
    if case.ends_with("edit"){fixture::aim(&mut s,case=="sparse_edit");}
    let mut path=Path::new(pack,equal,cp);
    if case!="dense_cold"{fb.begin();path.draw(s.game(),p,cp);unsafe{glFinish()};}
    let mut frames=Vec::new();let mut edits=0;
    for i in 0..n{
        // Real original game mutation/preflight outside timed draw.
        match case{
            "sparse_edit"|"dense_edit"=>{let info=s.info();let receipt=s.edit_ray(info.live_revision,if i%2==0{2}else{1}).unwrap().unwrap();
                assert_eq!((receipt.before,receipt.after),if i%2==0{(0,7)}else{(7,0)});edits+=1;},
            "sparse_walk"=>{s.movement(0.05,if i%8<4{0.2}else{-0.2},0.35,0.015,-0.01,i%11==0).unwrap();},
            "dense_shift"=>{let c=if i%2==0{owner::Key{x:1_874_999,z:-1_874_999}}else{fixture::CENTER};
                s.move_window(c,MoveMode::Teleport(fixture::SPAWN)).unwrap();},
            _=>{},
        }
        let start=cpu();let wall=Instant::now();
        fb.begin();let work=black_box(path.draw(s.game(),p,cp));unsafe{glFinish()};
        let wall=wall.elapsed().as_nanos();let cpu=cpu()-start;
        frames.push(Timed{cpu,wall,work,m:path.memory()});
    }
    let pixels=fb.snapshot();let digest=digest(s.game(),&pixels);s.game().verify_resident().unwrap();
    path.destroy();
    if edits>0{fixture::save(&mut s);assert_eq!(s.info().last_verified_digest,durable::sha256(&tmp.primary()));}
    let wire=tmp.primary();fixture::close(s);
    Sample{frames,pixels,digest,wire,edits}
}
fn assert_sample(a:&Sample,b:&Sample,equal:bool){
    assert_eq!(a.digest,b.digest);assert_eq!(a.pixels.color,b.pixels.color);assert_eq!(a.pixels.depth,b.pixels.depth);
    assert_eq!(a.wire,b.wire);assert_eq!(a.edits,b.edits);
    for(aa,bb)in a.frames.iter().zip(&b.frames){
        let(mut x,y)=(aa.work,bb.work);assert_eq!(x.stats,y.stats);assert_eq!(x.draws,y.draws);
        assert_eq!(aa.m.entry_backing_bytes,bb.m.entry_backing_bytes);
        if equal{
            assert_eq!(x.upload_bytes,6*y.upload_bytes);x.upload_bytes=y.upload_bytes;assert_eq!(x,y);
            for(a,b)in[(aa.m.cached_gpu_payload,bb.m.cached_gpu_payload),(aa.m.transient_gpu_payload,bb.m.transient_gpu_payload),(aa.m.scratch_backing_bytes,bb.m.scratch_backing_bytes),(aa.m.peak_gpu_with_old_and_incoming,bb.m.peak_gpu_with_old_and_incoming)]{assert_eq!(a,b*6)}
        }
    }
}
fn main(){unsafe{
    let npairs:usize=std::env::args().nth(1).unwrap_or("8".into()).parse().unwrap();assert!((2..=32).contains(&npairs)&&npairs%2==0);
    let reg=fixture::reg();let p=mesh::Palette::new(&reg).unwrap();let cp=compact_mesh::Palette::new(&reg).unwrap();
    let sparse=fixture::wire(&reg,"checker",0);let dense=fixture::wire(&reg,"checker",16384);let dense_edit=fixture::wire(&reg,"checker",16382);
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];let mut cfg=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut cfg,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,cfg,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,cfg,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    let fb=Offscreen::new();
    println!("case,budget,pair,order,frame,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,known,deferred,a_draw,b_draw,a_rebuild,b_rebuild,a_hit,b_hit,a_upload,b_upload,a_cache,b_cache,a_transient,b_transient,a_scratch,b_scratch,a_gpu_old_new_peak,b_gpu_old_new_peak,a_scratch_peak,b_scratch_peak,a_entries,b_entries,metadata,digest");
    for(equal,budget)in[(true,"equal_vertices"),(false,"equal_bytes")]{
        for(case,wire,n)in[("sparse_stable",&sparse,16),("sparse_walk",&sparse,12),("sparse_edit",&sparse,8),("dense_cold",&dense,1),("dense_stable",&dense,4),("dense_edit",&dense_edit,4),("dense_shift",&dense,4)]{
            let run=|pack|sample(&fb,&reg,&p,&cp,wire,case,pack,equal,n);
            let a=run(false);let b=run(true);assert_sample(&a,&b,equal);
            for pair in 0..npairs{
                let(a,b,order)=if pair%2==0{(run(false),run(true),"AB")}else{let b=run(true);(run(false),b,"BA")};
                assert_sample(&a,&b,equal);
                for(i,(a1,b1))in a.frames.iter().zip(&b.frames).enumerate(){
                    let(a2,b2)=(a1.work,b1.work);let(am,bm)=(a1.m,b1.m);
                    println!("{case},{budget},{pair},{order},{i},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x}",a1.cpu,b1.cpu,a1.wall,b1.wall,a2.stats.known_faces,a2.stats.deferred_faces,a2.draws,b2.draws,a2.rebuilt,b2.rebuilt,a2.hits,b2.hits,a2.upload_bytes,b2.upload_bytes,am.cached_gpu_payload,bm.cached_gpu_payload,am.transient_gpu_payload,bm.transient_gpu_payload,am.scratch_backing_bytes,bm.scratch_backing_bytes,am.peak_gpu_with_old_and_incoming,bm.peak_gpu_with_old_and_incoming,am.peak_scratch_backing,bm.peak_scratch_backing,am.entries,bm.entries,am.entry_backing_bytes,a.digest);
                }
            }
        }
    }
    fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    eprintln!("PASS {npairs} AB/BA pairs each 14 workload/budget choices, all actual final RGBA8 + quantized D24/state/store byte equality");
}}
