// SPDX-License-Identifier: Apache-2.0
//! Actual filesystem and original finite pair, synthetic private fixtures only.
use crate::{pair::{self,Policy},pair_durable::{self,Durable,Error,Block,Reconcile},pair_store::{self,Status},pair_filesdir,finite::Session,manifest::{self,Pack},crafting::{self,Inventory,Stack},
 owner::{Registry,Key,Entry,BudgetLimits,HOT_CELLS,HOT_BYTES,WIRE_BYTES},original::{Center,Shift,Phase,MoveToken},delta::{self,Delta},adapter::EditReceipt,generator};
use std::{fs::{self,File,DirBuilder},os::unix::fs::{DirBuilderExt,PermissionsExt},path::PathBuf,sync::atomic::{AtomicUsize,Ordering},process::Command};
const DEMO:&str=include_str!("native-mod-manifest/samples/native-demo.nmod");
const AMBER:&str="native_demo:amber_tile";const SLATE:&str="native_demo:slate_chunk";const RECIPE:&str="native_demo:make_amber_tile";
const C:Center=Center{x:-1,layer:-2,z:-1};const FEET:[f32;3]=[8.2,16.001,12.2];const UP:[f32;3]=[12.2,17.001,12.2];
const SEED:i32=41;const WORLD:[u8;16]=*b"finite-world-v2!";
const BUDGET:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
static NEXT:AtomicUsize=AtomicUsize::new(1);
struct Tmp(PathBuf);
impl Tmp{
 fn new()->Self{let p=std::env::temp_dir().join(format!("nwp2-finite-durable-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));DirBuilder::new().mode(0o771).create(&p).unwrap();fs::set_permissions(&p,fs::Permissions::from_mode(0o771)).unwrap();Self(p)}
 fn fd(&self)->File{File::open(&self.0).unwrap()}
 fn store(&self)->PathBuf{self.0.join("opencore-nwp-private-v2-3d/native-inventory-world-pair-v2-3d")}
 fn primary(&self)->PathBuf{self.store().join("world.nwp2")}
 fn previous(&self)->PathBuf{self.store().join(".world.nwp2.previous")}
 fn pending(&self)->PathBuf{self.store().join(".world.nwp2.pending")}
}
impl Drop for Tmp{fn drop(&mut self){let _=fs::set_permissions(self.store(),fs::Permissions::from_mode(0o700));let _=fs::remove_dir_all(&self.0);}}
fn reg()->Registry{let mut v=crate::adapter::ORIGINAL.to_vec();v.push(crate::materials::UNSUPPORTED);Registry::new(&v).unwrap()}
fn pack()->Pack{manifest::assemble(&[DEMO]).unwrap()}
fn inv(p:&Pack,slate:u8,amber:u8,n:usize)->Inventory{
 let mut slots=vec![None;n];if slate>0{slots[0]=Some(Stack{item:p.item_by_name(SLATE).unwrap(),count:slate})}
 if amber>0{slots[usize::from(slate>0)]=Some(Stack{item:p.item_by_name(AMBER).unwrap(),count:amber})}
 Inventory::from_slots(p,&slots).unwrap()
}
fn create<'r>(t:&Tmp,p:&'r Pack,r:&'r Registry)->Durable<'r>{Durable::create(t.fd(),p,r,SEED,WORLD,C,FEET,BUDGET,generator::limits(128).unwrap(),inv(p,8,0,8)).unwrap()}
fn open<'r>(t:&Tmp,p:&'r Pack,r:&'r Registry,c:Center,feet:[f32;3])->Durable<'r>{Durable::open(t.fd(),p,r,SEED,WORLD,c,feet,BUDGET,generator::limits(128).unwrap()).unwrap()}
fn close(d:Durable<'_>){let i=d.info();if let Err((_d,e))=d.close(i.finite.horizon,i.operation){panic!("strict close failed {e:?}")}}
fn save(d:&mut Durable<'_>)->Result<pair_durable::SaveReceipt,Error>{let i=d.info();d.save(i.finite.horizon,i.operation,i.prior_digest)}
fn sync(d:&mut Durable<'_>)->Result<Reconcile,Error>{let i=d.info();d.reconcile(i.finite.horizon,i.operation)}
fn snap(d:&Durable<'_>)->Vec<u8>{d.snapshot(d.horizon()).unwrap()}
fn aim(d:&mut Durable<'_>){let p=d.game().pose();let target=3.*std::f32::consts::FRAC_PI_2;let mut dx=target-p[3];if dx>std::f32::consts::PI{dx-=std::f32::consts::TAU}if dx< -std::f32::consts::PI{dx+=std::f32::consts::TAU}d.look(d.horizon(),dx,p[4]+0.9).unwrap()}
fn craft_place(d:&mut Durable<'_>,p:&Pack)->EditReceipt{
 let c=d.craft_named(d.horizon(),RECIPE).unwrap();assert_eq!((c.result.count,c.result.consumed),(1,2));aim(d);
 let r=d.place_ray(d.horizon(),p.item_by_name(AMBER).unwrap()).unwrap().expect("actual lower/upper ray");
 assert_eq!((r.edit.before,r.edit.after),(0,7));assert!(r.edit.stamp.dirty);r.edit
}
fn actual_pair(d:&mut Durable<'_>,p:&Pack)->[EditReceipt;2]{
 let a=craft_place(d,p);assert_eq!((a.key.y,a.key.cell/256),(-2,15));
 d.teleport_current(d.horizon(),UP).unwrap();let b=craft_place(d,p);assert_eq!((b.key.y,b.key.cell/256),(-1,0));[a,b]
}
fn cells(d:&Durable<'_>)->Vec<(Entry,Box<[u16;HOT_CELLS]>)>{d.game().frame().keys().map(|k|{let v=d.game().view(k).unwrap();(v.stamp,Box::new(*v.cells))}).collect()}
fn actual_block(d:&Durable<'_>,r:EditReceipt)->u16{d.game().view(Key{x:r.key.x,y:r.key.y,z:r.key.z}).unwrap().cells[r.key.cell as usize]}
fn spawn(c:Center)->[f32;3]{let y=(14-(c.layer*16).rem_euclid(32)).rem_euclid(32)as f32+0.001;let z=(12-((c.z-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.2,y,z]}
fn move_to(d:&mut Durable<'_>,c:Center,f:[f32;3]){
 let t=d.begin_teleport(d.horizon(),c,f).unwrap();let mut n=0;while d.stage_next(d.horizon(),t).unwrap(){n+=1;assert!(n<=18)}
 d.commit(d.horizon(),t).unwrap();
}
fn check_pair_bytes(b:&[u8],p:&Pack,r:&Registry)->pair::Info{pair::validate(p,r,SEED,WORLD,generator::limits(128).unwrap(),b).unwrap()}
#[test]fn actual_durable_craft_place_seam_exact_cas_shift_reopen_no_drop(){
 let t=Tmp::new();let r=reg();let p=pack();
 // Sentinel user-store-shaped names under independent temp parent. Actual
 // new adapter must not touch or inspect either old SWD namespace.
 for old in ["opencore-swd-private-v1","opencore-swd-private-v2-3d","native-inventory-world-pairs-v1"]{
  fs::create_dir(t.0.join(old)).unwrap();fs::write(t.0.join(old).join("untouched"),b"old synthetic independent format").unwrap();
 }
 let mut d=create(&t,&p,&r);let old=fs::read(t.primary()).unwrap();assert_eq!(old,snap(&d));assert_eq!(d.disk_status(),Ok(Status::Ready));assert_eq!(d.info().saved_generation,1);
 assert!(matches!(Durable::open(t.fd(),&p,&r,SEED,WORLD,C,FEET,BUDGET,generator::limits(128).unwrap()),Err(Error::Adapter(pair_filesdir::AdapterError::Store(pair_store::Error::Busy)))));
 let edits=actual_pair(&mut d,&p);let candidate=snap(&d);let v=check_pair_bytes(&candidate,&p,&r);
 assert_eq!((v.generation,v.delta_revision,v.entries),(5,3,2));assert_eq!(d.inventory().total(&p,p.item_by_name(AMBER).unwrap()),Ok(0));
 assert_eq!(fs::read(t.primary()).unwrap(),old);assert!(d.info().finite.dirty);
 let was=d.info();assert!(d.begin_shift(d.horizon(),Shift{dx:0,dy:1,dz:0}).is_err());
 assert_eq!(d.save(d.horizon(),was.operation,[0;32]),Err(Error::Stale));assert_eq!(d.info(),was);
 let c=save(&mut d).unwrap();assert!(c.changed);assert_eq!((c.generation,c.delta_revision),(5,3));assert_eq!(c.digest,pair_durable::sha(&candidate));
 assert_eq!(fs::read(t.primary()).unwrap(),candidate);assert_eq!(fs::read(t.previous()).unwrap(),old);
 assert!(!d.info().finite.dirty);assert_eq!((d.info().saved_generation,d.info().saved_delta),(5,3));assert!(d.game().frame().keys().all(|k|!d.game().entry(k).unwrap().dirty));
 let c=save(&mut d).unwrap();assert!(!c.changed);assert_eq!(fs::read(t.primary()).unwrap(),candidate);
 let material=r.parse_line(crate::adapter::ORIGINAL[7]).unwrap().raw();
 assert!(edits.iter().all(|&e|actual_block(&d,e)==material));
 let far=Center{x:1_874_999,layer:62,z:-1_874_999};move_to(&mut d,far,spawn(far));move_to(&mut d,C,UP);
 assert!(edits.iter().all(|&e|actual_block(&d,e)==material));assert_eq!(candidate,snap(&d));
 close(d);let mut d=open(&t,&p,&r,C,UP);assert_eq!(snap(&d),candidate);assert!(edits.iter().all(|&e|actual_block(&d,e)==material));
 assert_eq!(d.inventory().total(&p,p.item_by_name(AMBER).unwrap()),Ok(0));assert_eq!(d.inventory().total(&p,p.item_by_name(SLATE).unwrap()),Ok(4));
 aim(&mut d);let stock=d.inventory().clone();let rm=d.remove_ray_no_drop(d.horizon()).unwrap().expect("actual saved amber destruction");assert_eq!(rm.edit.key,edits[1].key);assert_eq!(d.inventory(),&stock);
 save(&mut d).unwrap();let next=snap(&d);assert_ne!(next,candidate);assert_eq!(fs::read(t.previous()).unwrap(),candidate);close(d);
 let d=open(&t,&p,&r,C,UP);assert_eq!(snap(&d),next);assert_eq!(d.inventory().save(),stock.save());close(d);
 for old in ["opencore-swd-private-v1","opencore-swd-private-v2-3d","native-inventory-world-pairs-v1"]{assert_eq!(fs::read(t.0.join(old).join("untouched")).unwrap(),b"old synthetic independent format")}
 println!("PASS actual 2 crafts+2 signed seam stock placements, prior exact CAS and full pair publication, stamped ACK, far signed vertical move/re-entry/reopen, actual saved amber removal no drop, old namespaces untouched");
}
#[test]fn actual_postpublication_uncertain_and_partial_stamped_ack_reconcile(){
 let t=Tmp::new();let r=reg();let p=pack();let mut d=create(&t,&p,&r);let old=fs::read(t.primary()).unwrap();
 actual_pair(&mut d,&p);let candidate=snap(&d);let prior=d.info();
 d.inject_store("update-published",false);
 assert!(matches!(save(&mut d),Err(Error::Store(pair_store::Error::Indeterminate(..)))));let blocked=d.info();
 assert_eq!(blocked.blocked,Some(Block::Store));assert_eq!(blocked.saved_generation,1);assert_eq!(fs::read(t.primary()).unwrap(),candidate);
 assert_eq!(fs::read(t.previous()).unwrap(),old);assert_eq!(d.reconcile(d.horizon(),prior.operation),Err(Error::Stale));
 let before=cells(&d);let stock=d.inventory().clone();assert_eq!(d.place_ray(d.horizon(),p.item_by_name(AMBER).unwrap()),Err(Error::Blocked));assert_eq!(d.craft_named(d.horizon(),RECIPE),Err(Error::Blocked));
 assert_eq!(d.begin_shift(d.horizon(),Shift{dx:0,dy:1,dz:0}),Err(Error::Blocked));assert_eq!(d.look(d.horizon(),0.1,0.),Err(Error::Blocked));
 assert_eq!(d.info(),blocked);assert_eq!(cells(&d),before);assert_eq!(d.inventory(),&stock);
 // Fail AFTER actual first stamped owner ACK; complete NWP2 primary was
 // already authoritative, but saved pair horizon MUST remain old.
 d.fail_ack_test_only(1);assert!(sync(&mut d).is_err());assert_eq!(d.info().blocked,Some(Block::Ack));
 assert_eq!(d.info().saved_generation,1);assert_eq!(d.info().saved_delta,1);assert!(d.info().finite.dirty);
 assert_eq!(d.game().frame().keys().filter(|&k|d.game().entry(k).unwrap().dirty).count(),1);
 assert_eq!(snap(&d),candidate);let partial=d.info();assert!(d.can_close(d.horizon(),partial.operation).is_err());
 // An old horizon is stale after the partial ack epoch increased.
 assert_eq!(d.reconcile(blocked.finite.horizon,partial.operation),Err(Error::Stale));
 // Deliberate hostile/synthetic substitution after partial ACK, outside
 // cooperating lease trust boundary: even exact old Ready bytes may not
 // clear block once any owner stamp was acknowledged.
 fs::write(t.primary(),&old).unwrap();assert_eq!(sync(&mut d),Err(Error::Readback));assert_eq!(d.info().saved_generation,1);
 assert!(d.info().blocked.is_some());assert_eq!(snap(&d),candidate);fs::write(t.primary(),&candidate).unwrap();
 assert_eq!(sync(&mut d),Ok(Reconcile::CandidateCommitted));assert_eq!(d.info().saved_generation,5);assert_eq!(d.info().saved_delta,3);
 assert_eq!(d.info().blocked,None);assert_eq!(snap(&d),candidate);assert!(d.game().frame().keys().all(|k|!d.game().entry(k).unwrap().dirty));
 assert_eq!(d.inventory(),&stock);close(d);let d=open(&t,&p,&r,C,FEET);assert_eq!(snap(&d),candidate);close(d);
 println!("PASS actual post-rename indeterminate whole-pair candidate, blocked exact scope, injected first of two real stamped ACKs leaves old saved pair, stale epoch refusal and exact candidate resync/reopen");
}
#[test]fn actual_old_authoritative_obstruction_foreign_corrupt_and_same_size_valid_conflict(){
 let t=Tmp::new();let r=reg();let p=pack();let mut d=create(&t,&p,&r);let old=fs::read(t.primary()).unwrap();craft_place(&mut d,&p);let candidate=snap(&d);let before=cells(&d);
 // Guard fails before any staging; repair only the synthetic test mode.
 fs::set_permissions(t.store(),fs::Permissions::from_mode(0o755)).unwrap();assert!(save(&mut d).is_err());assert_eq!(d.info().blocked,Some(Block::Store));
 assert_eq!(fs::read(t.primary()).unwrap(),old);assert!(!t.pending().exists());assert!(sync(&mut d).is_err());
 fs::set_permissions(t.store(),fs::Permissions::from_mode(0o700)).unwrap();assert_eq!(sync(&mut d),Ok(Reconcile::OldAuthoritative{dirty:true}));assert_eq!(cells(&d),before);assert_eq!(snap(&d),candidate);
 // Same-sized physical corruption: fail closed, no candidate overwrite or
 // fallback. Restore the exact synthetic fixture manually only in test.
 let mut corrupt=old.clone();*corrupt.last_mut().unwrap()^=1;assert_eq!(corrupt.len(),old.len());fs::write(t.primary(),&corrupt).unwrap();
 assert!(save(&mut d).is_err());assert_eq!(fs::read(t.primary()).unwrap(),corrupt);assert!(!t.pending().exists());assert!(sync(&mut d).is_err());
 fs::write(t.primary(),&old).unwrap();assert_eq!(sync(&mut d),Ok(Reconcile::OldAuthoritative{dirty:true}));
 // Valid other pair of SAME world/gen/length but different inventory stock.
 // Both inner and outer checksums valid; only full old-byte CAS detects it.
 let other=Session::new(&p,&r,SEED,WORLD,C,FEET,BUDGET,generator::limits(128).unwrap(),inv(&p,7,0,8)).unwrap();
 let alternate=other.snapshot(other.horizon()).unwrap().0;assert_eq!(alternate.len(),old.len());assert_ne!(alternate,old);assert_eq!(check_pair_bytes(&alternate,&p,&r).generation,1);
 fs::write(t.primary(),&alternate).unwrap();assert_eq!(save(&mut d),Err(Error::Store(pair_store::Error::Conflict)));assert!(sync(&mut d).is_err());
 assert_eq!(fs::read(t.primary()).unwrap(),alternate);assert!(!t.pending().exists());fs::write(t.primary(),&old).unwrap();
 assert_eq!(sync(&mut d),Ok(Reconcile::OldAuthoritative{dirty:true}));assert_eq!(snap(&d),candidate);
 save(&mut d).unwrap();assert_eq!(fs::read(t.primary()).unwrap(),candidate);close(d);
 // Foreign assembled pack and wrong identity can't open or overwrite the
 // current complete pair, even when canonical item names are the same.
 let foreign=manifest::assemble(&[&DEMO.replace("1.0.0","1.0.1")]).unwrap();
 let l=generator::limits(128).unwrap();
 assert!(matches!(Durable::open(t.fd(),&foreign,&r,SEED,WORLD,C,FEET,BUDGET,l),Err(Error::Store(pair_store::Error::NotReady(Status::Incompatible)))));
 assert!(matches!(Durable::open(t.fd(),&p,&r,SEED+1,WORLD,C,FEET,BUDGET,l),Err(Error::Store(pair_store::Error::NotReady(Status::Incompatible)))));
 assert!(Durable::create(t.fd(),&p,&r,SEED,WORLD,C,FEET,BUDGET,l,inv(&p,8,0,8)).is_err());
 assert_eq!(fs::read(t.primary()).unwrap(),candidate);
 println!("PASS actual private-directory obstruction and exact old reconciliation; same-size bad CRC and valid same-generation different stock conflict; foreign pack/seed refusal, no overwrite/fallback");
}
#[test]fn explicit_one_use_discard_not_a_save_and_no_stale_consent(){
 let t=Tmp::new();let r=reg();let p=pack();let mut d=create(&t,&p,&r);let old=fs::read(t.primary()).unwrap();
 assert_eq!(d.prepare_discard(d.horizon(),d.info().operation),Err(Error::Invariant));craft_place(&mut d,&p);
 let h=d.horizon();let op=d.info().operation;let token=d.prepare_discard(h,op).unwrap();
 d.look(h,0.01,0.).unwrap();let (mut d,e)=d.confirm_discard(token,true).err().expect("stale moved horizon");assert_eq!(e,Error::Stale);
 let a=d.prepare_discard(d.horizon(),op).unwrap();let b=d.prepare_discard(d.horizon(),op).unwrap();
 let (d,e)=d.confirm_discard(a,true).err().expect("superseded");assert_eq!(e,Error::Stale);
 let (d,e)=d.confirm_discard(b,false).err().expect("cancel owner retained");assert_eq!(e,Error::Confirm);
 let(mut d,e)=d.confirm_discard(b,true).err().expect("canceled token stale");assert_eq!(e,Error::Stale);
 let token=d.prepare_discard(d.horizon(),op).unwrap();assert!(d.confirm_discard(token,true).is_ok());assert_eq!(fs::read(t.primary()).unwrap(),old);
 let mut d=open(&t,&p,&r,C,FEET);assert_eq!(snap(&d),old);assert_eq!(d.inventory().total(&p,p.item_by_name(SLATE).unwrap()),Ok(8));
 assert_eq!(d.inventory().total(&p,p.item_by_name(AMBER).unwrap()),Ok(0));craft_place(&mut d,&p);
 let (mut d,e)=d.confirm_discard(token,true).err().expect("foreign owner");assert_eq!(e,Error::Stale);
 // Real prepublication cut returns blocked with a complete pending candidate.
 d.inject_store("pending-fsynced",false);let candidate=snap(&d);assert!(save(&mut d).is_err());
 assert_eq!(d.disk_status(),Ok(Status::RecoveryRequired));assert_eq!(fs::read(t.pending()).unwrap(),candidate);assert_eq!(fs::read(t.primary()).unwrap(),old);
 let t0=d.prepare_discard(d.horizon(),d.info().operation).unwrap();assert!(sync(&mut d).is_err());
 let (mut d,e)=d.confirm_discard(t0,true).err().expect("actual operation invalidated old consent");assert_eq!(e,Error::Stale);
 let next=d.prepare_discard(d.horizon(),d.info().operation).unwrap();assert!(d.confirm_discard(next,true).is_ok());
 assert_eq!(fs::read(t.pending()).unwrap(),candidate);assert_eq!(fs::read(t.primary()).unwrap(),old);
 assert!(matches!(Durable::open(t.fd(),&p,&r,SEED,WORLD,C,FEET,BUDGET,generator::limits(128).unwrap()),Err(Error::Store(pair_store::Error::NotReady(Status::RecoveryRequired)))));
 println!("PASS exact one-use volatile-only discard, stale/superseded/canceled/foreign/op consent rejected, blocked stage retained and no implicit fallback");
}
#[test]fn child_actual_durable_cut(){
 let Some(path)=std::env::var_os("NWP2_SYNTHETIC_CHILD_PATH")else{return};let phase=std::env::var("NWP2_SYNTHETIC_CUT").unwrap();
 let r=reg();let p=pack();let mut d=Durable::open(File::open(path).unwrap(),&p,&r,SEED,WORLD,C,FEET,BUDGET,generator::limits(128).unwrap()).unwrap();craft_place(&mut d,&p);
 // Test-only subprocess fault at actual filesystem checkpoints.
 let cut=match phase.as_str(){
  "pending-created"=>"pending-created","pending-written"=>"pending-written","pending-fsynced"=>"pending-fsynced","pending-verified"=>"pending-verified","pending-dir-fsynced"=>"pending-dir-fsynced",
  "backup-created"=>"backup-created","backup-written"=>"backup-written","backup-fsynced"=>"backup-fsynced","backup-verified"=>"backup-verified","backup-dir-fsynced"=>"backup-dir-fsynced",
  "backup-published"=>"backup-published","backup-publish-dir-fsynced"=>"backup-publish-dir-fsynced","update-published"=>"update-published","update-dir-fsynced"=>"update-dir-fsynced","update-readback"=>"update-readback",
  "dirty-exit"=>{std::process::exit(94)},"clean"=>"",_=>panic!("invalid test cut"),
 };
 if !cut.is_empty(){d.inject_store(cut,true)}save(&mut d).unwrap();close(d);
 // Parent owns the synthetic directory; this child never removes it.
}
#[test]fn actual_subprocess_whole_pair_old_or_new_cuts(){
 let r=reg();let p=pack();
 // Independently build the exact intended complete next pair through pure
 // checked original authority; compare EVERY actual primary byte at cuts.
 let mut s=Session::new(&p,&r,SEED,WORLD,C,FEET,BUDGET,generator::limits(128).unwrap(),inv(&p,8,0,8)).unwrap();
 let old=s.snapshot(s.horizon()).unwrap().0;s.craft_named(s.horizon(),RECIPE).unwrap();
 let p0=s.game().pose();s.look(s.horizon(),-std::f32::consts::FRAC_PI_2,p0[4]+0.9).unwrap();
 let edit=s.place_ray(s.horizon(),p.item_by_name(AMBER).unwrap()).unwrap().unwrap().edit;
 let next=s.snapshot(s.horizon()).unwrap().0;let mut cuts=0;let mut reopens=0;
 for phase in ["dirty-exit","pending-created","pending-written","pending-fsynced","pending-verified","pending-dir-fsynced",
  "backup-created","backup-written","backup-fsynced","backup-verified","backup-dir-fsynced","backup-published","backup-publish-dir-fsynced",
  "update-published","update-dir-fsynced","update-readback","clean"] {
  let t=Tmp::new();let d=create(&t,&p,&r);close(d);
  let child=Command::new(std::env::current_exe().unwrap()).args(["--exact","verify_durable::child_actual_durable_cut","--test-threads=1"]).env("NWP2_SYNTHETIC_CHILD_PATH",&t.0).env("NWP2_SYNTHETIC_CUT",phase).output().unwrap();
  match phase{"clean"=>assert!(child.status.success(),"child clean {child:?}"),"dirty-exit"=>assert_eq!(child.status.code(),Some(94)),_=>assert_eq!(child.status.code(),Some(93),"{phase} {child:?}")}
  let after=fs::read(t.primary()).unwrap();let published=phase.starts_with("update-")||phase=="clean";
  assert_eq!(&after,if published{&next}else{&old},"phase {phase}");
  let v=check_pair_bytes(&after,&p,&r);assert_eq!(v.generation,if published{3}else{1});
  if published||phase=="dirty-exit"{
   let d=open(&t,&p,&r,C,FEET);assert_eq!(snap(&d),after);
   assert_eq!(d.inventory().total(&p,p.item_by_name(SLATE).unwrap()),Ok(if published{6}else{8}));
   assert_eq!(d.inventory().total(&p,p.item_by_name(AMBER).unwrap()),Ok(0));
   assert_eq!(actual_block(&d,edit),r.parse_line(crate::adapter::ORIGINAL[if published{7}else{0}]).unwrap().raw());
   close(d);reopens+=1;
  }else{
   assert!(t.pending().exists());assert!(matches!(Durable::open(t.fd(),&p,&r,SEED,WORLD,C,FEET,BUDGET,generator::limits(128).unwrap()),Err(Error::Store(pair_store::Error::NotReady(Status::RecoveryRequired)))));
   assert_eq!(fs::read(t.primary()).unwrap(),old);
  }
  if published{assert_eq!(fs::read(t.previous()).unwrap(),old)}cuts+=1;
 }
 println!("PASS {cuts} actual child-process scenarios (15 precise filesystem cuts + dirty exit + clean), every primary exact OLD or NEW whole NWP2, {reopens} actual complete stock+block Ready reopens, all prepublication residue blocked; no physical power-cut claim");
}
#[test]fn actual_max_pair_readback_and_monotone_store_transition(){
 let t=Tmp::new();let r=reg();let p=pack();let l=generator::limits(delta::MAX_ENTRIES).unwrap();
 let id=generator::identity(&r,SEED,WORLD).unwrap();let item=p.item_by_name(AMBER).unwrap();let inventory=Inventory::from_slots(&p,&[Some(Stack{item,count:1});64]).unwrap();
 let empty=Delta::new(id,l).unwrap();let old=pair::encode(&p,&Policy::new(&p,&r).unwrap(),1,&empty,&inventory).unwrap().0;
 let mut store=pair_filesdir::open_app_files_dir(t.fd(),&p,&r,SEED,WORLD,l).unwrap();store.create(&old).unwrap();
 let mut d=Delta::new(id,l).unwrap();for j in 0..delta::MAX_ENTRIES{let k=delta::Key{x:99,y:-64+(j/HOT_CELLS)as i32,z:-99,cell:(j%HOT_CELLS)as u16};let v=generator::base(id,k);assert!(d.edit(d.revision(),k,v,(v+1)%8,&generator::base).unwrap())}
 let max=pair::encode(&p,&Policy::new(&p,&r).unwrap(),d.revision(),&d,&inventory).unwrap().0;assert_eq!(max.len(),pair::MAX_BYTES);
 // Different inventory shape is never an update in same world.
 let wrong=pair::encode(&p,&Policy::new(&p,&r).unwrap(),2,&empty,&Inventory::new(&p,63).unwrap()).unwrap().0;
 assert_eq!(store.update(&old,&wrong),Err(pair_store::Error::Revision));assert_eq!(store.load().unwrap().bytes,old);
 store.update(&old,&max).unwrap();let read=store.load().unwrap();assert_eq!(read.bytes,max);assert_eq!(read.bytes.capacity(),pair::MAX_BYTES+1);
 // A syntactically valid +1 generation with regressed SWD2 revision is
 // not an admissible pair evolution; no generation-only CAS.
 let regressed=pair::encode(&p,&Policy::new(&p,&r).unwrap(),d.revision()+1,&empty,&inventory).unwrap().0;
 assert_eq!(store.update(&max,&regressed),Err(pair_store::Error::Revision));drop(read);drop(store);drop(d);
 let mut d=Durable::open(t.fd(),&p,&r,SEED,WORLD,C,FEET,BUDGET,l).unwrap();assert_eq!(snap(&d),max);aim(&mut d);
 let h=d.horizon();assert!(d.place_ray(h,item).is_err());assert_eq!(d.horizon(),h);assert_eq!(snap(&d),max);
 let r=save(&mut d).unwrap();assert!(!r.changed);assert_eq!(r.bytes,pair::MAX_BYTES);assert_eq!(fs::read(t.primary()).unwrap(),max);close(d);
 println!("PASS actual full {}B NWP2 max+1 readback capacity {}B, monotone pair delta/slot guard, no-op fsync exact reopen/full-cap intact, named proof peak {}B",pair::MAX_BYTES,pair::MAX_BYTES+1,r.named_proof_peak);
}

#[test]fn actual_create_failure_before_after_publication_requires_explicit_open(){
 let r=reg();let p=pack();let l=generator::limits(128).unwrap();
 let initial=Session::new(&p,&r,SEED,WORLD,C,FEET,BUDGET,l,inv(&p,8,0,8)).unwrap();
 let wire=initial.snapshot(initial.horizon()).unwrap().0;
 for phase in ["pending-fsynced","create-published"]{
  let t=Tmp::new();let mut store=pair_filesdir::open_app_files_dir(t.fd(),&p,&r,SEED,WORLD,l).unwrap();
  store.inject(phase,false);assert!(store.create(&wire).is_err());drop(store);
  if phase=="create-published"{
   assert_eq!(fs::read(t.primary()).unwrap(),wire);let d=open(&t,&p,&r,C,FEET);assert_eq!(snap(&d),wire);close(d);
   assert!(Durable::create(t.fd(),&p,&r,SEED,WORLD,C,FEET,BUDGET,l,inv(&p,8,0,8)).is_err());
   assert_eq!(fs::read(t.primary()).unwrap(),wire);
  }else{
   assert!(!t.primary().exists());assert_eq!(fs::read(t.pending()).unwrap(),wire);
   assert!(matches!(Durable::open(t.fd(),&p,&r,SEED,WORLD,C,FEET,BUDGET,l),Err(Error::Store(pair_store::Error::NotReady(Status::RecoveryRequired)))));
  }
 }
 println!("PASS actual create failure before rename leaves blocked pending, after rename leaves complete authoritative pair requiring explicit Ready open; no automatic retry or second create");
}
