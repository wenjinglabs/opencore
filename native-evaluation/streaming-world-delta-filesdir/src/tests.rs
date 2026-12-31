//! All fixtures here are authored synthetic private temporary directories.
use super::*;
use std::{ffi::CString,fs::{self,DirBuilder},path::{Path,PathBuf},
    os::unix::{ffi::OsStrExt,fs::{DirBuilderExt,PermissionsExt,symlink}},
    process::Command,sync::{Mutex,MutexGuard,atomic::{AtomicU64,Ordering}}};
use streaming_world_delta_store::store::{Status,Part};
type S=DeltaStore<fn(Identity,Key)->u8>;
static SERIAL:Mutex<()>=Mutex::new(());
static N:AtomicU64=AtomicU64::new(1);
fn serial()->MutexGuard<'static,()>{SERIAL.lock().unwrap_or_else(|e|e.into_inner())}
struct Temp(PathBuf);
impl Temp{
    fn new(mode:u32)->Self{
        let p=std::env::temp_dir().join(format!("swd-filesdir-tests-{}-{}",std::process::id(),N.fetch_add(1,Ordering::Relaxed)));
        DirBuilder::new().mode(0o700).create(&p).unwrap();
        // Synthetic framework fixture only; adapter never modifies modes.
        fs::set_permissions(&p,fs::Permissions::from_mode(mode)).unwrap();Self(p)
    }
    fn child(&self)->PathBuf{self.0.join(PRIVATE_CHILD)}
    fn store(&self)->PathBuf{self.child().join("streaming-world-delta-v1")}
}
impl Drop for Temp{
    fn drop(&mut self){let _=fs::set_permissions(&self.0,fs::Permissions::from_mode(0o700));let _=fs::remove_dir_all(&self.0);}
}
fn identity()->Identity{Identity{seed:913,generator:[0x13;32],registry:[0x42;32],world:[0x71;16]}}
fn limits()->Limits{Limits{entries:16,peak_backing:64*1024}}
fn generate(id:Identity,k:Key)->u8{(id.seed.wrapping_add(k.x).wrapping_add(k.z).wrapping_add(i32::from(k.cell))&7)as u8}
fn open(p:&Path)->R<S>{open_app_files_dir(File::open(p).unwrap(),identity(),limits(),generate as fn(Identity,Key)->u8)}
fn mode(p:&Path)->u32{fs::symlink_metadata(p).unwrap().mode()&0o7777}
fn frame_pair()->(Vec<u8>,Vec<u8>){
    let mut d=Delta::new(identity(),limits()).unwrap();let old=d.encode(&generate).unwrap();
    let k=Key{x:-4,z:3,cell:7};let b=generate(identity(),k);
    d.edit(1,k,b,(b+1)%8,&generate).unwrap();
    (old,d.encode(&generate).unwrap())
}
fn make_dir(p:&Path,mode:u32){DirBuilder::new().mode(0o700).create(p).unwrap();fs::set_permissions(p,fs::Permissions::from_mode(mode)).unwrap();}
fn names(p:&Path)->Vec<std::ffi::OsString>{let mut v:Vec<_>=fs::read_dir(p).unwrap().map(|e|e.unwrap().file_name()).collect();v.sort();v}
#[test]fn app_like_parent_exact_store_and_legacy_unchanged(){
    let _guard=serial();
    // These are synthetic unrelated legacy stand-ins, not user saves.
    for parent_mode in [0o700,0o771]{
        let t=Temp::new(parent_mode);let legacy=[("legacy.vxl",b"VXL".as_slice()),("legacy.vxs",b"VXS"),("legacy.nwp",b"NWP")];
        for (p,b) in legacy{fs::write(t.0.join(p),b).unwrap()}
        let prior:Vec<_>=legacy.iter().map(|(p,_)|fs::metadata(t.0.join(p)).unwrap()).collect();
        let (a,b)=frame_pair();
        let mut store=open(&t.0).unwrap();
        assert_eq!(mode(&t.0),parent_mode);assert_eq!(mode(&t.child()),0o700);
        assert_eq!(store.status(),Ok(Status::Empty));
        assert!(!t.store().join("world.swd1").exists());
        store.create(&a).unwrap();store.update(&a,&b).unwrap();assert_eq!(store.load().unwrap().bytes,b);
        let inspect=store.inspect().unwrap();assert_eq!(inspect.entry(Part::Previous).raw_bytes().unwrap(),a);
        let wrapper_before=fs::metadata(t.child()).unwrap();drop(store);
        assert_eq!(open(&t.0).unwrap().load().unwrap().bytes,b);
        assert!(stable(&wrapper_before,&fs::metadata(t.child()).unwrap()));
        assert_eq!(mode(&t.0),parent_mode);assert_eq!(mode(&t.child()),0o700);
        for (i,(p,expected)) in legacy.into_iter().enumerate(){
            let path=t.0.join(p);assert_eq!(fs::read(&path).unwrap(),expected);
            let m=fs::metadata(path).unwrap();
            assert!(stable(&prior[i],&m));assert_eq!(m.mtime(),prior[i].mtime());assert_eq!(m.mtime_nsec(),prior[i].mtime_nsec());
        }
    }
}
#[test]fn reject_parent_mode_identity_and_type_before_child_creation(){
    let _guard=serial();
    for bad in [0o755,0o777,0o770,0o710,0o775,0o701,0o1700,0o2700,0o4700,0o1771,0o2771]{
        let t=Temp::new(bad);assert_eq!(mode(&t.0),bad);
        assert!(matches!(open(&t.0),Err(AdapterError::Parent)),"mode={bad:o}");
        assert_eq!(mode(&t.0),bad);assert!(names(&t.0).is_empty());
    }
    let t=Temp::new(0o700);let file=t.0.join("ordinary");
    fs::write(&file,b"untouched").unwrap();
    assert!(matches!(open_private_child(&File::open(&file).unwrap()),Err(AdapterError::Parent)));
    assert_eq!(fs::read(&file).unwrap(),b"untouched");
    // Actual lstat credentials are checked on every gate. Independent pure
    // inputs exercise mismatching owner/group without privileged chown.
    for (uid,gid) in [(1001,1001),(1000,1001),(1001,1000)]{
        assert!(!allowed_parent(true,uid,gid,0o771,1000,1000));
        assert!(!allowed_child(true,uid,gid,0o700,1000,1000));
    }
    assert!(!allowed_parent(false,1000,1000,0o771,1000,1000));
    assert!(!allowed_child(false,1000,1000,0o700,1000,1000));
}
#[test]fn malformed_identity_fails_without_wrapper(){
    let _guard=serial();let t=Temp::new(0o771);
    let bad=Identity{world:[0;16],..identity()};
    assert!(Delta::new(bad,limits()).is_err());
    assert!(matches!(open_app_files_dir(File::open(&t.0).unwrap(),bad,limits(),generate),Err(AdapterError::Store(StoreError::InvalidBytes(_)))));
    assert!(names(&t.0).is_empty());
}
#[test]fn reject_wrong_existing_child_permissions_without_chmod(){
    let _guard=serial();
    for bad in [0o755,0o771,0o770,0o500,0o1700,0o2700,0o4700]{
        let t=Temp::new(0o771);let child=t.child();make_dir(&child,bad);
        let before=fs::metadata(&child).unwrap();
        assert!(matches!(open(&t.0),Err(AdapterError::Child)|Err(AdapterError::Io(..))),"mode={bad:o}");
        assert_eq!(mode(&child),bad);assert_eq!(mode(&t.0),0o771);
        assert!(stable(&before,&fs::metadata(&child).unwrap()));
        assert!(!t.store().exists());
    }
}
#[test]fn reject_symlink_regular_hardlink_fifo_and_dangling(){
    let _guard=serial();
    unsafe extern "C"{fn mkfifo(path:*const std::ffi::c_char,mode:u32)->c_int;}
    let t=Temp::new(0o771);let external=Temp::new(0o700);
    let child=t.child();let sentinel=external.0.join("sentinel");fs::write(&sentinel,b"foreign").unwrap();
    symlink(&external.0,&child).unwrap();
    assert!(open(&t.0).is_err());assert!(fs::symlink_metadata(&child).unwrap().file_type().is_symlink());
    assert_eq!(names(&external.0),vec![std::ffi::OsString::from("sentinel")]);assert_eq!(fs::read(&sentinel).unwrap(),b"foreign");
    fs::remove_file(&child).unwrap();
    symlink(external.0.join("nonexistent"),&child).unwrap();
    assert!(open(&t.0).is_err());assert!(fs::symlink_metadata(&child).unwrap().file_type().is_symlink());
    fs::remove_file(&child).unwrap();
    fs::write(&child,b"regular").unwrap();assert!(open(&t.0).is_err());assert_eq!(fs::read(&child).unwrap(),b"regular");
    fs::remove_file(&child).unwrap();
    fs::hard_link(&sentinel,&child).unwrap();assert!(open(&t.0).is_err());
    assert_eq!(fs::metadata(&sentinel).unwrap().nlink(),2);assert_eq!(fs::read(&child).unwrap(),b"foreign");
    fs::remove_file(&child).unwrap();
    let fifo=CString::new(child.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe{mkfifo(fifo.as_ptr(),0o600)},0);assert!(open(&t.0).is_err());
    use std::os::unix::fs::FileTypeExt;assert!(fs::symlink_metadata(&child).unwrap().file_type().is_fifo());
    assert_eq!(mode(&t.0),0o771);
}
#[test]fn anchored_parent_not_reopened_by_path(){
    let _guard=serial();let root=Temp::new(0o700);
    let original=root.0.join("framework");make_dir(&original,0o771);
    let anchored=File::open(&original).unwrap();let renamed=root.0.join("anchored");
    fs::rename(&original,&renamed).unwrap();make_dir(&original,0o771);
    fs::write(original.join("sentinel"),b"replacement").unwrap();
    let mut store=open_app_files_dir(anchored,identity(),limits(),generate).unwrap();
    let (a,_)=frame_pair();store.create(&a).unwrap();drop(store);
    assert_eq!(fs::read(renamed.join(PRIVATE_CHILD).join("streaming-world-delta-v1").join("world.swd1")).unwrap(),a);
    assert!(!original.join(PRIVATE_CHILD).exists());assert_eq!(fs::read(original.join("sentinel")).unwrap(),b"replacement");
    assert_eq!(mode(&original),0o771);assert_eq!(mode(&renamed),0o771);
}
#[test]fn wrapper_existing_nested_hostile_still_refused_by_store(){
    let _guard=serial();let t=Temp::new(0o771);make_dir(&t.child(),0o700);
    let external=Temp::new(0o700);let sentinel=external.0.join("sentinel");fs::write(&sentinel,b"foreign").unwrap();
    symlink(&external.0,t.store()).unwrap();
    assert!(matches!(open(&t.0),Err(AdapterError::Store(_))));
    assert_eq!(names(&external.0),vec![std::ffi::OsString::from("sentinel")]);assert_eq!(fs::read(&sentinel).unwrap(),b"foreign");
    assert_eq!(mode(&t.child()),0o700);assert_eq!(mode(&t.0),0o771);
}
#[test]fn busy_child_only(){
    let Some(path)=std::env::var_os("SWD_FILESDIR_SYNTHETIC_BUSY_CHILD")else{return};
    assert!(matches!(open(Path::new(&path)),Err(AdapterError::Store(StoreError::Busy))));
}
#[test]fn cross_process_busy_same_anchored_namespace(){
    let _guard=serial();let t=Temp::new(0o771);let (a,_)=frame_pair();let mut held=open(&t.0).unwrap();held.create(&a).unwrap();
    assert!(matches!(open(&t.0),Err(AdapterError::Store(StoreError::Busy))));
    let result=Command::new(std::env::current_exe().unwrap())
        .arg("--exact").arg("tests::busy_child_only")
        .env("SWD_FILESDIR_SYNTHETIC_BUSY_CHILD",&t.0).output().unwrap();
    assert!(result.status.success(),"{:?}",String::from_utf8_lossy(&result.stdout));
    assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
    assert_eq!(held.load().unwrap().bytes,a);drop(held);
    assert_eq!(open(&t.0).unwrap().load().unwrap().bytes,a);
}
