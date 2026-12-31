//! Only synthetic private temporary directories, including process crash cuts.
use crate::{delta::{Identity,Limits,Key,Delta,MAX_ENTRIES,CELLS},store::{DeltaStore,Part,Entry,Status,Error,Invalid,Commit,MAX_BYTES}};
use std::{fs::{self,File,OpenOptions,DirBuilder},io::Write,path::{Path,PathBuf},
    os::unix::fs::{DirBuilderExt,PermissionsExt,OpenOptionsExt,symlink},process::Command,
    sync::{Mutex,MutexGuard,atomic::{AtomicU64,Ordering}}};
type TestStore=DeltaStore<fn(Identity,Key)->u8>;
static N:AtomicU64=AtomicU64::new(1);
// Serialize parent store tests: an unrelated process fork from parallel
// test threads can briefly inherit another test's CLOEXEC flock fd before
// exec. Nonblocking Busy is correct; avoid transient unrelated test races.
static SERIAL:Mutex<()>=Mutex::new(());
fn serial()->MutexGuard<'static,()>{SERIAL.lock().unwrap_or_else(|e|e.into_inner())}
const CHILD:&str="streaming-world-delta-v1";
const PRIMARY:&str="world.swd1";
const PREVIOUS:&str=".world.swd1.previous";
const PENDING:&str=".world.swd1.pending";
const BACKUP:&str=".world.swd1.backup-pending";
const LOCK:&str=".world-lock";
struct Temp(PathBuf);
impl Temp{
    fn new()->Self{
        let p=std::env::temp_dir().join(format!("swd-store-tests-{}-{}",std::process::id(),N.fetch_add(1,Ordering::Relaxed)));
        DirBuilder::new().mode(0o700).create(&p).unwrap();Self(p)
    }
    fn child(&self)->PathBuf{self.0.join(CHILD)}
    fn file(&self,n:&str)->PathBuf{self.child().join(n)}
}
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn identity()->Identity{Identity{seed:2031,generator:[0x31;32],registry:[0x8c;32],world:[0x21;16]}}
fn limits()->Limits{Limits{entries:MAX_ENTRIES,peak_backing:2*1024*1024}}
fn base(id:Identity,k:Key)->u8{(id.seed.wrapping_add(k.x.wrapping_mul(31)).wrapping_add(k.z.wrapping_mul(7)).wrapping_add(i32::from(k.cell))&7)as u8}
fn open(path:&Path)->Result<TestStore,Error>{DeltaStore::open_parent(File::open(path).unwrap(),identity(),limits(),base as fn(Identity,Key)->u8)}
fn frames(id:Identity,n:usize)->Vec<u8>{
    let mut d=Delta::new(id,limits()).unwrap();
    for i in 0..n{let k=Key{x:(i/CELLS)as i32-2,z:1,cell:(i%CELLS)as u16};let old=base(id,k);assert_eq!(d.edit(d.revision(),k,old,(old+1)%8,&base),Ok(true));}
    d.encode(&base).unwrap()
}
fn alternate()->Vec<u8>{
    let id=identity();let mut d=Delta::new(id,limits()).unwrap();let k=Key{x:99,z:-9,cell:123};let old=base(id,k);
    d.edit(1,k,old,(old+1)%8,&base).unwrap();d.encode(&base).unwrap()
}
fn private_write(path:&Path,bytes:&[u8]){
    let mut f=OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path).unwrap();
    f.write_all(bytes).unwrap();f.sync_all().unwrap();
}
fn private_mkdir(p:&Path){DirBuilder::new().mode(0o700).create(p).unwrap()}
fn loaded(s:&TestStore)->Vec<u8>{s.load().unwrap().bytes}
fn old_new()->(Vec<u8>,Vec<u8>,Vec<u8>){(frames(identity(),0),frames(identity(),1),frames(identity(),3))}
fn raw<'a>(i:&'a crate::store::Inspection,p:Part)->&'a[u8]{i.entry(p).raw_bytes().unwrap()}
fn discard_all(s:&mut TestStore){
    let i=s.inspect().unwrap();
    for p in [Part::Pending,Part::BackupPending]{
        if !matches!(i.entry(p),Entry::Missing){let b=i.entry(p).raw_bytes().expect("bounded synthetic stage");s.discard_staging(p,b).unwrap();}
    }
}
fn crc32(b:&[u8])->u32{let mut s=!0u32;for &x in b{s^=u32::from(x);for _ in 0..8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1));}}!s}
fn repair(b:&mut[u8]){let n=b.len();let crc=crc32(&b[..n-4]);b[n-4..].copy_from_slice(&crc.to_le_bytes());}
fn assert_no_stages(t:&Temp){assert!(!t.file(PENDING).exists()&&!t.file(BACKUP).exists());}

