// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
#[path="../streaming-playable-host/mesh.rs"]mod mesh;
#[path="../streaming-playable-host/renderer.rs"]mod renderer;
#[path="../streaming-playable-host/reference.rs"]mod reference;
#[path="../voxel-opt/native/render.rs"]mod render;
use owner::{Key,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame,MoveMode,ORIGINAL,Error};
use renderer::{SectionRenderer,Limits};
include!("../unified-slot-game/egl_helpers.rs");
type Game<'r>=Session<'r,true>;
const START:[f32;3]=[15.5,1.01,13.5];
const CENTER:Key=Key{x:-1,z:-1};
const LIMIT:OwnerLimits=OwnerLimits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES};
const CACHE:Limits=Limits{max_sections:9,max_cache_entries:9,max_cached_bytes:2*1024*1024,max_scratch_vertices:mesh::MAX_SECTION_VERTICES};
struct Probe{stream:SectionRenderer,flat:render::Renderer,rev:u64,frames:usize}
impl Probe{
    fn new()->Self{let mut flat=render::Renderer::new().unwrap();flat.resize(W,H);Self{stream:SectionRenderer::new(CACHE).unwrap(),flat,rev:0,frames:0}}
    fn compare(&mut self,fb:&Offscreen,reg:&owner::Registry,p:&mesh::Palette,s:&Game<'_>,label:&str)->(Pixels,renderer::Work){
        s.verify_resident().unwrap();
        let (verts,stats)=reference::flat(s,reg);self.rev+=1;
        fb.begin();self.flat.draw(&verts,self.rev,&s.view_projection(W as f32/H as f32)).unwrap();let a=fb.snapshot();
        fb.begin();let work=self.stream.draw(s,p,W,H).unwrap();let b=fb.snapshot();
        assert_eq!(a.color,b.color,"color {label}");assert_eq!(a.depth,b.depth,"depth {label}");assert_eq!(work.stats,stats);
        assert!(b.depth.chunks_exact(4).any(|x|x!=[255;4]));self.frames+=1;
        println!("{label},rev={},saved={},entries={},rebuilt={},hits={},upload={},known={},deferred={}",s.delta_revision(),s.saved_revision(),s.delta_entries().len(),work.rebuilt,work.hits,work.upload_bytes,work.stats.known_faces,work.stats.deferred_faces);
        (b,work)
    }
    fn destroy(&mut self){self.stream.destroy().unwrap();self.flat.destroy();}
}
fn same(a:&Pixels,b:&Pixels){assert_eq!(a.color,b.color);assert_eq!(a.depth,b.depth);}
fn aim(s:&mut Game<'_>){s.movement(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,false).unwrap();s.select(7).unwrap();}
fn main(){unsafe{
    let reg=owner::Registry::new(&ORIGINAL).unwrap();let p=mesh::Palette::new(&reg).unwrap();
    let frame=Frame::new(CENTER,1,0).unwrap();let lim=generator::saveable_limits(64).unwrap();let mut s=Game::create(&reg,frame,LIMIT,lim,2027,[0x53;16],START).unwrap();aim(&mut s);
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    let fb=Offscreen::new();let mut probe=Probe::new();
    let(initial,w)=probe.compare(&fb,&reg,&p,&s,"initial");assert_eq!(w.rebuilt,9);
    let(stable,w)=probe.compare(&fb,&reg,&p,&s,"stable");same(&initial,&stable);assert_eq!((w.hits,w.upload_bytes),(9,0));
    let place=s.edit_ray(1,2).unwrap().unwrap();assert_eq!(place.after,7);
    let(placed,w)=probe.compare(&fb,&reg,&p,&s,"actual_amber_place");assert_ne!(initial.color,placed.color);assert_eq!((w.rebuilt,w.hits),(4,5));
    let(stable,w)=probe.compare(&fb,&reg,&p,&s,"placed_stable");same(&placed,&stable);assert_eq!(w.upload_bytes,0);
    s.edit_ray(2,1).unwrap().unwrap();let(reverted,_)=probe.compare(&fb,&reg,&p,&s,"revert_to_base");same(&initial,&reverted);
    s.edit_ray(3,1).unwrap().unwrap();let(removed,_)=probe.compare(&fb,&reg,&p,&s,"remove_generated_target");assert_ne!(initial.color,removed.color);
    assert_eq!(s.move_window(Key{x:0,z:-1},MoveMode::KeepPose),Err(Error::Dirty));let(refused,w)=probe.compare(&fb,&reg,&p,&s,"dirty_window_refusal");same(&removed,&refused);assert_eq!(w.upload_bytes,0);
    let plan=s.prepare_save(4).unwrap();let raw=plan.bytes().to_vec();s.acknowledge_synthetic_readback(&plan,&raw).unwrap();
    let(clean,_)=probe.compare(&fb,&reg,&p,&s,"synthetic_memory_ack");same(&removed,&clean);
    let pos=s.global_position();s.move_window(Key{x:0,z:-1},MoveMode::KeepPose).unwrap();assert_eq!(pos,s.global_position());probe.compare(&fb,&reg,&p,&s,"overlap_shift");
    s.move_window(Key{x:1_874_999,z:-1_874_999},MoveMode::Teleport([8.5,1.01,8.5])).unwrap();probe.compare(&fb,&reg,&p,&s,"far");
    s.move_window(CENTER,MoveMode::Teleport(START)).unwrap();let(back,_)=probe.compare(&fb,&reg,&p,&s,"return_exact_delta");same(&removed,&back);
    let mut opened=Game::open_checked_readback(&reg,frame,LIMIT,lim,s.delta_identity(),&raw,START).unwrap();aim(&mut opened);
    let(reopen,_)=probe.compare(&fb,&reg,&p,&opened,"reopen_exact_synthetic_bytes");same(&removed,&reopen);
    let mut capped=Game::create(&reg,frame,LIMIT,generator::saveable_limits(0).unwrap(),2027,[0x54;16],START).unwrap();aim(&mut capped);
    let(before,_)=probe.compare(&fb,&reg,&p,&capped,"cap_initial");same(&initial,&before);
    assert_eq!(capped.edit_ray(1,2),Err(Error::Delta(delta::Error::Budget)));let(after,w)=probe.compare(&fb,&reg,&p,&capped,"cap_refusal");same(&before,&after);assert_eq!(w.upload_bytes,0);
    probe.destroy();fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    println!("PASS actual editable signed Game+Owner+SWD1+GLES {} frames / {} exact RGBA8 and quantized D24 pixel comparisons; placed/reverted/removed/cap/dirty/reopen rendered; synthetic save only",probe.frames,probe.frames*W as usize*H as usize);
}}
