#![allow(dead_code)]
#[path="../native-world-slots/slots.rs"]pub mod slots;
pub use slots::manifest;
#[path="../native-mod-crafting/crafting.rs"]pub mod crafting;
#[path="pair.rs"]pub mod pair;
#[path="pair_store.rs"]mod store;
use slots::{Approval,Catalog,TypedSlots,PlayableTypedWorld};
use crafting::{Inventory,Stack};
use pair::Session;
use store::*;
use std::{fs::{self,File,OpenOptions},io::{self,Write},os::unix::fs::{DirBuilderExt,OpenOptionsExt,MetadataExt,PermissionsExt,symlink},path::{Path,PathBuf},process::{Command,Stdio},sync::atomic::{AtomicU64,Ordering}};
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
const AMBER:&str="native_demo:amber_tile";
const CHILD:&str="native-inventory-world-pairs-v1";
static N:AtomicU64=AtomicU64::new(0);
struct Tmp(PathBuf);
impl Tmp{
 fn new()->Self{
   let path=std::env::temp_dir().join(format!("oc-nwp-store-{}-{}",std::process::id(),N.fetch_add(1,Ordering::Relaxed)));
   fs::DirBuilder::new().mode(0o700).create(&path).unwrap();Self(path)
 }
 fn open(&self)->PairStore{PairStore::open_parent(File::open(&self.0).unwrap()).unwrap()}
 fn at(&self,n:&str)->PathBuf{self.0.join(n)}
 fn in_child(&self,n:&str)->PathBuf{self.0.join(CHILD).join(n)}
}
impl Drop for Tmp{fn drop(&mut self){fs::set_permissions(&self.0,fs::Permissions::from_mode(0o700)).unwrap();fs::remove_dir_all(&self.0).unwrap()}}
fn p()->manifest::Pack{manifest::assemble(&[DEMO]).unwrap()}
fn c(p:&manifest::Pack)->Catalog{Catalog::new(p,&[Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[1,2,3]}]).unwrap()}
fn snapshots(p:&manifest::Pack,slot:u8)->[Vec<u8>;3]{
 let item=p.item_by_name(AMBER).unwrap();
 let bytes=TypedSlots::new(c(p)).new_snapshot(slot,7).unwrap();
 let world=PlayableTypedWorld::from_snapshot(slot,&bytes,c(p)).unwrap();
 let mut s=Session::new(p,world,Inventory::from_slots(p,&[Some(Stack{item,count:2}),None]).unwrap()).unwrap();
 let a=s.save().unwrap();s.place(p,item,16,8,16).unwrap();let b=s.save().unwrap();s.place(p,item,17,8,16).unwrap();let d=s.save().unwrap();[a,b,d]
}
fn write(p:&Path,b:&[u8]){let mut f=OpenOptions::new().create_new(true).write(true).mode(0o600).open(p).unwrap();f.write_all(b).unwrap();f.sync_all().unwrap()}
fn check_pair(p:&manifest::Pack,b:&[u8],seq:u64){
 let s=Session::load(1,p,c(p),b).unwrap();assert_eq!(s.generation(),seq);
 let item=p.item_by_name(AMBER).unwrap();let placed=u16::from(s.world().solid(16,8,16))+u16::from(s.world().solid(17,8,16));
 assert_eq!(placed,seq as u16-1);assert_eq!(s.inventory().total(p,item).unwrap()+placed,2);
 assert_eq!(s.save().unwrap(),b);
}
fn exact(e:&Entry,b:&[u8]){let Entry::Valid{bytes,..}=e else{panic!("{e:?}")};assert_eq!(bytes,b)}
fn single_links(t:&Tmp){for f in fs::read_dir(t.at(CHILD)).unwrap(){let m=f.unwrap().metadata().unwrap();assert!(m.is_file());assert_eq!(m.nlink(),1);assert_eq!(m.mode()&0o077,0);}}
#[test]fn basic_create_cas_backup_reopen_and_original_files_untouched(){
 let t=Tmp::new();let p=p();let c=c(&p);let [a,b,d]=snapshots(&p,1);
 let legacy=slots::legacy::World::new(123).save();write(&t.at("slot0.vxl1"),&legacy);
 let typed=TypedSlots::new(crate::c(&p)).new_snapshot(1,456).unwrap();write(&t.at("slot1.vxs2"),&typed);
 let mut s=t.open();assert_eq!(s.status(1,&p,&c),Ok(Status::Empty));assert_eq!(s.status(0,&p,&c),Err(Error::Slot));
 assert_eq!(s.create(1,&b,&p,&c),Err(Error::Generation));s.create(1,&a,&p,&c).unwrap();
 assert_eq!(s.load(1,&p,&c).unwrap(),a);assert_eq!(s.create(1,&a,&p,&c),Err(Error::NotReady(Status::Ready)));
 assert_eq!(s.update(1,&b,&d,&p,&c),Err(Error::Conflict));assert_eq!(s.update(1,&a,&a,&p,&c),Ok(false));
 assert_eq!(s.update(1,&a,&b,&p,&c),Ok(true));exact(&s.inspect(1,&p,&c).unwrap().previous,&a);
 assert_eq!(s.update(1,&b,&a,&p,&c),Err(Error::Generation));assert_eq!(s.update(1,&a,&d,&p,&c),Err(Error::Conflict));
 assert_eq!(s.update(1,&b,&d,&p,&c),Ok(true));exact(&s.inspect(1,&p,&c).unwrap().previous,&b);
 assert_eq!(s.discard_staging(1,Part::Primary),Err(Error::NotReady(Status::RecoveryRequired)));
 assert_eq!(fs::read(t.at("slot0.vxl1")).unwrap(),legacy);assert_eq!(fs::read(t.at("slot1.vxs2")).unwrap(),typed);
 single_links(&t);drop(s);let s=t.open();let reopened=s.load(1,&p,&c).unwrap();assert_eq!(reopened,d);check_pair(&p,&reopened,3);
}
#[test]fn child_process_worker(){
 let Ok(root)=std::env::var("NWP_CHILD_ROOT")else{return};
 let mode=std::env::var("NWP_CHILD_MODE").unwrap();
 let s=PairStore::open_parent(File::open(root).unwrap());
 if mode=="busy"{assert!(matches!(s,Err(Error::Busy)));return}
 if mode=="free"{assert!(s.is_ok());return}
 let mut s=s.unwrap();let p=p();let c=c(&p);let [a,b,_]=snapshots(&p,1);
 let phase=std::env::var("NWP_CHILD_PHASE").unwrap();s.inject(&phase,true);
 match mode.as_str(){"create"=>s.create(1,&a,&p,&c).unwrap(),"update"=>{s.update(1,&a,&b,&p,&c).unwrap();},_=>panic!("bad test mode")}
 panic!("checkpoint missed");
}
fn worker(t:&Tmp,mode:&str,phase:&str)->Option<i32>{
 Command::new(std::env::current_exe().unwrap()).arg("--exact").arg("child_process_worker")
 .env("NWP_CHILD_ROOT",&t.0).env("NWP_CHILD_MODE",mode).env("NWP_CHILD_PHASE",phase)
 .stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().code()
}
#[test]fn actual_cross_process_lock_contention_and_release(){
 let t=Tmp::new();let s=t.open();
 assert!(matches!(PairStore::open_parent(File::open(&t.0).unwrap()),Err(Error::Busy)));
 assert_eq!(worker(&t,"busy",""),Some(0));drop(s);assert_eq!(worker(&t,"free",""),Some(0));
}
#[test]fn actual_process_exit_at_create_checkpoints_recover_old_or_new(){
 let p=p();let c=c(&p);let [a,_,_]=snapshots(&p,1);
 for phase in ["pending-created","pending-written","pending-fsynced","pending-dir-fsynced","new-published","new-dir-fsynced"]{
  let t=Tmp::new();assert_eq!(worker(&t,"create",phase),Some(93),"{phase}");
  let mut s=t.open();let i=s.inspect(1,&p,&c).unwrap();single_links(&t);
  if phase.starts_with("new-"){
   exact(&i.primary,&a);assert_eq!(i.status(),Status::Ready);
  }else{
   assert_eq!(i.primary,Entry::Missing);assert_eq!(i.status(),Status::RecoveryRequired);assert!(s.load(1,&p,&c).is_err());
   if phase=="pending-created"{assert_eq!(i.pending,Entry::Invalid(Invalid::Length));assert_eq!(s.discard_staging(1,Part::Pending),Ok(true));s.create(1,&a,&p,&c).unwrap();}
   else{exact(&i.pending,&a);s.recover_missing(1,Part::Pending,&a,&p,&c).unwrap();assert_eq!(s.inspect(1,&p,&c).unwrap().pending,Entry::Missing);}
  }
  check_pair(&p,&s.load(1,&p,&c).unwrap(),1);single_links(&t);
 }
}
#[test]fn actual_process_exit_update_checkpoints_conserve_pair(){
 let p=p();let c=c(&p);let [a,b,_]=snapshots(&p,1);
 for phase in ["pending-created","pending-written","pending-fsynced","pending-dir-fsynced",
    "backup-created","backup-written","backup-fsynced","backup-dir-fsynced","backup-published","backup-publish-dir-fsynced",
    "update-published","update-dir-fsynced"]{
  let t=Tmp::new();let mut s=t.open();s.create(1,&a,&p,&c).unwrap();drop(s);
  assert_eq!(worker(&t,"update",phase),Some(93),"{phase}");
  let mut s=t.open();let i=s.inspect(1,&p,&c).unwrap();single_links(&t);
  if phase.starts_with("update-"){
    exact(&i.primary,&b);exact(&i.previous,&a);assert_eq!(i.status(),Status::Ready);check_pair(&p,&s.load(1,&p,&c).unwrap(),2);
  }else{
    exact(&i.primary,&a);assert_eq!(i.status(),Status::RecoveryRequired);
    assert!(matches!(s.load(1,&p,&c),Err(Error::NotReady(Status::RecoveryRequired))));
    assert_eq!(s.update(1,&a,&b,&p,&c),Err(Error::NotReady(Status::RecoveryRequired)));
    if i.pending!=Entry::Missing{s.discard_staging(1,Part::Pending).unwrap();}
    if i.backup_pending!=Entry::Missing{s.discard_staging(1,Part::BackupPending).unwrap();}
    check_pair(&p,&s.load(1,&p,&c).unwrap(),1);
    s.update(1,&a,&b,&p,&c).unwrap();check_pair(&p,&s.load(1,&p,&c).unwrap(),2);exact(&s.inspect(1,&p,&c).unwrap().previous,&a);
  }
  single_links(&t);
 }
}
#[test]fn indeterminate_and_explicit_recover_missing_no_bad_primary_fallback(){
 let p=p();let c=c(&p);let [a,b,_]=snapshots(&p,1);let t=Tmp::new();let mut s=t.open();s.create(1,&a,&p,&c).unwrap();
 s.inject("update-published",false);assert_eq!(s.update(1,&a,&b,&p,&c),Err(Error::Indeterminate("update-published",io::ErrorKind::Other)));
 drop(s);let mut s=t.open();check_pair(&p,&s.load(1,&p,&c).unwrap(),2);
 let primary=t.in_child("pair1.nwp1");fs::remove_file(&primary).unwrap();assert_eq!(s.status(1,&p,&c),Ok(Status::RecoveryRequired));
 assert_eq!(s.recover_missing(1,Part::Previous,&b,&p,&c),Err(Error::Conflict));
 s.recover_missing(1,Part::Previous,&a,&p,&c).unwrap();check_pair(&p,&s.load(1,&p,&c).unwrap(),1);assert_eq!(s.inspect(1,&p,&c).unwrap().previous,Entry::Missing);
 s.update(1,&a,&b,&p,&c).unwrap();fs::remove_file(&primary).unwrap();write(&primary,b"corrupt");
 assert_eq!(s.status(1,&p,&c),Ok(Status::Corrupt));assert_eq!(s.load(1,&p,&c),Err(Error::NotReady(Status::Corrupt)));
 assert_eq!(s.recover_missing(1,Part::Previous,&a,&p,&c),Err(Error::Conflict));assert_eq!(fs::read(&primary).unwrap(),b"corrupt");
 fs::remove_file(&primary).unwrap();write(&primary,&b);
 let foreign=manifest::assemble(&[&DEMO.replace("1.0.0","1.0.1")]).unwrap();let cf=crate::c(&foreign);
 assert_eq!(s.status(1,&foreign,&cf),Ok(Status::Incompatible));assert_eq!(s.load(1,&foreign,&cf),Err(Error::NotReady(Status::Incompatible)));
}
#[test]fn malicious_symlinks_hardlinks_fifos_sizes_and_permission_reject(){
 let p=p();let c=c(&p);let [a,b,_]=snapshots(&p,1);let t=Tmp::new();let outside=Tmp::new();
 write(&outside.at("target"),&a);let mut s=t.open();let primary=t.in_child("pair1.nwp1");
 symlink(outside.at("target"),&primary).unwrap();assert_eq!(s.status(1,&p,&c),Ok(Status::Unavailable));assert!(s.create(1,&a,&p,&c).is_err());fs::remove_file(&primary).unwrap();
 fs::hard_link(outside.at("target"),&primary).unwrap();assert_eq!(s.status(1,&p,&c),Ok(Status::Unavailable));
 assert_eq!(s.inspect(1,&p,&c).unwrap().primary,Entry::Invalid(Invalid::Links));assert!(s.create(1,&a,&p,&c).is_err());fs::remove_file(&primary).unwrap();assert_eq!(fs::read(outside.at("target")).unwrap(),a);
 use std::ffi::{CString,c_char,c_int};use std::os::unix::ffi::OsStrExt;
 unsafe extern "C"{fn mkfifo(name:*const c_char,mode:u32)->c_int;}
 let n=CString::new(primary.as_os_str().as_bytes()).unwrap();assert_eq!(unsafe{mkfifo(n.as_ptr(),0o600)},0);
 assert_eq!(s.status(1,&p,&c),Ok(Status::Unavailable));assert_eq!(s.inspect(1,&p,&c).unwrap().primary,Entry::Invalid(Invalid::Type));fs::remove_file(&primary).unwrap();
 write(&primary,&[]);OpenOptions::new().write(true).open(&primary).unwrap().set_len(1<<34).unwrap();assert_eq!(s.status(1,&p,&c),Ok(Status::Corrupt));fs::remove_file(&primary).unwrap();
 write(&primary,&a);fs::set_permissions(&primary,fs::Permissions::from_mode(0o644)).unwrap();assert_eq!(s.status(1,&p,&c),Ok(Status::Unavailable));fs::remove_file(&primary).unwrap();
 s.create(1,&a,&p,&c).unwrap();let pending=t.in_child(".pair1.nwp1.pending");
 fs::hard_link(outside.at("target"),&pending).unwrap();assert_eq!(s.update(1,&a,&b,&p,&c),Err(Error::NotReady(Status::RecoveryRequired)));assert_eq!(s.discard_staging(1,Part::Pending),Err(Error::InvalidEntry(Part::Pending,Invalid::Links)));fs::remove_file(&pending).unwrap();
 assert_eq!(fs::read(outside.at("target")).unwrap(),a);assert_eq!(s.load(1,&p,&c).unwrap(),a);single_links(&t);
}
