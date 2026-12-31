// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
#[path="../voxel-opt/native/render.rs"]mod render;
#[path="../streaming-playable-host/reference.rs"]mod reference;
use owner::{Key,Format,HOT_BYTES,Limits as OwnerLimits,codec::MAX_BYTES,residency::MAX_COORD};
use section_play::{Session,Frame,MoveMode};
use mesh::{Palette,MAX_SECTION_VERTICES};
use groups::Width;
use fixtures::{registry,inputs,refs};
use world::Vertex;
use renderer::{GroupRenderer,Limits};
include!("../unified-slot-game/egl_helpers.rs");
const R:u8=2;const AREA:usize=25;
const OL:OwnerLimits=OwnerLimits{max_owned_payloads:51,max_owned_payload_bytes:50*HOT_BYTES+MAX_BYTES};
const SL:section_renderer::Limits=section_renderer::Limits{max_sections:AREA,max_cache_entries:AREA,max_cached_bytes:4*1024*1024,max_scratch_vertices:MAX_SECTION_VERTICES};
fn limits(w:Width)->Limits{Limits{max_sections:AREA,max_cache_entries:match w{Width::Two=>15,Width::Four=>10},max_cached_bytes:4*1024*1024,max_scratch_vertices:MAX_SECTION_VERTICES,max_group_vertices:w.n()as usize*MAX_SECTION_VERTICES,width:w}}
type Game<'r>=Session<'r,true>;
fn shape(x:i32,y:i32,z:i32)->usize{
    if y==0{return 1+((x.div_euclid(16)^z.div_euclid(16)).unsigned_abs()as usize%6)}
    if y==2&&x==3&&z==-1{return 3}
    if x==7&&z==7&&(1..=3).contains(&y){return 8}
    if y==1&&(x.wrapping_mul(7)^z.wrapping_mul(19))&127==0{return 7}0
}
fn far_shape(x:i32,y:i32,z:i32)->usize{if y==0{3}else if y==1&&(x.rem_euclid(16)==3||z.rem_euclid(16)==5){4}else if y==2&&x.rem_euclid(16)==3&&z.rem_euclid(16)==5{7}else{0}}
fn geometry(s:&Game<'_>,p:&Palette,w:Width,expected:&[Vertex])->usize{
    let r=mesh::window_radius(s,49).unwrap();let center=s.frame().center();let mut group=Vec::new();let mut scratch=Vec::new();let mut flat=Vec::new();let mut n=0;
    for g in groups::keys(center,r,w).unwrap(){
        let(sig,stats)=groups::build(s,p,g,w,&mut scratch,&mut group,MAX_SECTION_VERTICES,w.n()as usize*MAX_SECTION_VERTICES).unwrap();
        assert_eq!(groups::signature(s,p,g,w).unwrap(),Some(sig));
        assert_eq!(group.len(),stats.known_faces as usize*6);
        let o=groups::offset(s.frame(),g,w).unwrap();flat.extend(group.iter().map(|v|Vertex{position:[v.position[0]+o[0],v.position[1],v.position[2]+o[2]],color:v.color}));n+=sig.sections();
    }
    assert_eq!(n,s.memory().resident_count);reference::exact(&flat,expected);flat.len()
}
struct Scene{
    section:section_renderer::SectionRenderer,
    a:GroupRenderer,b:GroupRenderer,flat:render::Renderer,revision:u64,frames:usize,vertices:usize,
}
impl Scene{
    fn new()->Self{let mut flat=render::Renderer::new().unwrap();flat.resize(W,H);Self{section:section_renderer::SectionRenderer::new(SL).unwrap(),a:GroupRenderer::new(limits(Width::Two)).unwrap(),b:GroupRenderer::new(limits(Width::Four)).unwrap(),flat,revision:0,frames:0,vertices:0}}
    fn compare(&mut self,fb:&Offscreen,s:&Game<'_>,reg:&owner::Registry,p:&Palette,label:&str)->[usize;3]{
        let(flat,stats)=reference::flat(s,reg);self.revision+=1;
        self.vertices+=geometry(s,p,Width::Two,&flat)+geometry(s,p,Width::Four,&flat);
        fb.begin();self.flat.draw(&flat,self.revision,&s.view_projection(W as f32/H as f32)).unwrap();let expected=fb.snapshot();
        fb.begin();let sw=self.section.draw(s,p,W,H).unwrap();let px=fb.snapshot();assert_eq!(expected.color,px.color);assert_eq!(expected.depth,px.depth);assert_eq!(stats,sw.stats);
        print!("{label},section,{},{},{},{},{}",sw.rebuilt,sw.hits,sw.draws,sw.upload_bytes,self.section.memory().scratch_backing_bytes);
        let mut counts=[sw.rebuilt,0,0];
        for (i,r) in [&mut self.a,&mut self.b].into_iter().enumerate(){
            fb.begin();let w=r.draw(s,p,W,H).unwrap();let px=fb.snapshot();
            assert_eq!(expected.color,px.color,"color {label} width{}",i*2+2);
            assert_eq!(expected.depth,px.depth,"depth {label} width{}",i*2+2);
            assert_eq!(stats,w.stats);assert_eq!(w.rebuilt+w.hits,s.memory().resident_count);
            assert!(w.draws<=sw.draws);
            let m=r.memory();assert_eq!(m.cached_gpu_payload,self.section.memory().cached_gpu_payload);
            print!(",group{},{},{},{},{},{}",i*2+2,w.rebuilt,w.hits,w.draws,w.upload_bytes,m.scratch_backing_bytes+m.group_backing_bytes);counts[i+1]=w.rebuilt;
        }
        println!();self.frames+=1;counts
    }
    fn destroy(&mut self){self.section.destroy().unwrap();self.a.destroy().unwrap();self.b.destroy().unwrap();self.flat.destroy();}
}
fn clean(s:&mut Game<'_>){
    let c=s.frame().center();for x in c.x-i32::from(R)..=c.x+i32::from(R){for z in c.z-i32::from(R)..=c.z+i32::from(R){let e=s.entry(Key{x,z}).unwrap();if e.dirty{let b=s.snapshot(e.stamp).unwrap();s.acknowledge_verified(e.stamp,b.bytes()).unwrap();}}}
}
fn main(){unsafe{
    for w in [Width::Two,Width::Four]{
        for k in [Key{x:i32::MIN,z:0},Key{x:i32::MAX,z:i32::MAX},Key{x:0,z:i32::MAX},Key{x:MAX_COORD,z:0},Key{x:0,z:-MAX_COORD}]{
            assert!(groups::keys(k,1,w).is_err());
        }
        for r in [-1,4,i32::MAX,i32::MIN]{assert!(groups::keys(Key{x:0,z:0},r,w).is_err())}
        let k=Key{x:MAX_COORD-3,z:-MAX_COORD+3};assert!(groups::keys(k,3,w).unwrap().count()<=49);
    }
    let reg=registry();let p=Palette::new(&reg).unwrap();
    let f=Frame::new(Key{x:-1,z:-1},R,0).unwrap();let src=inputs(&reg,None,f,R,Format::Mcc1,shape);
    let mut s=Game::load(&reg,f,OL,Format::Mcc1,&refs(&src),[15.5,1.01,15.5]).unwrap();
    s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();s.select(7).unwrap();
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];
    let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    let fb=Offscreen::new();let mut scene=Scene::new();
    assert_eq!(scene.compare(&fb,&s,&reg,&p,"initial"),[AREA;3]);assert_eq!(scene.compare(&fb,&s,&reg,&p,"stable"),[0;3]);
    assert!(s.step(0.,0.,0.,0.,0.,2).unwrap());let r=scene.compare(&fb,&s,&reg,&p,"amber");assert!(r[1]>=r[0]&&r[2]>=r[0]);
    assert!(s.step(0.,0.,0.,0.,0.,1).unwrap());assert!(s.step(0.,0.,0.,0.,0.,1).unwrap());scene.compare(&fb,&s,&reg,&p,"remove");
    for i in 0..6{s.step(0.1,0.,1.,0.,0.,0).unwrap();assert_eq!(scene.compare(&fb,&s,&reg,&p,&format!("walk{i}")),[0;3]);}
    clean(&mut s);s.move_window(f.center(),MoveMode::Teleport([15.5,1.01,8.5]),Format::Mcc1,&[]).unwrap();
    let mut prev=f;
    for (i,k) in [Key{x:0,z:-1},Key{x:0,z:0},Key{x:0,z:1},Key{x:0,z:0},Key{x:-1,z:0},Key{x:-1,z:-1}].into_iter().enumerate(){
        let next=Frame::new(k,R,0).unwrap();let src=inputs(&reg,Some(prev),next,R,Format::Mcc1,shape);
        let pos=s.global_position();s.move_window(next.center(),MoveMode::KeepPose,Format::Mcc1,&refs(&src)).unwrap();assert_eq!(pos,s.global_position());scene.compare(&fb,&s,&reg,&p,&format!("shift{i}"));prev=next;
    }
    let far=Frame::new(Key{x:MAX_COORD-i32::from(R),z:-MAX_COORD+i32::from(R)},R,0).unwrap();let src=inputs(&reg,None,far,R,Format::Mcc1,far_shape);
    s.move_window(far.center(),MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&refs(&src)).unwrap();assert_eq!(scene.compare(&fb,&s,&reg,&p,"far"),[AREA;3]);assert_eq!(scene.compare(&fb,&s,&reg,&p,"far_stable"),[0;3]);
    fb.begin();scene.flat.draw(&reference::flat(&s,&reg).0,scene.revision+1,&s.view_projection(W as f32/H as f32)).unwrap();let expected=fb.snapshot();
    for w in [Width::Two,Width::Four]{
        let l=limits(w);let mut zero=GroupRenderer::new(Limits{max_cache_entries:0,max_cached_bytes:0,..l}).unwrap();
        fb.begin();let val=zero.draw(&s,&p,W,H).unwrap();let got=fb.snapshot();assert_eq!(expected.color,got.color);assert_eq!(expected.depth,got.depth);assert_eq!(val.rebuilt,AREA);assert_eq!(zero.memory().cached_gpu_payload,0);zero.destroy().unwrap();
        let mut tiny=GroupRenderer::new(Limits{max_group_vertices:6,..l}).unwrap();assert!(tiny.draw(&s,&p,W,H).is_err());tiny.destroy().unwrap();
    }
    let other=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!other.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,other),0);
    assert!(scene.a.draw(&s,&p,W,H).is_err()&&scene.b.destroy().is_err());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);assert_ne!(eglDestroyContext(d,other),0);
    assert_eq!(scene.compare(&fb,&s,&reg,&p,"context_restore"),[0;3]);
    println!("memory section {:?} group2 {:?} group4 {:?}",scene.section.memory(),scene.a.memory(),scene.b.memory());
    scene.destroy();fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS grouped exact geometry {} vertices, {} frames x 3 paths = {} RGBA8/D24 comparisons; zero cache and limits/context gate",scene.vertices,scene.frames,scene.frames*3*W as usize*H as usize);
}}
