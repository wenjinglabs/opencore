// SPDX-License-Identifier: Apache-2.0
//! Actual authored private app-like filesDir/store + host EGL + processes.
//! No user save paths, synthetic receipt or production fault injection.
use super::*;
use crate::{owner::{HOT_BYTES,CELLS,codec::MAX_BYTES},section_play::ORIGINAL,mesh,renderer,reference,render};
use std::{fs::{self,DirBuilder},path::{Path,PathBuf},os::unix::fs::{PermissionsExt,DirBuilderExt},process::Command,sync::atomic::{AtomicU64,Ordering}};
include!("../unified-slot-game/egl_helpers.rs");
const SEED:i32=2027;const WORLD:[u8;16]=[0x53;16];const CENTER:Key=Key{x:-1,z:-1};const START:[f32;3]=[15.5,1.01,13.5];
const LIMIT:OwnerLimits=OwnerLimits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES};
const PLACEMENT:delta::Key=delta::Key{x:0,z:-1,cell:1+16*13+256*2};
static NEXT:AtomicU64=AtomicU64::new(1);
struct Temp(PathBuf);
impl Temp{
    fn new()->Self{
        let p=std::env::temp_dir().join(format!("swd-durable-bridge-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        DirBuilder::new().mode(0o700).create(&p).unwrap();
        // Test authored framework filesDir only: adapter must never chmod.
        fs::set_permissions(&p,fs::Permissions::from_mode(0o771)).unwrap();Self(p)
    }
    fn fd(&self)->File{File::open(&self.0).unwrap()}
    fn child(&self)->PathBuf{self.0.join(filesdir::PRIVATE_CHILD).join("streaming-world-delta-v1")}
    fn primary(&self)->Vec<u8>{fs::read(self.child().join("world.swd1")).unwrap()}
    fn previous(&self)->Vec<u8>{fs::read(self.child().join(".world.swd1.previous")).unwrap()}
}
impl Drop for Temp{fn drop(&mut self){let _=fs::set_permissions(&self.0,fs::Permissions::from_mode(0o700));let _=fs::remove_dir_all(&self.0);}}
fn reg()->Registry{Registry::new(&ORIGINAL).unwrap()}
fn frame()->Frame{Frame::new(CENTER,1,0).unwrap()}
fn dl()->DeltaLimits{generator::saveable_limits(128).unwrap()}
fn mode(p:&Path)->u32{fs::symlink_metadata(p).unwrap().permissions().mode()&0o7777}
fn create<'r>(t:&Temp,r:&'r Registry)->DurableSession<'r>{DurableSession::create(t.fd(),r,frame(),LIMIT,dl(),SEED,WORLD,START).unwrap()}
fn open<'r>(path:&Path,r:&'r Registry)->R<DurableSession<'r>>{DurableSession::open(File::open(path).unwrap(),r,frame(),LIMIT,dl(),SEED,WORLD,START)}
fn close(s:DurableSession<'_>){assert!(s.try_close().is_ok(),"clean explicit close")}
fn aim(s:&mut DurableSession<'_>){s.movement(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,false).unwrap();s.select(7).unwrap()}
fn edit(s:&mut DurableSession<'_>,action:u32)->EditReceipt{s.edit_ray(s.info().live_revision,action).unwrap().unwrap()}
fn save(s:&mut DurableSession<'_>)->SaveReceipt{let i=s.info();s.save(i.live_revision,i.last_verified_digest).unwrap()}
fn id_at(s:&DurableSession<'_>,k:delta::Key)->u8{
    let v=s.game().view(Key{x:k.x,z:k.z}).unwrap();let raw=v.cells[k.cell as usize];
    s.game().game.world.policy.ids.iter().position(|&r|r==raw).unwrap()as u8
}
fn cells(s:&DurableSession<'_>)->Vec<(Key,owner::Entry,[u16;CELLS])>{
    let c=s.game().frame().center();let r=i32::from(s.game().frame().radius());let mut out=Vec::new();
    for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{let k=Key{x,z};out.push((k,s.game().entry(k).unwrap(),*s.game().view(k).unwrap().cells));}}out
}
fn pose(s:&DurableSession<'_>)->[u32;6]{let(p,y,q,v)=s.game().pose();[p[0],p[1],p[2],y,q,v].map(f32::to_bits)}
fn assert_blocked(s:&mut DurableSession<'_>){
    let i=s.info();assert!(i.blocked.is_some());
    assert_eq!(s.edit_ray(i.live_revision,1),Err(Error::Blocked));
    assert_eq!(s.move_window(Key{x:0,z:-1},MoveMode::KeepPose),Err(Error::Blocked));
    assert_eq!(s.save(i.live_revision,i.last_verified_digest),Err(Error::Blocked));
    assert_eq!(s.can_close(),Err(Error::Blocked));assert_eq!(s.info(),i);
}
fn pixel(s:&DurableSession<'_>,reg:&Registry)->u64{unsafe{
    // Fresh actual EGL context each comparison. No live GL object held
    // after this function; production JNI generation retirement separate.
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);
    let fb=Offscreen::new();let mut flat=render::Renderer::new().unwrap();flat.resize(W,H);
    let p=mesh::Palette::new(reg).unwrap();let mut stream=renderer::SectionRenderer::new(renderer::Limits{max_sections:9,max_cache_entries:9,max_cached_bytes:2*1024*1024,max_scratch_vertices:mesh::MAX_SECTION_VERTICES}).unwrap();
    s.game().verify_resident().unwrap();let(verts,stats)=reference::flat(s.game(),reg);
    fb.begin();flat.draw(&verts,1,&s.game().view_projection(W as f32/H as f32)).unwrap();let a=fb.snapshot();
    fb.begin();let work=stream.draw(s.game(),&p,W,H).unwrap();let b=fb.snapshot();
    assert_eq!(a.color,b.color);assert_eq!(a.depth,b.depth);assert_eq!(work.stats,stats);assert!(b.depth.chunks_exact(4).any(|x|x!=[255;4]));
    let mut h=0xcbf29ce484222325u64;for &v in b.color.iter().chain(&b.depth){h^=u64::from(v);h=h.wrapping_mul(0x100000001b3)}
    stream.destroy().unwrap();flat.destroy();fb.destroy();assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);h
}}
fn candidate_bytes(r:&Registry)->Vec<u8>{
    let mut g=Session::<true>::create(r,frame(),LIMIT,dl(),SEED,WORLD,START).unwrap();
    g.movement(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,false).unwrap();g.select(7).unwrap();assert_eq!(g.edit_ray(1,2).unwrap().unwrap().key,PLACEMENT);
    g.prepare_save(2).unwrap().bytes().to_vec()
}
fn child(t:&Temp,mode:&str,phase:&str,pixels:u64,expected:i32){
    let output=Command::new(std::env::current_exe().unwrap()).args(["--exact","section_play::durable::tests::process_child","--nocapture"])
        .env("SWD_DURABLE_CHILD_MODE",mode).env("SWD_DURABLE_CHILD_PATH",&t.0).env("SWD_DURABLE_CHILD_PHASE",phase).env("SWD_DURABLE_CHILD_PIXELS",pixels.to_string()).output().unwrap();
    assert_eq!(output.status.code(),Some(expected),"child {mode}/{phase}: {}",String::from_utf8_lossy(&output.stderr));
}
#[test]fn process_child(){
    let Ok(which)=std::env::var("SWD_DURABLE_CHILD_MODE")else{return};
    let path=PathBuf::from(std::env::var_os("SWD_DURABLE_CHILD_PATH").unwrap());let r=reg();
    match which.as_str(){
        "busy"=>assert!(matches!(open(&path,&r),Err(Error::Adapter(AdapterError::Store(StoreError::Busy))))),
        "reopen"=>{
            let mut s=open(&path,&r).unwrap();let i=s.info();assert_eq!((i.live_revision,i.saved_revision,i.last_verified_revision),(2,2,2));
            assert_eq!(id_at(&s,PLACEMENT),7);aim(&mut s);let expect=std::env::var("SWD_DURABLE_CHILD_PIXELS").unwrap().parse::<u64>().unwrap();
            assert_eq!(pixel(&s,&r),expect);assert_eq!(edit(&mut s,1).key,PLACEMENT);let receipt=save(&mut s);assert_eq!(receipt.revision,3);assert!(receipt.changed);assert_eq!(s.info().delta_entries,0);close(s);
        }
        "update-crash"=>{
            let mut s=open(&path,&r).unwrap();aim(&mut s);assert_eq!(edit(&mut s,2).key,PLACEMENT);
            let phase=std::env::var("SWD_DURABLE_CHILD_PHASE").unwrap();
            let cut=match phase.as_str(){"pending-fsynced"=>"pending-fsynced","update-published"=>"update-published","update-readback"=>"update-readback",_=>panic!("bad test cut")};
            s.store.inject(cut,true);let i=s.info();let _=s.save(i.live_revision,i.last_verified_digest);panic!("child didn't exit");
        }
        "create-crash"=>{
            let game=Session::<true>::create(&r,frame(),LIMIT,dl(),SEED,WORLD,START).unwrap();
            let mut store=open_store(File::open(&path).unwrap(),&r,dl(),SEED,WORLD).unwrap();
            let phase=std::env::var("SWD_DURABLE_CHILD_PHASE").unwrap();
            let cut=match phase.as_str(){"create-published"=>"create-published","pending-fsynced"=>"pending-fsynced",_=>panic!("bad test cut")};
            store.inject(cut,true);let _=DurableSession::finish_create(game,store,LIMIT,dl());panic!("child didn't exit");
        }
        _=>panic!("bad child mode"),
    }
}
#[test]fn actual_lease_two_process_pixels_save_discard_and_reopen(){
    let t=Temp::new();let r=reg();let mut s=create(&t,&r);
    assert_eq!(mode(&t.0),0o771);assert_eq!(mode(&t.0.join(filesdir::PRIVATE_CHILD)),0o700);assert_eq!(mode(&t.child()),0o700);
    assert_eq!(s.disk_status().unwrap(),Status::Ready);let initial=t.primary();assert_eq!(initial,s.expected);
    aim(&mut s);let base_pixels=pixel(&s,&r);let receipt=edit(&mut s,2);assert_eq!((receipt.key,receipt.after),(PLACEMENT,7));let placed_pixels=pixel(&s,&r);assert_ne!(base_pixels,placed_pixels);
    let i=s.info();let before=cells(&s);let pos=pose(&s);
    assert_eq!(s.save(i.live_revision,[0;32]),Err(Error::Stale));
    assert_eq!(s.save(i.live_revision-1,i.last_verified_digest),Err(Error::Stale));
    assert_eq!(s.info(),i);assert_eq!(cells(&s),before);assert_eq!(pose(&s),pos);assert_eq!(t.primary(),initial);
    assert_eq!(s.move_window(Key{x:0,z:-1},MoveMode::KeepPose),Err(Error::Game(GameError::Dirty)));
    let mut s=match s.try_close(){Err((s,e))=>{assert_eq!(e,Error::Game(GameError::Dirty));s},Ok(())=>panic!("dirty close")};
    child(&t,"busy","",0,0);
    let out=save(&mut s);assert_eq!(out.revision,2);assert!(out.changed);
    assert_eq!(out.old_digest,sha256(&initial));assert_eq!(out.digest,sha256(&t.primary()));assert_eq!(out.readback_bytes,t.primary().len());
    assert_eq!(out.total_ack_logical_bound,out.bridge_bound.total_logical_bound+out.prior_capacity+out.loaded_capacity-out.readback_bytes);
    assert_eq!(t.previous(),initial);assert_eq!(t.primary(),candidate_bytes(&r));
    let clean=s.info();assert_eq!((clean.live_revision,clean.saved_revision),(2,2));assert!(!s.game().entry(Key{x:0,z:-1}).unwrap().dirty);
    let no=save(&mut s);assert_eq!(no.revision,2);assert!(!no.changed);assert_eq!(out.digest,no.digest);close(s);
    // Distinct process/owner and independent real EGL context reload.
    child(&t,"reopen","",placed_pixels,0);
    let mut s=open(&t.0,&r).unwrap();assert_eq!(s.info().live_revision,3);assert_eq!(s.info().saved_revision,3);assert_eq!(id_at(&s,PLACEMENT),0);aim(&mut s);assert_eq!(pixel(&s,&r),base_pixels);
    let primary=t.primary();edit(&mut s,2);let before=cells(&s);let live=s.info();assert_eq!(live.live_revision,4);assert_eq!(live.saved_revision,3);
    assert_eq!(s.discard_reopen(false,live.live_revision,live.operation,CENTER,START),Err(Error::ConfirmRequired));
    assert_eq!(s.discard_reopen(true,live.live_revision,live.operation-1,CENTER,START),Err(Error::Stale));
    // Explicit invalid pose inside floor, do not silently choose another spawn.
    assert!(matches!(s.discard_reopen(true,live.live_revision,live.operation,CENTER,[8.5,0.1,8.5]),Err(Error::Game(GameError::BlockedPose))));
    assert_eq!(cells(&s),before);assert_eq!(t.primary(),primary);assert_eq!(s.info().live_revision,4);assert_eq!(s.info().saved_revision,3);
    let i=s.info();s.discard_reopen(true,i.live_revision,i.operation,CENTER,START).unwrap();assert_eq!(s.info().live_revision,3);assert_eq!(s.info().saved_revision,3);assert_eq!(s.info().lease,live.lease);
    aim(&mut s);assert_eq!(pixel(&s,&r),base_pixels);assert_eq!(t.primary(),primary);close(s);
    // Foreign world instance/seed never opens, creates over, or alters primary.
    assert!(matches!(DurableSession::open(t.fd(),&r,frame(),LIMIT,dl(),SEED,[0x54;16],START),Err(Error::Store(StoreError::NotReady(Status::Incompatible)))));
    assert!(matches!(DurableSession::create(t.fd(),&r,frame(),LIMIT,dl(),SEED,[0x54;16],START),Err(Error::Store(StoreError::NotReady(Status::Incompatible)))));
    assert_eq!(t.primary(),primary);
    println!("PASS actual durable world two-process Ready reopen and independent EGL pixel parity, exact CAS/no-op, confirmed discard, dirty lease and foreign identity; synthetic base pixel digest={base_pixels:016x}, placed={placed_pixels:016x}; saved rev2→fresh process3");
}
#[test]fn actual_indeterminate_candidate_and_old_reconciliation(){
    let t=Temp::new();let r=reg();let mut s=create(&t,&r);let old=t.primary();aim(&mut s);edit(&mut s,2);
    s.store.inject("update-published",false);let i=s.info();
    assert!(matches!(s.save(i.live_revision,i.last_verified_digest),Err(Error::Store(StoreError::Indeterminate("update-published",_)))));
    assert_eq!(t.primary(),candidate_bytes(&r));assert_eq!(s.info().saved_revision,1);assert_blocked(&mut s);
    let i=s.info();assert_eq!(s.reconcile(i.live_revision,i.operation-1),Err(Error::Stale));assert_blocked(&mut s);
    assert_eq!(s.reconcile(i.live_revision,i.operation),Ok(Reconcile::CandidateCommitted));assert_eq!(s.info().saved_revision,2);assert_eq!(s.info().last_verified_digest,sha256(&t.primary()));assert_eq!(t.previous(),old);assert!(s.can_close().is_ok());close(s);

    let t=Temp::new();let mut s=create(&t,&r);let old=t.primary();aim(&mut s);edit(&mut s,2);
    s.store.inject("pending-fsynced",false);let i=s.info();
    assert!(matches!(s.save(i.live_revision,i.last_verified_digest),Err(Error::Store(StoreError::Io("pending-fsynced",_)))));
    assert_eq!(t.primary(),old);assert_eq!(s.disk_status().unwrap(),Status::RecoveryRequired);assert_blocked(&mut s);
    let i=s.info();assert!(matches!(s.reconcile(i.live_revision,i.operation),Err(Error::Store(StoreError::NotReady(Status::RecoveryRequired)))));
    let i=s.info();assert!(matches!(s.discard_reopen(true,i.live_revision,i.operation,CENTER,START),Err(Error::Store(StoreError::NotReady(Status::RecoveryRequired)))));
    assert_blocked(&mut s);
    // Explicit test-only recovery operation using exact inspected pending
    // bytes; NOT live adapter auto cleanup. Primary remains old.
    let inspected=s.store.inspect().unwrap();let pending=inspected.entry(store::Part::Pending).raw_bytes().unwrap();
    assert_eq!(pending,candidate_bytes(&r));s.store.discard_staging(store::Part::Pending,pending).unwrap();
    assert_eq!(s.disk_status().unwrap(),Status::Ready);let i=s.info();
    assert_eq!(s.reconcile(i.live_revision,i.operation),Ok(Reconcile::OldAuthoritative{dirty:true}));
    assert_eq!(t.primary(),old);assert_eq!(s.info().saved_revision,1);assert_eq!(s.info().live_revision,2);assert_eq!(s.can_close(),Err(Error::Game(GameError::Dirty)));
    s.store.inject("never",false);assert_eq!(save(&mut s).revision,2);close(s);
}
#[test]fn actual_crash_cuts_no_fallback(){
    let r=reg();let expected=candidate_bytes(&r);
    for (phase,published) in [("pending-fsynced",false),("update-published",true),("update-readback",true)]{
        let t=Temp::new();let s=create(&t,&r);let old=t.primary();close(s);
        child(&t,"update-crash",phase,0,93);
        if published{
            assert_eq!(t.primary(),expected);assert_eq!(t.previous(),old);
            let mut s=open(&t.0,&r).unwrap();assert_eq!(s.info().live_revision,2);assert_eq!(s.info().saved_revision,2);assert_eq!(id_at(&s,PLACEMENT),7);aim(&mut s);pixel(&s,&r);close(s);
        }else{
            assert_eq!(t.primary(),old);assert!(t.child().join(".world.swd1.pending").exists());
            assert!(matches!(open(&t.0,&r),Err(Error::Store(StoreError::NotReady(Status::RecoveryRequired)))));
            assert_eq!(t.primary(),old);
        }
    }
    for (phase,published)in [("pending-fsynced",false),("create-published",true)]{
        let t=Temp::new();child(&t,"create-crash",phase,0,93);
        if published{let s=open(&t.0,&r).unwrap();assert_eq!(s.info().live_revision,1);close(s);}
        else{assert!(!t.child().join("world.swd1").exists());assert!(t.child().join(".world.swd1.pending").exists());assert!(matches!(open(&t.0,&r),Err(Error::Store(StoreError::NotReady(Status::RecoveryRequired)))));}
    }
    println!("PASS actual durable bridge process exits: before publication residue refuses; after publication explicit Ready reopen exact candidate; no fallback");
}
#[test]fn invalid_identity_pose_and_no_implicit_create(){
    let t=Temp::new();let r=reg();
    assert!(matches!(DurableSession::create(t.fd(),&r,frame(),LIMIT,dl(),SEED,[0;16],START),Err(Error::Game(GameError::Delta(delta::Error::Identity)))));
    assert!(!t.0.join(filesdir::PRIVATE_CHILD).exists());
    assert!(matches!(DurableSession::create(t.fd(),&r,frame(),LIMIT,dl(),SEED,WORLD,[8.5,0.1,8.5]),Err(Error::Game(GameError::BlockedPose))));
    assert!(!t.0.join(filesdir::PRIVATE_CHILD).exists());
    assert!(matches!(open(&t.0,&r),Err(Error::Store(StoreError::NotReady(Status::Empty)))));
    assert!(!t.child().join("world.swd1").exists());let s=create(&t,&r);let old=t.primary();close(s);
    assert!(matches!(DurableSession::create(t.fd(),&r,frame(),LIMIT,dl(),SEED,WORLD,START),Err(Error::Store(StoreError::NotReady(Status::Ready)))));
    assert_eq!(t.primary(),old);
}

