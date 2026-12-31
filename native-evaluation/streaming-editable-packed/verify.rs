// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
mod fixture;
use owner::{Key,Registry};use section_play::{Session,MoveMode};
use renderer::{SectionRenderer as Float,Limits,Work,Memory};
use compact_renderer::SectionRenderer as Packed;
use world::Vertex;
include!("../unified-slot-game/egl_helpers.rs");
const L:Limits=Limits{max_sections:9,max_cache_entries:9,max_cached_bytes:2*1024*1024,max_scratch_vertices:mesh::MAX_SECTION_VERTICES};
type Game<'r>=Session<'r,true>;
struct Pair{a:Float,b:Packed,cp:compact_mesh::Palette,equal_vertices:bool}
impl Pair{
    fn new(reg:&Registry,cap:usize,equal_vertices:bool)->Self{
        let cp=compact_mesh::Palette::new(reg).unwrap();let a=Float::new(Limits{max_cached_bytes:cap,..L}).unwrap();let b=Packed::new(Limits{max_cached_bytes:if equal_vertices{cap/6}else{cap},..L},&cp).unwrap();Self{a,b,cp,equal_vertices}
    }
    fn destroy(&mut self){self.a.destroy().unwrap();self.b.destroy().unwrap();}
    fn work_exact(&self,mut a:Work,b:Work){
        assert_eq!(a.stats,b.stats);assert_eq!(a.draws,b.draws);
        let am=self.a.memory();let bm=self.b.memory();
        assert_eq!(am.entry_backing_bytes,bm.entry_backing_bytes);
        assert_eq!(am.scratch_backing_bytes,bm.scratch_backing_bytes*6);
        assert!(am.peak_gpu_with_old_and_incoming<=L.max_cached_bytes+2*L.max_scratch_vertices*24);
        assert!(bm.peak_gpu_with_old_and_incoming<=L.max_cached_bytes+2*L.max_scratch_vertices*4);
        assert_eq!(bm.palette_uniform_source_bytes,576);
        if self.equal_vertices{assert_eq!(a.upload_bytes,b.upload_bytes*6);a.upload_bytes=b.upload_bytes;assert_eq!(a,b);
            for(a,b)in[(am.cached_gpu_payload,bm.cached_gpu_payload),(am.transient_gpu_payload,bm.transient_gpu_payload),(am.peak_gpu_with_old_and_incoming,bm.peak_gpu_with_old_and_incoming),(am.peak_scratch_backing,bm.peak_scratch_backing)]{assert_eq!(a,b*6)}
        }
    }
}
fn vertices(s:&Game<'_>,reg:&Registry,p:&mesh::Palette,cp:&compact_mesh::Palette)->usize{
    let c=s.frame().center();let mut a=Vec::new();let mut b=Vec::new();let mut n=0;
    for x in c.x-1..=c.x+1{for z in c.z-1..=c.z+1{
        let k=Key{x,z};
        let(asig,ast)=mesh::build(s,p,k,&mut a,mesh::MAX_SECTION_VERTICES).unwrap();let(bsig,bst)=compact_mesh::build(s,cp,k,&mut b,mesh::MAX_SECTION_VERTICES).unwrap();
        assert_eq!(asig,bsig);assert_eq!(ast,bst);assert_eq!(a.len(),b.len());
        let(decoded,st)=reference::section(s,reg,k);assert_eq!(st,ast);reference::exact(&a,&decoded);
        for(v,c)in a.iter().zip(&b){let c=c.decode(cp).unwrap();assert_eq!(v.position.map(f32::to_bits),c.position.map(f32::to_bits));assert_eq!(v.color.map(f32::to_bits),c.color.map(f32::to_bits));}
        n+=a.len();
        if !a.is_empty(){let mut small=Vec::new();assert!(compact_mesh::build(s,cp,k,&mut small,1).is_err());assert!(small.is_empty())}
    }}
    n
}
fn check_frame(fb:&Offscreen,flat:&mut render::Renderer,pair:&mut Pair,s:&Game<'_>,p:&mesh::Palette,reg:&Registry,revision:&mut u64,label:&str)->(Work,Work){
    let(verts,st)=reference::flat(s,reg);*revision+=1;
    fb.begin();flat.draw(&verts,*revision,&s.view_projection(W as f32/H as f32)).unwrap();let expected=fb.snapshot();
    let(a,b,pa,pb)=if *revision%2==0{
        fb.begin();let a=pair.a.draw(s,p,W,H).unwrap();let pa=fb.snapshot();
        fb.begin();let b=pair.b.draw(s,&pair.cp,W,H).unwrap();let pb=fb.snapshot();(a,b,pa,pb)
    }else{
        fb.begin();let b=pair.b.draw(s,&pair.cp,W,H).unwrap();let pb=fb.snapshot();
        fb.begin();let a=pair.a.draw(s,p,W,H).unwrap();let pa=fb.snapshot();(a,b,pa,pb)
    };
    assert_eq!(expected.color,pa.color,"actual float RGBA {label}");assert_eq!(expected.depth,pa.depth,"actual float quantized D24 {label}");
    assert_eq!(pa.color,pb.color,"packed RGBA {label}");assert_eq!(pa.depth,pb.depth,"packed D24 {label}");
    assert_eq!(a.stats,st);pair.work_exact(a,b);
    let am=pair.a.memory();let bm=pair.b.memory();
    println!("frame,{label},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",a.stats.known_faces,a.stats.deferred_faces,a.draws,b.draws,a.rebuilt,b.rebuilt,a.hits,b.hits,a.upload_bytes,b.upload_bytes,am.cached_gpu_payload,bm.cached_gpu_payload,am.transient_gpu_payload,bm.transient_gpu_payload,am.scratch_backing_bytes,bm.scratch_backing_bytes,am.peak_gpu_with_old_and_incoming,bm.peak_gpu_with_old_and_incoming,am.peak_scratch_backing,bm.peak_scratch_backing,*revision,pair.equal_vertices);
    (a,b)
}
fn main(){unsafe{
    let reg=fixture::reg();let p=mesh::Palette::new(&reg).unwrap();let cp=compact_mesh::Palette::new(&reg).unwrap();
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];let mut cfg=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut cfg,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,cfg,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,cfg,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    let fb=Offscreen::new();let mut flat=render::Renderer::new().unwrap();flat.resize(W,H);let mut rev=0;let mut exact_vertices=0;
    println!("kind,label,known,deferred,a_draw,b_draw,a_rebuild,b_rebuild,a_hit,b_hit,a_upload,b_upload,a_cache,b_cache,a_transient,b_transient,a_scratch,b_scratch,a_gpu_old_new_peak,b_gpu_old_new_peak,a_scratch_peak,b_scratch_peak,revision,equal_vertices");
    for equal in [true,false]{
        for(case,count,pose)in[("checker",16384,fixture::SPAWN),("checker-edit",16382,fixture::SPAWN),("sparse",0,fixture::SEAM),("empty",2048,fixture::SPAWN),("solid",8192,fixture::SPAWN)]{
            let kind=if case=="checker-edit"{"checker"}else if case=="sparse"{"checker"}else{case};
            let wire=fixture::wire(&reg,kind,count);let (tmp,mut s)=fixture::open(&reg,&wire,pose);
            fixture::aim(&mut s,case=="sparse");
            let mut pair=Pair::new(&reg,L.max_cached_bytes,equal);
            exact_vertices+=vertices(s.game(),&reg,&p,&cp);
            check_frame(&fb,&mut flat,&mut pair,s.game(),&p,&reg,&mut rev,&format!("{case}-cold"));
            check_frame(&fb,&mut flat,&mut pair,s.game(),&p,&reg,&mut rev,&format!("{case}-warm"));
            if case=="checker"{
                let before=s.info();assert!(s.edit_ray(before.live_revision,2).is_err(),"full-cap new actual ray edit refused");
                assert_eq!(s.info(),before);s.game().verify_resident().unwrap();
                check_frame(&fb,&mut flat,&mut pair,s.game(),&p,&reg,&mut rev,&format!("{case}-budget-refusal"));
            }
            if case=="sparse"||case=="checker-edit"{
                let mut first=None;
                for i in 0..4{
                    let info=s.info();let receipt=s.edit_ray(info.live_revision,if i%2==0{2}else{1}).unwrap().unwrap();
                    assert_eq!((receipt.before,receipt.after),if i%2==0{(0,7)}else{(7,0)});
                    if let Some(old)=first{assert_eq!(receipt.key,old)}else{first=Some(receipt.key)}
                    exact_vertices+=vertices(s.game(),&reg,&p,&cp);
                    check_frame(&fb,&mut flat,&mut pair,s.game(),&p,&reg,&mut rev,&format!("{case}-edit{i}"));
                }
                assert!(s.info().live_revision>s.info().saved_revision);
                assert!(s.move_window(Key{x:0,z:-1},MoveMode::KeepPose).is_err());
                fixture::save(&mut s);assert_eq!(s.info().last_verified_digest,durable::sha256(&tmp.primary()));
            }
            // Explicit far signed shift actual clean durable controller,
            // no hidden save; exact same generated far then return.
            s.move_window(Key{x:1_874_999,z:-1_874_999},MoveMode::Teleport(fixture::SPAWN)).unwrap();
            exact_vertices+=vertices(s.game(),&reg,&p,&cp);
            check_frame(&fb,&mut flat,&mut pair,s.game(),&p,&reg,&mut rev,&format!("{case}-far"));
            s.move_window(fixture::CENTER,MoveMode::Teleport(pose)).unwrap();
            exact_vertices+=vertices(s.game(),&reg,&p,&cp);
            check_frame(&fb,&mut flat,&mut pair,s.game(),&p,&reg,&mut rev,&format!("{case}-return"));
            pair.destroy();fixture::close(s);
            // Actual authoritative fresh reopen after edits, geometry
            // revalidated, not synthetic clean acknowledgement.
            if case=="sparse"||case=="checker-edit"{
                let reopened=durable::DurableSession::open(tmp.fd(),&reg,section_play::Frame::new(fixture::CENTER,1,0).unwrap(),fixture::OL,fixture::dl(),fixture::SEED,fixture::ID,pose).unwrap();
                let mut pair=Pair::new(&reg,0,true);exact_vertices+=vertices(reopened.game(),&reg,&p,&cp);
                check_frame(&fb,&mut flat,&mut pair,reopened.game(),&p,&reg,&mut rev,&format!("{case}-reopen-zero-cache"));pair.destroy();fixture::close(reopened);
            }
        }
    }
    // Directed owner context rejection with original same renderer scope.
    let wire=fixture::wire(&reg,"checker",0);let(_tmp,s)=fixture::open(&reg,&wire,fixture::SPAWN);
    let mut pair=Pair::new(&reg,L.max_cached_bytes,false);check_frame(&fb,&mut flat,&mut pair,s.game(),&p,&reg,&mut rev,"context-before");
    let am=pair.a.memory();let bm=pair.b.memory();
    let other=eglCreateContext(d,cfg,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!other.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,other),0);
    assert!(pair.a.draw(s.game(),&p,W,H).is_err());assert!(pair.b.draw(s.game(),&pair.cp,W,H).is_err());assert!(pair.a.destroy().is_err());assert!(pair.b.destroy().is_err());
    assert_eq!(pair.a.memory(),am);assert_eq!(pair.b.memory(),bm);
    assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);assert_ne!(eglDestroyContext(d,other),0);
    check_frame(&fb,&mut flat,&mut pair,s.game(),&p,&reg,&mut rev,"context-restored");pair.destroy();fixture::close(s);
    let(_tmp,s)=fixture::open(&reg,&wire,fixture::SPAWN);
    let mut tiny=Packed::new(Limits{max_scratch_vertices:6,..L},&cp).unwrap();fb.begin();assert!(tiny.draw(s.game(),&cp,W,H).is_err());tiny.destroy().unwrap();fixture::close(s);
    flat.destroy();fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    eprintln!("PASS {rev} actual RGBA8 + quantized D24 exact frames {} pixels (both formats and independent flat), {exact_vertices} exact ordered decoded vertices, actual durable max checker/low budget/seam ray edits/save/reopen/far/owner context guards",rev*(W*H)as u64);
}}
