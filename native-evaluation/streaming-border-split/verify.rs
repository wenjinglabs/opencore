// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
#[path="../voxel-opt/native/render.rs"]mod render;
#[path="../streaming-playable-host/reference.rs"]mod reference;
use renderer::{SectionRenderer as BaseRenderer,Limits};
use render::Renderer;
use owner::{Key,Format,HOT_BYTES,Limits as OwnerLimits,codec::MAX_BYTES,residency::MAX_COORD};
use section_play::{Session,Frame,MoveMode,Access};
use mesh::{Palette,MAX_SECTION_VERTICES,Stats};
use fixtures::{registry,inputs,refs};
use world::Vertex;
include!("../unified-slot-game/egl_helpers.rs");
const RADIUS:u8=2;
const AREA:usize=25;
const OL:OwnerLimits=OwnerLimits{max_owned_payloads:51,max_owned_payload_bytes:50*HOT_BYTES+MAX_BYTES};
const RICH:Limits=Limits{max_sections:AREA,max_cache_entries:AREA,max_cached_bytes:4*1024*1024,max_scratch_vertices:MAX_SECTION_VERTICES};
const LOW:Limits=Limits{max_sections:AREA,max_cache_entries:2,max_cached_bytes:96*1024,max_scratch_vertices:MAX_SECTION_VERTICES};
fn shape(x:i32,y:i32,z:i32)->usize{
    if y==0{return 1+((x.div_euclid(16)^z.div_euclid(16)).unsigned_abs()as usize%6)}
    if y==2&&x==3&&z==-1{return 3} // deliberate ray target across signed seam
    if x==7&&z==7&&(1..=3).contains(&y){return 8} // unsupported storage barrier
    if y==1&&(x.wrapping_mul(7)^z.wrapping_mul(19))&127==0{return 7}
    0
}
fn shape_far(x:i32,y:i32,z:i32)->usize{
    if y==0{return 3}
    if y==1&&(x.rem_euclid(16)==3||z.rem_euclid(16)==5){return 4}
    if y==2&&x.rem_euclid(16)==3&&z.rem_euclid(16)==5{return 7}
    0
}
type Game<'r>=Session<'r,true>;
fn geometry(s:&Game<'_>,reg:&owner::Registry,p:&Palette)->usize{
    let r=mesh::window_radius(s,49).unwrap();let c=s.frame().center();let mut count=0;let mut out=Vec::new();
    for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{
        let k=Key{x,z};let(b,st)=reference::section(s,reg,k);
        let(sig,stats)=mesh::build(s,p,k,&mut out,MAX_SECTION_VERTICES).unwrap();
        assert_eq!(sig,mesh::signature(s,p,k).unwrap());assert_eq!(st,stats);
        reference::exact(&b,&out);count+=out.len();
    }}count
}
fn signatures(s:&Game<'_>,p:&Palette)->Vec<mesh::Signature>{
    let r=mesh::window_radius(s,49).unwrap();let c=s.frame().center();let mut out=Vec::new();
    for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{out.push(mesh::signature(s,p,Key{x,z}).unwrap())}}
    out
}
use std::collections::BTreeMap;
struct OracleEntry{cert:certificate::Certificate,vertices:Vec<Vertex>,stats:Stats}
struct SectionRenderer{
    base:BaseRenderer,cert:cert_renderer::SectionRenderer,split:split_renderer::SectionRenderer,alignment_checks:usize,
    oracle:BTreeMap<(i32,i32),OracleEntry>,
    checked_vertices:usize,verified_refresh:usize,rich:bool,last:cert_renderer::CertWork,
}
impl SectionRenderer{
    fn new(l:Limits)->Result<Self,&'static str>{Ok(Self{base:BaseRenderer::new(l)?,cert:cert_renderer::SectionRenderer::new(l)?,split:split_renderer::SectionRenderer::new(l)?,alignment_checks:0,
        oracle:BTreeMap::new(),checked_vertices:0,verified_refresh:0,rich:l.max_cache_entries==l.max_sections,last:Default::default()})}
    fn memory(&self)->renderer::Memory{self.base.memory()}
    fn destroy(&mut self)->Result<(),&'static str>{self.base.destroy()?;self.cert.destroy()?;self.split.destroy()}
    fn draw(&mut self,s:&Game<'_>,p:&Palette,w:i32,h:i32)->Result<renderer::Work,&'static str>{
        let a=self.base.draw(s,p,w,h)?;let b=self.cert.draw(s,p,w,h)?;let c=self.split.draw(s,p,w,h)?;compare_split(b,c);
        assert_eq!(a.stats,b.work.stats);assert_eq!(a.draws,b.work.draws);Ok(a)
    }
    fn oracle(&mut self,s:&Game<'_>,p:&Palette)->usize{
        let r=mesh::window_radius(s,49).unwrap();
        let center=s.frame().center();let mut next=BTreeMap::new();let mut reused=0;
        for x in center.x-r..=center.x+r{for z in center.z-r..=center.z+r{
            let k=Key{x,z};let mut vertices=Vec::new();
            let(sig,stats)=mesh::build(s,p,k,&mut vertices,MAX_SECTION_VERTICES).unwrap();
            if let Some(mut old)=self.oracle.remove(&(x,z)){
                let changed=*old.cert.signature()!=sig;
                let check=old.cert.refresh_session(s,p).unwrap();
                if check.reusable&&changed{
                    reference::exact(&old.vertices,&vertices);assert_eq!(old.stats,stats);
                    self.checked_vertices+=vertices.len();self.verified_refresh+=1;reused+=1;
                }
            }
            let(cert,_)=certificate::Certificate::capture_session(s,p,&sig).unwrap();
            next.insert((x,z),OracleEntry{cert,vertices,stats});
        }}
        self.oracle=next;reused
    }
}
fn compare_split(b:cert_renderer::CertWork,c:split_renderer::SplitWork){
    assert_eq!(b.work,c.work);assert_eq!(b.refreshed,c.refreshed);assert_eq!(b.checked_borders,c.checked_borders);assert_eq!(b.captured_borders,c.captured_borders);
    if b.work.rebuilt==0&&b.refreshed==0{assert_eq!(c.cold_checks,0);}
}
fn compare(fb:&Offscreen,original:&mut Renderer,stream:&mut SectionRenderer,
           s:&Game<'_>,reg:&owner::Registry,p:&Palette,rev:&mut u64,label:&str)->renderer::Work{
    let (flat,stats)=reference::flat(s,reg);*rev+=1;
    fb.begin();original.draw(&flat,*rev,&s.view_projection(W as f32/H as f32)).unwrap();let expected=fb.snapshot();
    // Cycle all three actual cache paths; each retains independent buffers
    // and receives the same immutable current world and offscreen context.
    let order=match *rev%3{0=>[0,1,2],1=>[1,2,0],_=>[2,0,1]};
    let (mut a,mut b,mut c)=(None,None,None);
    for path in order{
        fb.begin();
        match path{
            0=>a=Some(stream.base.draw(s,p,W,H).unwrap()),
            1=>b=Some(stream.cert.draw(s,p,W,H).unwrap()),
            _=>c=Some(stream.split.draw(s,p,W,H).unwrap()),
        }
        let pixel=fb.snapshot();
        assert_eq!(expected.color,pixel.color,"path{path} color {label}");
        assert_eq!(expected.depth,pixel.depth,"path{path} depth {label}");
    }
    let(a,b,c)=(a.unwrap(),b.unwrap(),c.unwrap());
    assert_eq!(a.stats,stats);assert_eq!(a.stats,b.work.stats);assert_eq!(a.draws,b.work.draws);compare_split(b,c);
    let expected_refresh=stream.oracle(s,p);
    if stream.rich{
        assert_eq!(expected_refresh,b.refreshed);assert_eq!(a.rebuilt,b.work.rebuilt+b.refreshed);
        assert_eq!(a.hits+b.refreshed,b.work.hits);assert!(a.upload_bytes>=b.work.upload_bytes);
    }
    let(am,bm,cm)=(stream.base.memory(),stream.cert.memory(),stream.split.memory());
    assert_eq!(bm,cm);
    let(hot,cold)=stream.split.metadata();
    assert_eq!(hot,am.entry_backing_bytes);assert_eq!(hot+cold,bm.entry_backing_bytes);
    assert_eq!(cold,256*(am.entry_backing_bytes/336));
    let verified=stream.split.verify_alignment(s,p).unwrap();assert_eq!(verified,cm.entries);stream.alignment_checks+=verified;
    stream.last=b;
    println!("frame,{label},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",a.rebuilt,b.work.rebuilt,c.work.rebuilt,b.refreshed,a.hits,b.work.hits,a.evictions,b.work.evictions,b.checked_borders,b.captured_borders,c.cold_checks,a.draws,a.upload_bytes,b.work.upload_bytes,hot,cold);
    a
}
fn clean(s:&mut Game<'_>){
    // Explicit synthetic readback for test only. No durable file claim.
    let c=s.frame().center();
    for x in c.x-i32::from(RADIUS)..=c.x+i32::from(RADIUS){for z in c.z-i32::from(RADIUS)..=c.z+i32::from(RADIUS){
        let e=s.entry(Key{x,z}).unwrap();if e.dirty{let b=s.snapshot(e.stamp).unwrap();s.acknowledge_verified(e.stamp,b.bytes()).unwrap();}
    }}
}
fn main(){unsafe{
    let reg=registry();let p=Palette::new(&reg).unwrap();
    let f=Frame::new(Key{x:-1,z:-1},RADIUS,0).unwrap();let source=inputs(&reg,None,f,RADIUS,Format::Mcc1,shape);
    let mut s=Game::load(&reg,f,OL,Format::Mcc1,&refs(&source),[15.5,1.01,15.5]).unwrap();
    s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();
    let mut vertex_oracle=geometry(&s,&reg,&p);let mut frames=0;
    // Two signed sections containing identical local cells but unknown outside
    // faces: all-solid uniform should not fabricate exterior air.
    let uniform=inputs(&reg,None,f,RADIUS,Format::Mcc1,|_,y,_|if y==0{3}else{0});
    let flat_session=Game::load(&reg,f,OL,Format::Mcc1,&refs(&uniform),[8.5,1.01,8.5]).unwrap();
    vertex_oracle+=geometry(&flat_session,&reg,&p);
    let (_,flat_stats)=reference::flat(&flat_session,&reg);
    assert!(flat_stats.deferred_faces>0&&flat_stats.known_faces>0);
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);
    assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
    assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    let gl=glGetString(0x1f01);assert!(!gl.is_null());println!("GL_RENDERER,{}",std::ffi::CStr::from_ptr(gl.cast()).to_string_lossy());
    let fb=Offscreen::new();let mut original=Renderer::new().unwrap();original.resize(W,H);
    let mut stream=SectionRenderer::new(RICH).unwrap();let mut rev=0;
    let first=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,"initial");
    assert_eq!(first.rebuilt,AREA);assert_eq!(first.hits,0);assert!(first.stats.unsupported_cells>0&&first.stats.deferred_faces>0);
    assert_eq!(stream.memory().entries,AREA);frames+=1;
    let stable=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,"stable");
    assert_eq!((stable.rebuilt,stable.hits,stable.upload_bytes),(0,AREA,0));frames+=1;

    let old_signatures=signatures(&s,&p);
    s.select(7).unwrap();assert!(s.step(0.,0.,0.,0.,0.,2).unwrap()); // real controller edit across seam
    let changed=signatures(&s,&p);
    let changed_count=old_signatures.iter().zip(&changed).filter(|(a,b)|a!=b).count();
    assert!(changed_count>=2);vertex_oracle+=geometry(&s,&reg,&p);
    let edited=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,"amber_place");
    assert_eq!((edited.rebuilt,edited.evictions,edited.hits),(changed_count,changed_count,AREA-changed_count));frames+=1;
    assert!(s.step(0.,0.,0.,0.,0.,1).unwrap());assert!(s.step(0.,0.,0.,0.,0.,1).unwrap());
    let removed=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,"remove_target_and_amber");assert!(removed.rebuilt>0);frames+=1;
    // Walk through signed section seam, cache unchanged as camera moves.
    for i in 0..6{s.step(0.1,0.,1.,0.,0.,0).unwrap();assert!(s.clear_body());
        let w=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,&format!("walk{i}"));
        assert_eq!((w.hits,w.rebuilt,w.upload_bytes),(AREA,0,0));frames+=1;
    }
    assert!(s.global_position()[0]>0.);
    clean(&mut s);s.move_window(f.center(),MoveMode::Teleport([15.5,1.01,8.5]),Format::Mcc1,&[]).unwrap();
    let next=Frame::new(Key{x:0,z:-1},RADIUS,0).unwrap();let src=inputs(&reg,Some(f),next,RADIUS,Format::Mcc1,shape);
    let global=s.global_position();let prior=signatures(&s,&p);
    s.move_window(next.center(),MoveMode::KeepPose,Format::Mcc1,&refs(&src)).unwrap();assert_eq!(global,s.global_position());
    let new=signatures(&s,&p);let reused=new.iter().filter(|sig|prior.contains(sig)).count();
    vertex_oracle+=geometry(&s,&reg,&p);let shifted=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,"overlap_rebase");
    assert_eq!((shifted.hits,shifted.rebuilt),(reused,AREA-reused));assert!(shifted.rebuilt>0&&shifted.hits>0);frames+=1;

    let far=Frame::new(Key{x:MAX_COORD-i32::from(RADIUS),z:-MAX_COORD+i32::from(RADIUS)},RADIUS,0).unwrap();
    let far_src=inputs(&reg,None,far,RADIUS,Format::Mcc1,shape_far);
    s.move_window(far.center(),MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&refs(&far_src)).unwrap();
    vertex_oracle+=geometry(&s,&reg,&p);let tp=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,"far_teleport");
    assert_eq!((tp.rebuilt,tp.evictions,tp.hits),(AREA,AREA,0));frames+=1;
    let again=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,"far_stable");assert_eq!(again.upload_bytes,0);frames+=1;
    let high_mem=stream.memory();assert!(high_mem.cached_gpu_payload<=RICH.max_cached_bytes&&high_mem.scratch_backing_bytes<=RICH.max_scratch_vertices*24);
    let mut low=SectionRenderer::new(LOW).unwrap();
    let w=compare(&fb,&mut original,&mut low,&s,&reg,&p,&mut rev,"low_budget");assert!(w.streamed>0);frames+=1;
    let w=compare(&fb,&mut original,&mut low,&s,&reg,&p,&mut rev,"low_budget_stable");assert!(w.streamed>0);frames+=1;
    let low_mem=low.memory();assert!(low_mem.entries<=2&&low_mem.cached_gpu_payload<=LOW.max_cached_bytes&&low_mem.scratch_backing_bytes<=LOW.max_scratch_vertices*24);
    let mut zero=SectionRenderer::new(Limits{max_cache_entries:0,max_cached_bytes:0,..RICH}).unwrap();
    let w=compare(&fb,&mut original,&mut zero,&s,&reg,&p,&mut rev,"zero_cache");assert_eq!((w.streamed,w.hits),(AREA,0));frames+=1;
    assert_eq!(zero.memory().cached_gpu_payload,0);
    let mut tiny=SectionRenderer::new(Limits{max_scratch_vertices:6,..RICH}).unwrap();fb.begin();
    assert!(tiny.draw(&s,&p,W,H).is_err(),"small cap must refuse, not drop geometry");tiny.destroy().unwrap();
    let mut split_tiny=split_renderer::SectionRenderer::new(Limits{max_scratch_vertices:6,..RICH}).unwrap();
    fb.begin();assert!(split_tiny.draw(&s,&p,W,H).is_err());split_tiny.destroy().unwrap();
    let mut cert_tiny=cert_renderer::SectionRenderer::new(Limits{max_scratch_vertices:6,..RICH}).unwrap();
    fb.begin();assert!(cert_tiny.draw(&s,&p,W,H).is_err());cert_tiny.destroy().unwrap();
    let mut one=SectionRenderer::new(Limits{max_sections:1,max_cache_entries:1,..RICH}).unwrap();assert!(one.draw(&s,&p,W,H).is_err());one.destroy().unwrap();
    // Distinct EGL context on this thread may not draw/destroy old renderer.
    let other=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!other.is_null());
    assert_ne!(eglMakeCurrent(d,surf,surf,other),0);
    assert!(stream.draw(&s,&p,W,H).is_err());assert!(stream.destroy().is_err());assert!(stream.cert.draw(&s,&p,W,H).is_err());assert!(stream.cert.destroy().is_err());assert!(stream.split.draw(&s,&p,W,H).is_err());assert!(stream.split.destroy().is_err());
    assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);assert_ne!(eglDestroyContext(d,other),0);
    let last=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,"owner_restored");assert_eq!(last.hits,AREA);frames+=1;
    let mut verified_refresh=stream.verified_refresh+low.verified_refresh+zero.verified_refresh;
    let mut vertices_checked=stream.checked_vertices+low.checked_vertices+zero.checked_vertices;
    let mut alignment_checks=stream.alignment_checks+low.alignment_checks+zero.alignment_checks;
    // Exact controlled interior and single-edge edits in original game:
    // repeated place/remove at one actual reachable target, no raw setter.
    let anchor=f.anchor();
    for(seam,target_x,start_x)in [(false,12,8.5f32),(true,17,13.5)]{
        let src=inputs(&reg,None,f,RADIUS,Format::Mcc1,|x,y,z|{
            if y==0{3}else if y==2&&x==anchor[0]+target_x&&z==anchor[2]+8{3}
            else if y==2&&x==anchor[0]-16&&z==anchor[2]-16{8}else{0}
        });
        let mut game=Game::load(&reg,f,OL,Format::Mcc1,&refs(&src),[start_x,1.01,8.5]).unwrap();
        game.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();game.select(7).unwrap();
        let mut rr=SectionRenderer::new(RICH).unwrap();
        compare(&fb,&mut original,&mut rr,&game,&reg,&p,&mut rev,"controlled_initial");frames+=1;
        for i in 0..8{
            assert!(game.step(0.,0.,0.,0.,0.,if i%2==0{2}else{1}).unwrap());
            let a=compare(&fb,&mut original,&mut rr,&game,&reg,&p,&mut rev,&format!("controlled_{}_{}",if seam{"seam"}else{"interior"},i));
            assert_eq!(a.rebuilt,5);
            assert_eq!(rr.last.work.rebuilt,if seam{2}else{1});assert_eq!(rr.last.refreshed,if seam{3}else{4});
            frames+=1;
        }
        verified_refresh+=rr.verified_refresh;vertices_checked+=rr.checked_vertices;alignment_checks+=rr.alignment_checks;rr.destroy().unwrap();
    }
    // Actual low cap interior edits of the earliest cached section,
    // followed by multiple explicit window shifts and returning generations.
    let src=inputs(&reg,None,f,RADIUS,Format::Mcc1,|x,y,z|{
        if y==0{3}else if y==2&&x==anchor[0]-20&&z==anchor[2]-24{3}else{0}
    });
    let mut game=Game::load(&reg,f,OL,Format::Mcc1,&refs(&src),[-23.5,1.01,-23.5]).unwrap();
    game.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();game.select(7).unwrap();
    let mut rr=SectionRenderer::new(LOW).unwrap();
    compare(&fb,&mut original,&mut rr,&game,&reg,&p,&mut rev,"low_edit_initial");frames+=1;
    for i in 0..8{
        assert!(game.step(0.,0.,0.,0.,0.,if i%2==0{2}else{1}).unwrap());
        compare(&fb,&mut original,&mut rr,&game,&reg,&p,&mut rev,&format!("low_edit_{i}"));frames+=1;
    }
    clean(&mut game);
    for(i,center)in [Key{x:0,z:-1},Key{x:0,z:0},Key{x:-1,z:0},Key{x:-2,z:-1},Key{x:-1,z:-1},Key{x:MAX_COORD-2,z:-MAX_COORD+2},Key{x:-1,z:-1}].into_iter().enumerate(){
        let old=game.frame();let next=Frame::new(center,RADIUS,0).unwrap();let src=inputs(&reg,Some(old),next,RADIUS,Format::Mcc1,shape);
        game.move_window(center,MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&refs(&src)).unwrap();
        compare(&fb,&mut original,&mut rr,&game,&reg,&p,&mut rev,&format!("low_churn_{i}"));frames+=1;
    }
    verified_refresh+=rr.verified_refresh;vertices_checked+=rr.checked_vertices;alignment_checks+=rr.alignment_checks;
    assert!(alignment_checks>0);rr.destroy().unwrap();
    println!("ALIGNMENT_RECAPTURES,{alignment_checks},OBJECT_BYTES,{},{},{}",size_of::<BaseRenderer>(),size_of::<cert_renderer::SectionRenderer>(),stream.split.object_bytes());
    println!("ORDERED_REFRESHES,{verified_refresh},EXACT_VERTICES,{vertices_checked}");
    println!("memory rich {:?} low {:?} zero {:?}",high_mem,low_mem,zero.memory());
    low.destroy().unwrap();zero.destroy().unwrap();stream.destroy().unwrap();original.destroy();fb.destroy();
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS split and combined exact neighbor cert vs full-stamp baseline and independent flat {frames} actual frames / {} exact RGBA8 and quantized depth pixels; {vertex_oracle} ordered local vertices exact; bounded low/zero cache streams all, fail-closed limits/context",frames*W*H);
}}