fn blocked_residue<'r>(t:&Temp,r:&'r Registry)->DurableSession<'r>{
    let mut s=create(t,r);aim(&mut s);edit(&mut s,2);
    s.store.inject("pending-fsynced",false);let i=s.info();
    assert!(matches!(s.save(i.live_revision,i.last_verified_digest),Err(Error::Store(StoreError::Io("pending-fsynced",_)))));
    assert_eq!(s.disk_status().unwrap(),Status::RecoveryRequired);s
}
fn runtime<'r>(s:DurableSession<'r>)->super::recovery::Runtime<'r>{
    match super::recovery::Runtime::new(s){Ok(v)=>v,Err((_s,e))=>panic!("runtime init {e:?}")}
}
#[test]fn explicit_recovery_abandon_exact_gl_lease_operation_no_disk_write(){unsafe{
    use super::recovery::Unresolved;
    let t=Temp::new();let r=reg();let s=blocked_residue(&t,&r);let old=t.primary();
    let pending_path=t.child().join(".world.swd1.pending");let pending=fs::read(&pending_path).unwrap();assert_eq!(pending,candidate_bytes(&r));
    let mut run=runtime(s);let i=run.info();
    assert_ne!(i.live_revision,i.saved_revision);
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());
    let other=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!other.is_null()&&other!=ctx);
    assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);run.attach(1).unwrap();let fb=Offscreen::new();fb.begin();assert!(run.draw(1,W,H).unwrap().draws>0);fb.destroy();
    let token=run.prepare_recovery_abandon().unwrap();assert_eq!(token.reason(),Unresolved::NotReady(Status::RecoveryRequired));assert_eq!(token.lease(),i.lease);assert_eq!(token.operation(),i.operation);assert_eq!(token.generation(),1);
    run=match run.abandon_for_recovery(token,false){Err((v,e))=>{assert_eq!(e,Error::ConfirmRequired);v},Ok(_)=>panic!("unconfirmed abandon")};
    let token=run.prepare_recovery_abandon().unwrap();
    run=match run.abandon_for_recovery(token,true){Err((v,e))=>{assert_eq!(e,Error::GlActive);v},Ok(_)=>panic!("active GL abandon")};
    child(&t,"busy","",0,0);assert_eq!(t.primary(),old);assert_eq!(fs::read(&pending_path).unwrap(),pending);
    let token=run.prepare_recovery_abandon().unwrap();let k=run.info();
    assert!(matches!(run.reconcile(k.live_revision,k.operation),Err(Error::Store(StoreError::NotReady(Status::RecoveryRequired)))));
    run=match run.abandon_for_recovery(token,true){Err((v,e))=>{assert_eq!(e,Error::Stale);v},Ok(_)=>panic!("stale operation abandon")};
    // Real foreign unshared context cannot retire old owner GL names.
    assert_ne!(eglMakeCurrent(d,surf,surf,other),0);assert_eq!(run.release(1),Err(Error::GlContext));assert_eq!(run.active_generation(),Some(1));
    let token=run.prepare_recovery_abandon().unwrap();run=match run.abandon_for_recovery(token,true){Err((v,e))=>{assert_eq!(e,Error::GlActive);v},Ok(_)=>panic!("foreign GL abandon")};
    assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);assert_eq!(run.release(2),Err(Error::GlContext));run.release(1).unwrap();assert_eq!(run.active_generation(),None);
    // A new actual generation makes prior confirmation stale even after
    // both generations were successfully retired.
    let token=run.prepare_recovery_abandon().unwrap();assert_ne!(eglMakeCurrent(d,surf,surf,other),0);run.attach(2).unwrap();run.release(2).unwrap();
    run=match run.abandon_for_recovery(token,true){Err((v,e))=>{assert_eq!(e,Error::Stale);v},Ok(_)=>panic!("stale GL generation token")};
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroyContext(d,other),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);
    // Foreign lease token (same synthetic world identity on another actual
    // directory) cannot release this session.
    let other_temp=Temp::new();let mut other_run=runtime(blocked_residue(&other_temp,&r));
    let foreign=other_run.prepare_recovery_abandon().unwrap();
    run=match run.abandon_for_recovery(foreign,true){Err((v,e))=>{assert_eq!(e,Error::Stale);v},Ok(_)=>panic!("foreign lease token")};
    let q=other_run.prepare_recovery_abandon().unwrap();assert!(other_run.abandon_for_recovery(q,true).is_ok());
    let token=run.prepare_recovery_abandon().unwrap();assert_eq!(token.generation(),2);let before=run.info();
    let receipt=match run.abandon_for_recovery(token,true){Ok(v)=>v,Err((_run,e))=>panic!("abandon {e:?}")};
    assert_eq!(receipt.lease,before.lease);assert_eq!(receipt.operation,before.operation);assert!(receipt.discarded_unacknowledged_edits);
    assert_eq!(t.primary(),old);assert_eq!(fs::read(&pending_path).unwrap(),pending);
    // Lease released, but next explicit Game open does not silently
    // recover: authoritative namespace still RecoveryRequired.
    assert!(matches!(open(&t.0,&r),Err(Error::Store(StoreError::NotReady(Status::RecoveryRequired)))));
    let mut store=open_store(t.fd(),&r,dl(),SEED,WORLD).unwrap();assert_eq!(store.status().unwrap(),Status::RecoveryRequired);
    let snapshot=store.inspect().unwrap();let stage=snapshot.entry(store::Part::Pending).raw_bytes().unwrap();assert_eq!(stage,pending);
    // Separate explicit test recovery, not abandonment behavior.
    store.discard_staging(store::Part::Pending,stage).unwrap();drop(store);
    let s=open(&t.0,&r).unwrap();assert_eq!(s.info().live_revision,1);assert_eq!(id_at(&s,PLACEMENT),0);assert_eq!(t.primary(),old);close(s);
    println!("PASS explicit recovery-abandon requires exact lease/operation/generation and live GL retirement, no file mutation, releases lease, unresolved reopen refused");
}}
#[test]fn recovery_abandon_refuses_resolvable_ready_candidate(){
    let t=Temp::new();let r=reg();let mut s=create(&t,&r);aim(&mut s);edit(&mut s,2);
    s.store.inject("update-published",false);let i=s.info();assert!(matches!(s.save(i.live_revision,i.last_verified_digest),Err(Error::Store(StoreError::Indeterminate("update-published",_)))));
    let mut run=runtime(s);assert_eq!(run.disk_status().unwrap(),Status::Ready);
    assert!(matches!(run.prepare_recovery_abandon(),Err(Error::RecoveryResolved)));
    let i=run.info();assert_eq!(run.reconcile(i.live_revision,i.operation),Ok(Reconcile::CandidateCommitted));
    assert!(matches!(run.prepare_recovery_abandon(),Err(Error::Invariant)));assert!(run.try_close().is_ok());
}

