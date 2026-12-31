#![allow(dead_code)]
#[path="slots.rs"]mod slots;
#[path="store.rs"]mod store;
use slots::{Catalog,Approval,WorldSlots,manifest};
use store::*;
use std::{fs::{self,File,OpenOptions},io,os::unix::fs::{DirBuilderExt,PermissionsExt,symlink},path::{Path,PathBuf},sync::atomic::{AtomicU64,Ordering}};
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
static N:AtomicU64=AtomicU64::new(0);
struct Temp(PathBuf);
impl Temp{
 fn new()->Self{
   let d=std::env::temp_dir().join(format!("oc-store-{}-{}",std::process::id(),N.fetch_add(1,Ordering::Relaxed)));
   fs::DirBuilder::new().mode(0o700).create(&d).unwrap();Self(d)
 }
 fn open(&self)->Store{Store::open(File::open(&self.0).unwrap()).unwrap()}
 fn at(&self,p:&str)->PathBuf{self.0.join(p)}
}
impl Drop for Temp{fn drop(&mut self){fs::remove_dir_all(&self.0).unwrap()}}
fn cat()->Catalog{Catalog::new(&manifest::assemble(&[DEMO]).unwrap(),&[Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[1,2,3]}]).unwrap()}
fn data(slot:u8,seed:u32)->Vec<u8>{let mut w=WorldSlots::new(seed,cat());if slot!=0{w.create(slot,seed).unwrap()}w.export(slot).unwrap()}
fn write(p:&Path,b:&[u8]){
 use std::os::unix::fs::OpenOptionsExt;use std::io::Write;
 let mut f=OpenOptions::new().create_new(true).write(true).mode(0o600).open(p).unwrap();f.write_all(b).unwrap();f.sync_all().unwrap()
}
#[test]fn exact_slot_create_update_reopen_and_cas(){
 let d=Temp::new();let c=cat();let mut store=d.open();
 assert!(matches!(Store::open(File::open(&d.0).unwrap()),Err(Error::Busy)));
 let orig=data(0,1);let a=data(1,2);let b=data(1,3);let n=data(1,4);
 store.create(0,&orig,&c).unwrap();store.create(1,&a,&c).unwrap();
 assert_eq!(store.create(1,&b,&c),Err(Error::Occupied));
 assert_eq!(store.create(2,&a,&c),Err(Error::InvalidBytes(slots::Error::Header)));
 assert_eq!(store.update(1,&b,&n,&c),Err(Error::Conflict));
 assert_eq!(store.update(1,&a,&a,&c),Ok(false));
 assert_eq!(store.update(1,&a,&b,&c),Ok(true));
 assert_eq!(store.inspect(1,&c).unwrap().previous,Entry::Valid(a.clone()));
 assert_eq!(store.update(1,&a,&n,&c),Err(Error::Conflict));
 assert_eq!(store.update(1,&b,&n,&c),Ok(true));
 assert_eq!(store.inspect(1,&c).unwrap().previous,Entry::Valid(b.clone()));
 assert_eq!(store.load(0,&c).unwrap(),orig);
 assert_eq!(fs::read(d.at("slot0.vxl1")).unwrap(),orig);
 assert_eq!(fs::read(d.at("slot1.vxs2")).unwrap(),n);
 drop(store);let store=d.open();assert_eq!(store.load(1,&c).unwrap(),n);
 assert_eq!(store.inspect(1,&c).unwrap(),Inspection{primary:Entry::Valid(n),previous:Entry::Valid(b),pending:Entry::Missing,backup_pending:Entry::Missing});
}
#[test]fn create_interruptions_never_replace_or_silently_recover(){
 let c=cat();let a=data(1,123);
 for phase in ["stage-created","stage-written","stage-synced","stage-directory","new-linked","new-dir-synced","new-cleaned"]{
  let d=Temp::new();let mut s=d.open();s.inject(Some(phase));
  let published=phase.starts_with("new-");
  assert_eq!(s.create(1,&a,&c),Err(if published{Error::Indeterminate(phase,io::ErrorKind::Other)}else{Error::Io(phase,io::ErrorKind::Other)}));
  drop(s);let mut s=d.open();let i=s.inspect(1,&c).unwrap();
  if published{
    assert_eq!(i.primary,Entry::Valid(a.clone()));assert_eq!(s.create(1,&a,&c),Err(Error::Occupied));
    if phase!="new-cleaned"{assert_eq!(i.pending,Entry::Valid(a.clone()));assert_eq!(s.discard_staging(1,Part::Pending),Ok(true))}
  }else{
    assert_eq!(i.primary,Entry::Missing);assert_eq!(s.load(1,&c),Err(Error::Missing));assert_eq!(s.create(1,&a,&c),Err(Error::RecoveryNeeded));
    if phase=="stage-created"{
       assert_eq!(i.pending,Entry::Invalid(Invalid::Length));
       assert!(matches!(s.recover_missing(1,Part::Pending,&a,&c),Err(Error::InvalidEntry(Part::Pending,Invalid::Length))));
       assert_eq!(s.discard_staging(1,Part::Pending),Ok(true));s.create(1,&a,&c).unwrap();
    }else{
       assert_eq!(i.pending,Entry::Valid(a.clone()));
       s.recover_missing(1,Part::Pending,&a,&c).unwrap();assert_eq!(s.discard_staging(1,Part::Pending),Ok(true));
    }
  }
  assert_eq!(s.load(1,&c).unwrap(),a);
 }
}
#[test]fn update_interruptions_old_or_new_and_backup_recovery(){
 let c=cat();let a=data(1,1);let b=data(1,2);
 for phase in ["stage-created","stage-written","stage-synced","stage-directory","backup-linked","backup-link-synced","backup-renamed","backup-dir-synced","update-renamed","update-dir-synced"]{
  let d=Temp::new();let mut s=d.open();s.create(1,&a,&c).unwrap();s.inject(Some(phase));
  let published=phase.starts_with("update-");
  assert_eq!(s.update(1,&a,&b,&c),Err(if published{Error::Indeterminate(phase,io::ErrorKind::Other)}else{Error::Io(phase,io::ErrorKind::Other)}));
  drop(s);let mut s=d.open();let i=s.inspect(1,&c).unwrap();assert_eq!(i.primary,Entry::Valid(if published{b.clone()}else{a.clone()}));
  if !published{
    assert_eq!(s.update(1,&a,&b,&c),Err(Error::RecoveryNeeded));
    if i.pending!=Entry::Missing{s.discard_staging(1,Part::Pending).unwrap();}
    if i.backup_pending!=Entry::Missing{s.discard_staging(1,Part::BackupPending).unwrap();}
    s.update(1,&a,&b,&c).unwrap();
  }
  assert_eq!(s.load(1,&c).unwrap(),b);assert_eq!(s.inspect(1,&c).unwrap().previous,Entry::Valid(a.clone()));
  // Model missing primary, then deliberate recovery from exact prior bytes.
  fs::remove_file(d.at("slot1.vxs2")).unwrap();
  assert_eq!(s.load(1,&c),Err(Error::Missing));assert_eq!(s.create(1,&b,&c),Err(Error::RecoveryNeeded));
  assert_eq!(s.recover_missing(1,Part::Previous,&b,&c),Err(Error::Conflict));
  s.recover_missing(1,Part::Previous,&a,&c).unwrap();assert_eq!(s.load(1,&c).unwrap(),a);
  assert_eq!(s.recover_missing(1,Part::Previous,&a,&c),Err(Error::Occupied));
  // Previous now same inode as primary; update must not leave backup temp.
  s.update(1,&a,&b,&c).unwrap();assert_eq!(s.inspect(1,&c).unwrap().backup_pending,Entry::Missing);
 }
}
#[test]fn malicious_names_and_bounded_validation_fail_closed(){
 let d=Temp::new();let c=cat();let a=data(1,1);let b=data(1,2);let outside=Temp::new();
 write(&outside.at("target"),&a);symlink(outside.at("target"),d.at("slot1.vxs2")).unwrap();
 let mut s=d.open();assert!(matches!(s.create(1,&a,&c),Err(Error::InvalidEntry(Part::Primary,_))));
 assert!(matches!(s.load(1,&c),Err(Error::InvalidEntry(Part::Primary,_))));
 assert_eq!(fs::read(outside.at("target")).unwrap(),a);
 fs::remove_file(d.at("slot1.vxs2")).unwrap();
 let p=d.at("slot1.vxs2");write(&p,b"bad");
 assert_eq!(s.create(1,&a,&c),Err(Error::InvalidEntry(Part::Primary,Invalid::Length)));
 assert_eq!(s.recover_missing(1,Part::Previous,&a,&c),Err(Error::Occupied));
 assert_eq!(fs::read(&p).unwrap(),b"bad");fs::remove_file(&p).unwrap();
 // Oversize sparse file: fail by metadata; not read into memory.
 write(&p,&[]);OpenOptions::new().write(true).open(&p).unwrap().set_len(1<<34).unwrap();
 assert_eq!(s.load(1,&c),Err(Error::InvalidEntry(Part::Primary,Invalid::Length)));fs::remove_file(&p).unwrap();
 write(&p,&a);fs::set_permissions(&p,fs::Permissions::from_mode(0o644)).unwrap();
 assert_eq!(s.load(1,&c),Err(Error::InvalidEntry(Part::Primary,Invalid::Ownership)));fs::remove_file(&p).unwrap();
 s.create(1,&a,&c).unwrap();
 let pending=d.at(".slot1.vxs2.pending");symlink(outside.at("target"),&pending).unwrap();
 assert_eq!(s.update(1,&a,&b,&c),Err(Error::RecoveryNeeded));assert!(s.discard_staging(1,Part::Pending).is_err());
 assert_eq!(fs::read(outside.at("target")).unwrap(),a);fs::remove_file(&pending).unwrap();
 fs::create_dir(&pending).unwrap();assert_eq!(s.update(1,&a,&b,&c),Err(Error::RecoveryNeeded));assert!(s.discard_staging(1,Part::Pending).is_err());fs::remove_dir(&pending).unwrap();
 assert_eq!(s.discard_staging(1,Part::Primary),Err(Error::RecoveryNeeded));assert_eq!(s.discard_staging(1,Part::Previous),Err(Error::RecoveryNeeded));
 assert_eq!(s.load(255,&c),Err(Error::Slot));assert_eq!(s.load(1,&c).unwrap(),a);
 drop(s);fs::set_permissions(&d.0,fs::Permissions::from_mode(0o755)).unwrap();
 assert!(matches!(Store::open(File::open(&d.0).unwrap()),Err(Error::Directory)));
}