#[test]fn exact_create_cas_revision_backup_and_noop(){
    let _serial=serial();
    let t=Temp::new();let(a,b,c)=old_new();let mut s=open(&t.0).unwrap();
    assert_eq!(s.status(),Ok(Status::Empty));assert_eq!(s.load(),Err(Error::NotReady(Status::Empty)));
    assert_eq!(s.create(&b),Err(Error::Revision));let mut rev1_nonempty=b.clone();rev1_nonempty[92..100].copy_from_slice(&1u64.to_le_bytes());repair(&mut rev1_nonempty);
    assert_eq!(s.create(&rev1_nonempty),Err(Error::Revision));
    assert_eq!(s.create(&a),Ok(Commit{revision:1,changed:true}));assert_eq!(loaded(&s),a);assert_eq!(s.create(&a),Err(Error::NotReady(Status::Ready)));
    assert_eq!(s.update(&a,&a),Ok(Commit{revision:1,changed:false}));assert!(!t.file(PREVIOUS).exists());assert_no_stages(&t);
    assert_eq!(s.update(&a,&b),Ok(Commit{revision:2,changed:true}));assert_eq!(loaded(&s),b);
    assert_eq!(fs::read(t.file(PREVIOUS)).unwrap(),a);
    let alt=alternate();assert_eq!(s.update(&alt,&c),Err(Error::Conflict));assert_eq!(s.update(&b,&alt),Err(Error::Revision));
    assert_eq!(s.update(&b,&a),Err(Error::Revision));assert_eq!(loaded(&s),b);assert_no_stages(&t);
    assert_eq!(s.update(&b,&c),Ok(Commit{revision:4,changed:true}));assert_eq!(loaded(&s),c);assert_eq!(fs::read(t.file(PREVIOUS)).unwrap(),b);
    assert_eq!(s.update(&c,&c),Ok(Commit{revision:4,changed:false}));assert_eq!(fs::read(t.file(PREVIOUS)).unwrap(),b);assert_no_stages(&t);
    drop(s);let s=open(&t.0).unwrap();assert_eq!(s.status(),Ok(Status::Ready));assert_eq!(loaded(&s),c);
    use std::os::unix::fs::MetadataExt;for p in [PRIMARY,PREVIOUS,LOCK]{assert_eq!(fs::metadata(t.file(p)).unwrap().nlink(),1);}
}
#[test]fn strict_identity_base_and_invalid_previous_no_overwrite(){
    let _serial=serial();
    let t=Temp::new();let(a,b,c)=old_new();let mut s=open(&t.0).unwrap();s.create(&a).unwrap();s.update(&a,&b).unwrap();
    let mut invalid=c.clone();invalid[104]^=1;
    assert!(matches!(s.update(&b,&invalid),Err(Error::InvalidBytes(_))));assert_eq!(loaded(&s),b);assert_no_stages(&t);
    drop(s);
    for other in [Identity{world:[0x22;16],..identity()},Identity{seed:44,..identity()},Identity{generator:[0x32;32],..identity()},Identity{registry:[0x8d;32],..identity()}]{
        let mut s=DeltaStore::open_parent(File::open(&t.0).unwrap(),other,limits(),base as fn(Identity,Key)->u8).unwrap();
        assert_eq!(s.status(),Ok(Status::Incompatible));assert_eq!(s.create(&frames(other,0)),Err(Error::NotReady(Status::Incompatible)));drop(s);
    }
    let s=DeltaStore::open_parent(File::open(&t.0).unwrap(),identity(),limits(),|id,k|(base(id,k)+1)%8).unwrap();assert_eq!(s.status(),Ok(Status::Incompatible));drop(s);
    // Same revision, different exact prior identity must not be replaced.
    private_write(&t.file(PREVIOUS),&alternate());let mut s=open(&t.0).unwrap();assert_eq!(s.status(),Ok(Status::RecoveryRequired));
    assert_eq!(s.update(&b,&c),Err(Error::NotReady(Status::RecoveryRequired)));assert_eq!(fs::read(t.file(PREVIOUS)).unwrap(),alternate());
    drop(s);private_write(&t.file(PREVIOUS),&invalid);
    let mut s=open(&t.0).unwrap();assert_eq!(s.status(),Ok(Status::RecoveryRequired));assert_eq!(s.update(&b,&c),Err(Error::NotReady(Status::RecoveryRequired)));
    assert_eq!(fs::read(t.file(PREVIOUS)).unwrap(),invalid);
}
#[test]fn explicit_recovery_only_missing_and_exact_stage_discard(){
    let _serial=serial();
    let t=Temp::new();let(a,b,c)=old_new();let mut s=open(&t.0).unwrap();s.create(&a).unwrap();s.update(&a,&b).unwrap();drop(s);
    // Synthetic external deletion, never a Store method; backup not
    // automatically loaded/promoted.
    fs::remove_file(t.file(PRIMARY)).unwrap();
    let mut s=open(&t.0).unwrap();assert_eq!(s.status(),Ok(Status::RecoveryRequired));
    assert_eq!(s.load(),Err(Error::NotReady(Status::RecoveryRequired)));
    assert_eq!(s.recover_missing(Part::Previous,&b),Err(Error::Conflict));
    assert_eq!(s.recover_missing(Part::Previous,&a),Ok(Commit{revision:1,changed:true}));assert_eq!(loaded(&s),a);
    assert_eq!(s.recover_missing(Part::Pending,&c),Err(Error::Conflict));drop(s);
    private_write(&t.file(PENDING),b"partial-stage");
    let mut s=open(&t.0).unwrap();assert_eq!(s.status(),Ok(Status::RecoveryRequired));
    let i=s.inspect().unwrap();assert!(matches!(i.pending,Entry::Invalid{issue:Invalid::Length,..}));
    assert_eq!(s.discard_staging(Part::Pending,b"wrong"),Err(Error::Conflict));assert_eq!(fs::read(t.file(PENDING)).unwrap(),b"partial-stage");
    assert_eq!(s.discard_staging(Part::Primary,&a),Err(Error::NotReady(Status::RecoveryRequired)));
    s.discard_staging(Part::Pending,raw(&i,Part::Pending)).unwrap();assert_eq!(loaded(&s),a);drop(s);
    // Corrupt existing primary never recovered over valid backup.
    private_write(&t.file(PRIMARY),b"corrupt");private_write(&t.file(PREVIOUS),&b);
    let mut s=open(&t.0).unwrap();assert_eq!(s.status(),Ok(Status::Corrupt));
    assert!(s.recover_missing(Part::Previous,&b).is_err());assert_eq!(fs::read(t.file(PRIMARY)).unwrap(),b"corrupt");
}
#[test]fn static_hostile_types_links_permissions_and_lock_identity(){
    let _serial=serial();
    use std::ffi::CString;use std::os::unix::ffi::OsStrExt;
    unsafe extern "C"{fn mkfifo(path:*const std::ffi::c_char,mode:u32)->i32;}
    let fifo=|p:&Path|{let s=CString::new(p.as_os_str().as_bytes()).unwrap();assert_eq!(unsafe{mkfifo(s.as_ptr(),0o600)},0);};
    let(a,b,_)=old_new();
    for kind in 0..6{
        let t=Temp::new();let s=open(&t.0).unwrap();drop(s);
        let external=t.0.join("outside");private_write(&external,&a);
        match kind{
            0=>symlink(&external,t.file(PRIMARY)).unwrap(),
            1=>fs::hard_link(&external,t.file(PRIMARY)).unwrap(),
            2=>fifo(&t.file(PRIMARY)),
            3=>private_mkdir(&t.file(PRIMARY)),
            4=>{private_write(&t.file(PRIMARY),&a);fs::set_permissions(t.file(PRIMARY),fs::Permissions::from_mode(0o644)).unwrap();},
            _=>private_write(&t.file(PRIMARY),&vec![0;MAX_BYTES+1]),
        }
        let mut s=open(&t.0).unwrap();let status=if kind==5{Status::Corrupt}else{Status::Unavailable};
        assert_eq!(s.status(),Ok(status));assert_eq!(s.create(&a),Err(Error::NotReady(status)));
        assert_eq!(s.update(&a,&b),Err(Error::NotReady(status)));assert_eq!(fs::read(&external).unwrap(),a);assert_no_stages(&t);
    }
    for kind in 0..4{
        let t=Temp::new();private_mkdir(&t.child());let external=t.0.join("outside");private_write(&external,b"");
        match kind{0=>symlink(&external,t.file(LOCK)).unwrap(),1=>fs::hard_link(&external,t.file(LOCK)).unwrap(),2=>fifo(&t.file(LOCK)),_=>private_mkdir(&t.file(LOCK))}
        assert!(open(&t.0).is_err());assert_eq!(fs::read(&external).unwrap(),b"");
    }
    let t=Temp::new();let target=t.0.join("target");private_mkdir(&target);symlink(&target,t.child()).unwrap();assert!(open(&t.0).is_err());assert_eq!(fs::read_dir(&target).unwrap().count(),0);
    let t=Temp::new();fs::set_permissions(&t.0,fs::Permissions::from_mode(0o755)).unwrap();assert!(matches!(open(&t.0),Err(Error::Directory)));fs::set_permissions(&t.0,fs::Permissions::from_mode(0o700)).unwrap();
    let s=open(&t.0).unwrap();assert!(matches!(open(&t.0),Err(Error::Busy)));
    fs::set_permissions(t.child(),fs::Permissions::from_mode(0o755)).unwrap();assert_eq!(s.status(),Err(Error::Directory));
    fs::set_permissions(t.child(),fs::Permissions::from_mode(0o700)).unwrap();
    fs::rename(t.file(LOCK),t.file(".old-lock")).unwrap();private_write(&t.file(LOCK),b"");assert_eq!(s.status(),Err(Error::Lock(Invalid::Changed)));drop(s);
    let mut s=open(&t.0).unwrap();s.create(&a).unwrap();drop(s);
    // Any hostile stage is recovery-required, and explicit discard never
    // unlinks a linked/oversized/unreadable object.
    let external=t.0.join("outside");private_write(&external,&b);fs::hard_link(&external,t.file(PENDING)).unwrap();
    let mut s=open(&t.0).unwrap();assert_eq!(s.status(),Ok(Status::RecoveryRequired));assert_eq!(s.discard_staging(Part::Pending,&b),Err(Error::InvalidEntry(Part::Pending,Invalid::Links)));assert_eq!(fs::read(external).unwrap(),b);
}
#[test]fn explicit_multi_candidate_and_unrelated_files_preserved(){
    let _serial=serial();
    let t=Temp::new();let(a,b,c)=old_new();
    // Synthetic unrelated legacy-like names in parent and dedicated child
    // never read, written, migrated or cleaned by this fixed-name store.
    private_write(&t.0.join("legacy.vxl"),b"original-legacy");
    private_write(&t.0.join("pair.nwp1"),b"original-pair");
    let s=open(&t.0).unwrap();drop(s);private_write(&t.file("unused.vxs2"),b"original-slot");
    private_write(&t.file(PREVIOUS),&a);private_write(&t.file(PENDING),&b);private_write(&t.file(BACKUP),&c);
    let mut s=open(&t.0).unwrap();assert_eq!(s.status(),Ok(Status::RecoveryRequired));
    assert_eq!(s.load(),Err(Error::NotReady(Status::RecoveryRequired)));
    s.recover_missing(Part::Previous,&a).unwrap();
    assert_eq!(s.status(),Ok(Status::RecoveryRequired));assert_eq!(s.load(),Err(Error::NotReady(Status::RecoveryRequired)));
    assert_eq!(fs::read(t.file(PENDING)).unwrap(),b);assert_eq!(fs::read(t.file(BACKUP)).unwrap(),c);
    assert_eq!(s.discard_staging(Part::Pending,&c),Err(Error::Conflict));discard_all(&mut s);
    assert_eq!(loaded(&s),a);s.update(&a,&b).unwrap();assert_eq!(loaded(&s),b);
    assert_eq!(fs::read(t.0.join("legacy.vxl")).unwrap(),b"original-legacy");assert_eq!(fs::read(t.0.join("pair.nwp1")).unwrap(),b"original-pair");
    assert_eq!(fs::read(t.file("unused.vxs2")).unwrap(),b"original-slot");
}
#[test]fn max_codec_bytes_actual_store_and_reject_over_cap(){
    let _serial=serial();
    let t=Temp::new();let a=frames(identity(),0);let big=frames(identity(),MAX_ENTRIES);assert_eq!(big.len(),MAX_BYTES);
    let mut s=open(&t.0).unwrap();s.create(&a).unwrap();s.update(&a,&big).unwrap();
    let actual=s.load().unwrap();assert_eq!(actual.info.entries,MAX_ENTRIES);assert_eq!(actual.bytes,big);
    let mut oversized=big.clone();oversized.push(0);assert!(matches!(s.update(&big,&oversized),Err(Error::InvalidBytes(_))));assert_eq!(loaded(&s),big);
}
#[test]fn injected_failure_distinguishes_primary_publication(){
    let _serial=serial();
    let t=Temp::new();let(a,b,c)=old_new();let mut s=open(&t.0).unwrap();
    s.inject("create-published",false);assert!(matches!(s.create(&a),Err(Error::Indeterminate("create-published",_))));drop(s);
    let mut s=open(&t.0).unwrap();assert_eq!(loaded(&s),a);
    s.inject("pending-fsynced",false);assert!(matches!(s.update(&a,&b),Err(Error::Io("pending-fsynced",_))));assert_eq!(s.status(),Ok(Status::RecoveryRequired));assert_eq!(fs::read(t.file(PRIMARY)).unwrap(),a);drop(s);
    let mut s=open(&t.0).unwrap();discard_all(&mut s);s.update(&a,&b).unwrap();
    s.inject("update-published",false);assert!(matches!(s.update(&b,&c),Err(Error::Indeterminate("update-published",_))));drop(s);
    let s=open(&t.0).unwrap();assert_eq!(loaded(&s),c);assert_eq!(fs::read(t.file(PREVIOUS)).unwrap(),b);
}
// Child executes ONLY an explicitly generated synthetic test parent path.
// No ordinary user directory, existing save, credential or network use.
#[test]fn crash_child(){
    let Ok(mode)=std::env::var("SWD_TEST_MODE")else{return};
    let path=PathBuf::from(std::env::var_os("SWD_TEST_PARENT").unwrap());
    assert!(path.file_name().unwrap().to_string_lossy().starts_with("swd-store-tests-"));
    assert_eq!(path.parent().unwrap(),std::env::temp_dir());
    if mode=="busy"{assert!(matches!(open(&path),Err(Error::Busy)));return}
    let phase=std::env::var("SWD_TEST_PHASE").unwrap();let phase:&'static str=Box::leak(phase.into_boxed_str());
    let(a,b,c)=old_new();let mut s=open(&path).unwrap();s.inject(phase,true);
    match mode.as_str(){
        "create"=>{let _=s.create(&a);},
        "update"=>{let _=s.update(&b,&c);},
        "recover"=>{let _=s.recover_missing(Part::Pending,&b);},
        "discard"=>{let _=s.discard_staging(Part::Pending,b"partial");},
        _=>panic!("invalid synthetic child mode"),
    }
    panic!("crash checkpoint not reached");
}
fn child(t:&Temp,mode:&str,phase:&str,expected:i32){
    let result=Command::new(std::env::current_exe().unwrap()).args(["--exact","store_tests::crash_child","--nocapture"])
        .env_clear().env("SWD_TEST_MODE",mode).env("SWD_TEST_PARENT",&t.0).env("SWD_TEST_PHASE",phase).output().unwrap();
    assert_eq!(result.status.code(),Some(expected),"child checkpoint {mode}/{phase}: {}",String::from_utf8_lossy(&result.stderr));
}
#[test]fn cooperating_cross_process_lock_and_create_crash_cuts(){
    let _serial=serial();
    let t=Temp::new();let s=open(&t.0).unwrap();child(&t,"busy","",0);drop(s);
    let a=frames(identity(),0);
    let phases=["pending-created","pending-written","pending-fsynced","pending-verified","pending-dir-fsynced","create-published","create-dir-fsynced","create-readback"];
    for (i,phase)in phases.into_iter().enumerate(){
        let t=Temp::new();drop(open(&t.0).unwrap());child(&t,"create",phase,93);
        let mut s=open(&t.0).unwrap();
        if i<5{
            assert_eq!(s.status(),Ok(Status::RecoveryRequired));assert!(matches!(s.inspect().unwrap().primary,Entry::Missing));assert_eq!(s.load(),Err(Error::NotReady(Status::RecoveryRequired)));
            discard_all(&mut s);assert_eq!(s.status(),Ok(Status::Empty));s.create(&a).unwrap();
        }else{assert_eq!(s.status(),Ok(Status::Ready));}
        assert_eq!(loaded(&s),a);assert_no_stages(&t);
    }
}
#[test]fn cross_process_update_every_crash_cut_exact_old_or_new(){
    let _serial=serial();
    let(a,b,c)=old_new();
    let phases=["pending-created","pending-written","pending-fsynced","pending-verified","pending-dir-fsynced",
        "backup-created","backup-written","backup-fsynced","backup-verified","backup-dir-fsynced",
        "backup-published","backup-publish-dir-fsynced",
        "update-published","update-dir-fsynced","update-readback"];
    for (i,phase)in phases.into_iter().enumerate(){
        let t=Temp::new();let mut s=open(&t.0).unwrap();s.create(&a).unwrap();s.update(&a,&b).unwrap();drop(s);
        child(&t,"update",phase,93);
        let mut s=open(&t.0).unwrap();
        if i<12{
            assert_eq!(fs::read(t.file(PRIMARY)).unwrap(),b);assert_eq!(s.status(),Ok(Status::RecoveryRequired));assert_eq!(s.load(),Err(Error::NotReady(Status::RecoveryRequired)));
            let prev=fs::read(t.file(PREVIOUS)).unwrap();assert_eq!(prev,if i>=10{b.clone()}else{a.clone()});
            // Explicit cleanup (including partial stage), retry only after
            // reread authoritative exact bytes, never hidden recovery.
            discard_all(&mut s);assert_eq!(loaded(&s),b);s.update(&b,&c).unwrap();
        }else{assert_eq!(s.status(),Ok(Status::Ready));}
        assert_eq!(loaded(&s),c);assert_eq!(fs::read(t.file(PREVIOUS)).unwrap(),b);assert_no_stages(&t);
    }
}
#[test]fn cross_process_explicit_recovery_and_discard_cuts(){
    let _serial=serial();
    let(_,b,_)=old_new();
    for phase in ["recover-published","recover-dir-fsynced","recover-readback"]{
        let t=Temp::new();drop(open(&t.0).unwrap());private_write(&t.file(PENDING),&b);
        child(&t,"recover",phase,93);let s=open(&t.0).unwrap();assert_eq!(loaded(&s),b);
    }
    for phase in ["discard-unlinked","discard-dir-fsynced"]{
        let t=Temp::new();drop(open(&t.0).unwrap());private_write(&t.file(PENDING),b"partial");
        child(&t,"discard",phase,93);let s=open(&t.0).unwrap();assert_eq!(s.status(),Ok(Status::Empty));
    }
}