#[test]fn actual_full_wire_max_readback_extra_eof_byte(){
    let t=Temp::new();let r=reg();let big=generator::saveable_limits(delta::MAX_ENTRIES).unwrap();
    let clean=DurableSession::create(t.fd(),&r,frame(),LIMIT,big,SEED,WORLD,START).unwrap();let empty=t.primary();close(clean);
    // Authored exact full-size SWD1 fixture, including one actual ray target
    // plus far cells, through genuine checked Delta and Store CAS.
    let id=generator::identity(&r,SEED,WORLD).unwrap();let mut d=delta::Delta::new(id,big).unwrap();
    assert!(d.edit(1,PLACEMENT,0,7,&generator::base).unwrap());
    for n in 0..delta::MAX_ENTRIES-1{
        let k=delta::Key{x:100+(n/CELLS)as i32,z:100,cell:(n%CELLS)as u16};
        let old=generator::base(id,k);assert!(d.edit(d.revision(),k,old,(old+1)%8,&generator::base).unwrap());
    }
    let full=d.encode(&generator::base).unwrap();assert_eq!(full.len(),MAX_SAVE_WIRE);
    let mut store=open_store(t.fd(),&r,big,SEED,WORLD).unwrap();store.update(&empty,&full).unwrap();
    let loaded=store.load().unwrap();assert_eq!(loaded.bytes,full);assert_eq!(loaded.bytes.capacity(),MAX_READ_CAPACITY);drop(store);
    let mut s=DurableSession::open(t.fd(),&r,frame(),LIMIT,big,SEED,WORLD,START).unwrap();
    assert_eq!(s.info().delta_entries,delta::MAX_ENTRIES);assert_eq!(s.expected.capacity(),MAX_READ_CAPACITY);
    let no=save(&mut s);assert!(!no.changed);assert_eq!(no.loaded_capacity,MAX_READ_CAPACITY);assert_eq!(no.readback_bytes,MAX_SAVE_WIRE);
    assert_eq!(no.total_ack_logical_bound,no.bridge_bound.total_logical_bound+no.prior_capacity+1);
    aim(&mut s);assert_eq!(edit(&mut s,1).key,PLACEMENT);assert_eq!(s.info().delta_entries,delta::MAX_ENTRIES-1);let smaller=save(&mut s);assert!(smaller.changed);
    assert_eq!(edit(&mut s,2).key,PLACEMENT);assert_eq!(s.info().delta_entries,delta::MAX_ENTRIES);
    s.store.inject("update-published",false);let i=s.info();
    assert!(matches!(s.save(i.live_revision,i.last_verified_digest),Err(Error::Store(StoreError::Indeterminate("update-published",_)))));
    let mut run=runtime(s);
    // Ready exact full-size candidate is resolvable, not recovery-abandon.
    assert!(matches!(run.prepare_recovery_abandon(),Err(Error::RecoveryResolved)));
    let i=run.info();assert_eq!(run.reconcile(i.live_revision,i.operation),Ok(Reconcile::CandidateCommitted));assert_eq!(run.info().saved_revision,i.live_revision);assert!(run.try_close().is_ok());
    let mut s=DurableSession::open(t.fd(),&r,frame(),LIMIT,big,SEED,WORLD,START).unwrap();assert_eq!(s.info().delta_entries,delta::MAX_ENTRIES);
    aim(&mut s);edit(&mut s,1);let i=s.info();s.discard_reopen(true,i.live_revision,i.operation,CENTER,START).unwrap();
    assert_eq!(s.info().delta_entries,delta::MAX_ENTRIES);assert_eq!(id_at(&s,PLACEMENT),7);assert_eq!(s.expected.capacity(),MAX_READ_CAPACITY);close(s);
}
#[test]fn failed_gl_cleanup_cannot_be_retried_as_false_retirement(){unsafe{
    unsafe extern "C"{fn glEnable(cap:u32);}
    let t=Temp::new();let r=reg();let s=blocked_residue(&t,&r);let old=t.primary();let pending=fs::read(t.child().join(".world.swd1.pending")).unwrap();
    let mut run=runtime(s);
    let d=eglGetDisplay(ptr::null_mut());assert!(!d.is_null());let(mut x,mut y)=(0,0);assert_ne!(eglInitialize(d,&mut x,&mut y),0);assert_ne!(eglBindAPI(0x30a0),0);
    let attr=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3038];let mut config=ptr::null_mut();let mut n=0;assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut config,1,&mut n),0);assert_eq!(n,1);
    let surf=eglCreatePbufferSurface(d,config,[0x3057,W,0x3056,H,0x3038].as_ptr());assert!(!surf.is_null());
    let ctx=eglCreateContext(d,config,ptr::null_mut(),[0x3098,3,0x3038].as_ptr());assert!(!ctx.is_null());assert_ne!(eglMakeCurrent(d,surf,surf,ctx),0);run.attach(1).unwrap();
    // Real GL error: destroy cannot certify cleanup; a second empty local
    // deletion is not proof of actual renderer retirement.
    glEnable(0xffffffff);
    assert_eq!(run.release(1),Err(Error::GlContext));assert_eq!(run.active_generation(),Some(1));
    assert_eq!(run.release(1),Err(Error::GlContext));assert_eq!(run.draw(1,W,H),Err(Error::GlContext));
    let q=run.prepare_recovery_abandon().unwrap();run=match run.abandon_for_recovery(q,true){Err((v,e))=>{assert_eq!(e,Error::GlActive);v},Ok(_)=>panic!("false retired")};
    assert_eq!(t.primary(),old);assert_eq!(fs::read(t.child().join(".world.swd1.pending")).unwrap(),pending);child(&t,"busy","",0,0);
    // Test teardown only: actually destroy context, drop object as process
    // death would. No explicit abandon success or clean state claimed.
    assert_ne!(eglMakeCurrent(d,ptr::null_mut(),ptr::null_mut(),ptr::null_mut()),0);assert_ne!(eglDestroyContext(d,ctx),0);assert_ne!(eglDestroySurface(d,surf),0);assert_ne!(eglTerminate(d),0);drop(run);
    assert!(matches!(open(&t.0,&r),Err(Error::Store(StoreError::NotReady(Status::RecoveryRequired)))));
}}
