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
struct SectionRenderer{
    base:BaseRenderer,index:index_renderer::SectionRenderer,verified:usize,
}
impl SectionRenderer{
    fn new(l:Limits)->Result<Self,&'static str>{Ok(Self{base:BaseRenderer::new(l)?,index:index_renderer::SectionRenderer::new(l)?,verified:0})}
    fn memory(&self)->renderer::Memory{self.base.memory()}
    fn destroy(&mut self)->Result<(),&'static str>{self.base.destroy()?;self.index.destroy()}
    fn draw(&mut self,s:&Game<'_>,p:&Palette,w:i32,h:i32)->Result<renderer::Work,&'static str>{
        let a=self.base.draw(s,p,w,h)?;let b=self.index.draw(s,p,w,h)?;assert_eq!(a,b);Ok(a)
    }
}
fn compare(fb:&Offscreen,original:&mut Renderer,stream:&mut SectionRenderer,
           s:&Game<'_>,reg:&owner::Registry,p:&Palette,rev:&mut u64,label:&str)->renderer::Work{
    let (flat,stats)=reference::flat(s,reg);*rev+=1;
    fb.begin();original.draw(&flat,*rev,&s.view_projection(W as f32/H as f32)).unwrap();let expected=fb.snapshot();
    let(a,b,pa,pb)=if *rev%2==0{
        fb.begin();let a=stream.base.draw(s,p,W,H).unwrap();let pa=fb.snapshot();
        fb.begin();let b=stream.index.draw(s,p,W,H).unwrap();let pb=fb.snapshot();(a,b,pa,pb)
    }else{
        fb.begin();let b=stream.index.draw(s,p,W,H).unwrap();let pb=fb.snapshot();
        fb.begin();let a=stream.base.draw(s,p,W,H).unwrap();let pa=fb.snapshot();(a,b,pa,pb)
    };
    assert_eq!(expected.color,pa.color,"reference color {label}");assert_eq!(expected.depth,pa.depth,"reference depth {label}");
    assert_eq!(pa.color,pb.color,"index color {label}");assert_eq!(pa.depth,pb.depth,"index depth {label}");
    assert_eq!(a,b,"work {label}");assert_eq!(a.stats,stats);
    assert_eq!(stream.base.memory(),stream.index.memory());
    let n=stream.index.verify_index(s,p).unwrap();assert_eq!(n,stream.memory().entries);stream.verified+=n;
    println!("frame,{label},{},{},{},{},{},{},{},{}",a.rebuilt,a.hits,a.evictions,a.streamed,a.draws,a.upload_bytes,a.stats.known_faces,n);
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
    let mut index_tiny=index_renderer::SectionRenderer::new(Limits{max_scratch_vertices:6,..RICH}).unwrap();
    fb.begin();assert!(index_tiny.draw(&s,&p,W,H).is_err());index_tiny.destroy().unwrap();
    let mut one=SectionRenderer::new(Limits{max_sections:1,max_cache_entries:1,..RICH}).unwrap();assert!(one.draw(&s,&p,W,H).is_err());one.destroy().unwrap();
    // Distinct EGL context on this thread may not draw/destroy old renderer.
    let other=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!other.is_null());
    assert_ne!(eglMakeCurrent(d,surf,surf,other),0);
    assert!(stream.draw(&s,&p,W,H).is_err());assert!(stream.destroy().is_err());assert!(stream.index.draw(&s,&p,W,H).is_err());assert!(stream.index.destroy().is_err());
    assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);assert_ne!(eglDestroyContext(d,other),0);
    let last=compare(&fb,&mut original,&mut stream,&s,&reg,&p,&mut rev,"owner_restored");assert_eq!(last.hits,AREA);frames+=1;
    let mut verified=stream.verified+low.verified+zero.verified;
    // Actual controlled interior/seam edits, same full invalidation.
    let anchor=f.anchor();
    for(seam,target_x,start_x)in [(false,12,8.5f32),(true,17,13.5)]{
        let src=inputs(&reg,None,f,RADIUS,Format::Mcc1,|x,y,z|if y==0{3}else if y==2&&x==anchor[0]+target_x&&z==anchor[2]+8{3}else{0});
        let mut g=Game::load(&reg,f,OL,Format::Mcc1,&refs(&src),[start_x,1.01,8.5]).unwrap();
        g.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();g.select(7).unwrap();
        let mut rr=SectionRenderer::new(RICH).unwrap();
        compare(&fb,&mut original,&mut rr,&g,&reg,&p,&mut rev,"edit_initial");frames+=1;
        for i in 0..8{
            assert!(g.step(0.,0.,0.,0.,0.,if i%2==0{2}else{1}).unwrap());
            let a=compare(&fb,&mut original,&mut rr,&g,&reg,&p,&mut rev,&format!("edit_{}_{}",if seam{"seam"}else{"interior"},i));
            assert_eq!(a.rebuilt,5);frames+=1;
        }
        verified+=rr.verified;rr.destroy().unwrap();
    }
    // Low cache, earliest cached section edited, repeated swap_remove and
    // insertion, then shifts to new signed windows and extreme coordinates.
    let src=inputs(&reg,None,f,RADIUS,Format::Mcc1,|x,y,z|if y==0{3}else if y==2&&x==anchor[0]-20&&z==anchor[2]-24{3}else{0});
    let mut g=Game::load(&reg,f,OL,Format::Mcc1,&refs(&src),[-23.5,1.01,-23.5]).unwrap();
    g.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();g.select(7).unwrap();
    let mut rr=SectionRenderer::new(LOW).unwrap();
    compare(&fb,&mut original,&mut rr,&g,&reg,&p,&mut rev,"low_edit_initial");frames+=1;
    for i in 0..8{assert!(g.step(0.,0.,0.,0.,0.,if i%2==0{2}else{1}).unwrap());compare(&fb,&mut original,&mut rr,&g,&reg,&p,&mut rev,&format!("low_edit_{i}"));frames+=1;}
    clean(&mut g);
    for(i,center)in [Key{x:0,z:-1},Key{x:0,z:0},Key{x:-1,z:0},Key{x:-2,z:-1},Key{x:-1,z:-1},Key{x:MAX_COORD-2,z:-MAX_COORD+2},Key{x:-1,z:-1}].into_iter().enumerate(){
        let old=g.frame();let next=Frame::new(center,RADIUS,0).unwrap();let src=inputs(&reg,Some(old),next,RADIUS,Format::Mcc1,shape);
        g.move_window(center,MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&refs(&src)).unwrap();
        compare(&fb,&mut original,&mut rr,&g,&reg,&p,&mut rev,&format!("low_churn_{i}"));frames+=1;
    }
    verified+=rr.verified;rr.destroy().unwrap();
    // Same live EGL context and renderer, completely new Owner identities,
    // radii0/1/2/3 and different layer Frames. Old map must not be reused.
    let huge=Limits{max_sections:49,max_cache_entries:49,max_cached_bytes:8*1024*1024,max_scratch_vertices:MAX_SECTION_VERTICES};
    let mut rr=SectionRenderer::new(huge).unwrap();
    for(i,r)in [0u8,1,2,3,1,3,0].into_iter().enumerate(){
        let area=(2*r as usize+1).pow(2);
        let center=if i%2==0{Key{x:-1,z:-1}}else{Key{x:MAX_COORD-i32::from(r),z:-MAX_COORD+i32::from(r)}};
        let f=Frame::new(center,r,i as i32%3-1).unwrap();
        let src=inputs(&reg,None,f,r,Format::Mcc1,shape_far);
        let ol=OwnerLimits{max_owned_payloads:2*area+1,max_owned_payload_bytes:2*area*HOT_BYTES+MAX_BYTES};
        let g=Game::load(&reg,f,ol,Format::Mcc1,&refs(&src),[8.5,4.01,8.5]).unwrap();
        let a=compare(&fb,&mut original,&mut rr,&g,&reg,&p,&mut rev,&format!("owner_radius_{i}"));assert_eq!(a.rebuilt,area);frames+=1;
        let stable=compare(&fb,&mut original,&mut rr,&g,&reg,&p,&mut rev,&format!("stable_radius_{i}"));assert_eq!(stable.hits,area);frames+=1;
        let mut lines=section_play::ORIGINAL.to_vec();lines.push(section_play::UNSUPPORTED);lines.push("aa:foreign");
        let foreign=owner::Registry::new(&lines).unwrap();let wrong=Palette::new(&foreign).unwrap();
        fb.begin();assert!(rr.base.draw(&g,&wrong,W,H).is_err());assert!(rr.index.draw(&g,&wrong,W,H).is_err());
        // The rejected call must not damage previously valid index or cache.
        let again=compare(&fb,&mut original,&mut rr,&g,&reg,&p,&mut rev,&format!("foreign_recovered_{i}"));assert_eq!(again.hits,area);frames+=1;
    }
    verified+=rr.verified;rr.destroy().unwrap();
    println!("INDEX_RECAPTURES,{verified},INDEX_BYTES,{},OBJECT_BYTES,{},{}",stream.index.index_bytes(),size_of::<BaseRenderer>(),stream.index.object_bytes());
    println!("memory rich {:?} low {:?} zero {:?}",high_mem,low_mem,zero.memory());
    low.destroy().unwrap();zero.destroy().unwrap();stream.destroy().unwrap();original.destroy();fb.destroy();
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);
    assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS exact key-index and original full-stamp renderer vs independent flat {frames} actual frames / {} exact RGBA8 and quantized depth pixels; {vertex_oracle} ordered local vertices exact; bounded low/zero cache streams all, fail-closed limits/context",frames*W*H);
}}
