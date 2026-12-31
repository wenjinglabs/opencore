#![allow(dead_code)]
#[path="slots.rs"]mod slots;
#[path="store.rs"]mod store;
#[path="android_store.rs"]mod android_store;
use slots::{Catalog,Approval,TypedSlots,PlayableTypedWorld,legacy,manifest,TYPED_BYTES,CELLS};
use android_store::{AndroidStore,Error,Status};
use std::{fs::{self,File,OpenOptions},os::unix::fs::{DirBuilderExt,OpenOptionsExt,PermissionsExt,symlink},path::{Path,PathBuf},sync::atomic::{AtomicU64,Ordering}};
use std::io::Write;
static N:AtomicU64=AtomicU64::new(0);
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
const CHILD:&str="native-world-slots-v1";
struct Temp(PathBuf);
impl Temp{
 fn new()->Self{let path=std::env::temp_dir().join(format!("oc-android-slots-{}-{}",std::process::id(),N.fetch_add(1,Ordering::Relaxed)));fs::DirBuilder::new().mode(0o700).create(&path).unwrap();Self(path)}
 fn at(&self,n:&str)->PathBuf{self.0.join(n)}
 fn open(&self)->AndroidStore{AndroidStore::from_trusted_files_dir(&self.0).unwrap()}
}
impl Drop for Temp{fn drop(&mut self){fs::set_permissions(&self.0,fs::Permissions::from_mode(0o700)).unwrap();fs::remove_dir_all(&self.0).unwrap()}}
fn cat()->Catalog{Catalog::new(&manifest::assemble(&[DEMO]).unwrap(),&[Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[1,2,3]}]).unwrap()}
fn data(slot:u8,seed:u32)->Vec<u8>{TypedSlots::new(cat()).new_snapshot(slot,seed).unwrap()}
fn write(p:&Path,b:&[u8]){let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(p).unwrap();f.write_all(b).unwrap();f.sync_all().unwrap()}
#[test]fn typed_active_prepare_switch_move_and_failure(){
 let mut s=TypedSlots::new(cat());let orig=legacy::World::new(7).save();
 assert_eq!(s.active_slot(),None);s.migrate_vxl1(1,&orig).unwrap();
 let initial=s.export(1).unwrap();assert_eq!(initial.len(),TYPED_BYTES);
 let amber=s.catalog().bind_line("native_demo:amber_tile\tfinish=matte").unwrap();
 assert_eq!(s.edit(1,0,0,0,amber),Ok(true));let changed=s.export(1).unwrap();
 assert_ne!(changed,initial);
 let prepared=s.new_snapshot(2,99).unwrap();assert_eq!(s.active_slot(),Some(1));assert_eq!(s.export(1).unwrap(),changed);
 let copied=s.migration_snapshot(3,&orig).unwrap();assert_eq!(s.export(1).unwrap(),changed);
 assert!(s.migration_snapshot(2,&orig[..1]).is_err());
 assert!(s.replace(2,&copied).is_err());assert_eq!(s.export(1).unwrap(),changed);
 assert!(s.replace(2,&prepared[..5]).is_err());assert_eq!(s.active_slot(),Some(1));
 assert!(matches!(s.create(2,1),Err(slots::Error::Occupied)));
 s.replace(2,&prepared).unwrap();assert_eq!(s.active_slot(),Some(2));assert_eq!(s.occupied(1),Ok(false));assert_eq!(s.occupied(2),Ok(true));
 assert_eq!(s.export(2).unwrap(),prepared);assert!(s.export(1).is_err());assert_eq!(s.typed(2).unwrap().backing_bytes(),2*CELLS);
 let ptr=s.typed(2).unwrap().cells().as_ptr();let mut p=s.into_playable().unwrap();assert_eq!(p.cells().as_ptr(),ptr);
 assert_eq!(p.save().unwrap(),prepared);assert_eq!(p.slot(),2);assert_eq!(p.revision(),1);assert_eq!(p.air_raw(),p.catalog().bind_legacy(0).unwrap().raw());
 assert_eq!(p.edit(0,0,0,amber),Ok(true));assert!(p.solid(0,0,0));assert_eq!(p.get_raw(0,0,0),Some(amber.raw()));
 let bytes=p.save().unwrap();let r=PlayableTypedWorld::from_snapshot(2,&bytes,cat()).unwrap();assert_eq!(r.cells(),p.cells());assert_eq!(r.save().unwrap(),bytes);
}
#[test]fn typed_store_ticket_cas_identity_and_legacy_untouched(){
 let d=Temp::new();let original=legacy::World::new(5).save();write(&d.at("legacy.vxl1"),&original);
 let mut store=d.open();let c=cat();let a=data(1,1);let b=data(1,2);let z=data(2,3);
 assert!(matches!(store.status(0,&c),Err(Error::Slot)));assert!(matches!(store.create(0,original.clone(),&c),Err(Error::Slot)));
 assert_eq!(store.status(1,&c),Ok(Status::Empty));assert!(matches!(store.load(1,&c),Err(Error::NotReady(Status::Empty))));
 let mut t=store.create(1,a.clone(),&c).unwrap();assert_eq!(t.slot(),1);assert_eq!(t.bytes(),a);
 assert_eq!(store.status(1,&c),Ok(Status::Ready));assert!(matches!(store.create(1,b.clone(),&c),Err(Error::NotReady(Status::Ready))));
 let mut other=store.load(1,&c).unwrap();assert_eq!(store.save(&mut t,a.clone(),&c),Ok(false));
 assert_eq!(store.save(&mut t,b.clone(),&c),Ok(true));assert_eq!(t.bytes(),b);
 assert_eq!(store.save(&mut other,a.clone(),&c),Err(Error::Store(store::Error::Conflict)));assert!(other.requires_reload());
 assert_eq!(store.save(&mut other,b.clone(),&c),Err(Error::StaleTicket));
 assert!(store.save(&mut t,z.clone(),&c).is_err());assert_eq!(t.bytes(),b);
 let d2=Temp::new();let mut second=d2.open();assert_eq!(second.save(&mut t,b.clone(),&c),Err(Error::ForeignTicket));
 assert_eq!(store.status(2,&c),Ok(Status::Empty));
 assert_eq!(fs::read(d.at("legacy.vxl1")).unwrap(),original);
 assert_eq!(fs::read(d.at(&format!("{CHILD}/slot1.vxs2"))).unwrap(),b);
 assert!(!d.at(&format!("{CHILD}/slot0.vxl1")).exists());
 drop(store);let reopened=d.open();assert_eq!(reopened.load(1,&c).unwrap().bytes(),b);
}
#[test]fn recovery_status_no_fallback_and_uncertain_ticket(){
 let d=Temp::new();let c=cat();let a=data(1,1);let b=data(1,2);let mut s=d.open();let mut t=s.create(1,a.clone(),&c).unwrap();
 s.inject(Some("update-renamed"));
 assert!(matches!(s.save(&mut t,b.clone(),&c),Err(Error::Store(store::Error::Indeterminate(..)))));
 assert!(t.requires_reload());assert_eq!(t.bytes(),a);
 s.inject(None);assert_eq!(s.save(&mut t,b.clone(),&c),Err(Error::StaleTicket));
 let mut t=s.load(1,&c).unwrap();assert_eq!(t.bytes(),b);
 let pending=d.at(&format!("{CHILD}/.slot1.vxs2.pending"));write(&pending,&a);
 assert_eq!(s.status(1,&c),Ok(Status::RecoveryRequired));
 assert!(matches!(s.load(1,&c),Err(Error::NotReady(Status::RecoveryRequired))));
 assert!(matches!(s.create(1,a.clone(),&c),Err(Error::NotReady(Status::RecoveryRequired))));
 assert_eq!(s.save(&mut t,a.clone(),&c),Err(Error::Store(store::Error::RecoveryNeeded)));
 fs::remove_file(&pending).unwrap();let primary=d.at(&format!("{CHILD}/slot1.vxs2"));
 fs::remove_file(&primary).unwrap();assert_eq!(s.status(1,&c),Ok(Status::RecoveryRequired));
 assert!(matches!(s.load(1,&c),Err(Error::NotReady(Status::RecoveryRequired))));
 write(&primary,b"corrupt");assert_eq!(s.status(1,&c),Ok(Status::Corrupt));
 assert!(matches!(s.load(1,&c),Err(Error::NotReady(Status::Corrupt))));
 assert!(matches!(s.create(1,b.clone(),&c),Err(Error::NotReady(Status::Corrupt))));
 assert_eq!(fs::read(&primary).unwrap(),b"corrupt");
 fs::remove_file(&primary).unwrap();symlink(d.at("legacy-missing"),&primary).unwrap();
 assert_eq!(s.status(1,&c),Ok(Status::Unavailable));
 assert!(matches!(s.load(1,&c),Err(Error::NotReady(Status::Unavailable))));fs::remove_file(&primary).unwrap();
 write(&primary,&b);
 let changed_pack=manifest::assemble(&[&DEMO.replace("1.0.0","1.0.1")]).unwrap();
 let changed=Catalog::new(&changed_pack,&[Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[1,2,3]}]).unwrap();
 assert_eq!(s.status(1,&changed),Ok(Status::Incompatible));
 assert!(matches!(s.load(1,&changed),Err(Error::NotReady(Status::Incompatible))));
 assert_eq!(fs::read(&primary).unwrap(),b);
}
#[test]fn fixed_private_child_path_and_directory_identity(){
 let d=Temp::new();let outside=Temp::new();
 assert!(matches!(AndroidStore::from_trusted_files_dir(Path::new("relative/path")),Err(Error::Path)));
 assert!(matches!(AndroidStore::from_trusted_files_dir(&d.at("../x")),Err(Error::Path)));
 symlink(&outside.0,d.at(CHILD)).unwrap();assert!(d.at(CHILD).is_symlink());
 assert!(AndroidStore::from_trusted_files_dir(&d.0).is_err());assert!(!outside.at(".store-lock").exists());
 fs::remove_file(d.at(CHILD)).unwrap();
 write(&d.at(CHILD),b"ordinary");assert!(AndroidStore::from_trusted_files_dir(&d.0).is_err());assert_eq!(fs::read(d.at(CHILD)).unwrap(),b"ordinary");fs::remove_file(d.at(CHILD)).unwrap();
 fs::DirBuilder::new().mode(0o755).create(d.at(CHILD)).unwrap();assert!(AndroidStore::from_trusted_files_dir(&d.0).is_err());fs::remove_dir(d.at(CHILD)).unwrap();
 fs::set_permissions(&d.0,fs::Permissions::from_mode(0o777)).unwrap();assert!(matches!(AndroidStore::from_trusted_files_dir(&d.0),Err(Error::Parent)));
 fs::set_permissions(&d.0,fs::Permissions::from_mode(0o771)).unwrap();
 let c=cat();let mut s=d.open();assert_eq!(fs::metadata(d.at(CHILD)).unwrap().permissions().mode()&0o777,0o700);
 assert!(matches!(AndroidStore::from_parent_fd(File::open(&d.0).unwrap()),Err(Error::Store(store::Error::Busy))));
 // Rename actual child and create another named child; held fd continues
 // writing original directory; does not resolve the path again.
 fs::rename(d.at(CHILD),d.at("old-child")).unwrap();let mut second=d.open();
 let mut t=s.create(2,data(2,11),&c).unwrap();
 assert!(d.at("old-child/slot2.vxs2").exists());assert!(!d.at(&format!("{CHILD}/slot2.vxs2")).exists());
 assert_eq!(second.save(&mut t,data(2,12),&c),Err(Error::ForeignTicket));
 assert_eq!(second.status(2,&c),Ok(Status::Empty));
}
