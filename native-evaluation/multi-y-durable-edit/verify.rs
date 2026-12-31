// SPDX-License-Identifier: Apache-2.0
//! Independent deterministic signed-Y tests and actual original ray+GL+disk.
use super::*;
use crate::{owner::{Registry,Key,BudgetLimits,HOT_BYTES,WIRE_BYTES,HOT_CELLS,Entry},original::{Center,Shift,Phase,MoveToken},
 durable::{Durable,Error,Reconcile},delta::{Delta,Identity,Key as DKey},adapter::EditReceipt,presenter::{Presenter,Surface,RenderBudget}};
use std::{fs::{self,File,DirBuilder},os::unix::fs::{DirBuilderExt,PermissionsExt},path::{Path,PathBuf},
 sync::atomic::{AtomicUsize,Ordering},process::Command};
include!("egl_helpers.rs");include!("context.rs");
const PAYLOAD:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const SMALL:BudgetLimits=BudgetLimits{bytes:18*HOT_BYTES+2*WIRE_BYTES,slots:20,jobs:1};
const C:Center=Center{x:-1,layer:-2,z:-1};const FEET:[f32;3]=[8.2,16.001,12.2];
const WORLD:[u8;16]=[0x17;16];const SEED:i32=41;
static TEMP:AtomicUsize=AtomicUsize::new(1);
struct Tmp(PathBuf);
impl Tmp{fn new()->Self{let p=std::env::temp_dir().join(format!("swd2-original-test-{}-{}",std::process::id(),TEMP.fetch_add(1,Ordering::Relaxed)));DirBuilder::new().mode(0o771).create(&p).unwrap();fs::set_permissions(&p,fs::Permissions::from_mode(0o771)).unwrap();Self(p)}fn fd(&self)->File{File::open(&self.0).unwrap()}fn primary(&self)->PathBuf{self.0.join("opencore-swd-private-v2-3d/streaming-world-delta-v2-3d/world.swd2")}fn prev(&self)->PathBuf{self.primary().with_file_name(".world.swd2.previous")}}
impl Drop for Tmp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn reg()->Registry{let mut a=crate::adapter::ORIGINAL.to_vec();a.push(crate::materials::UNSUPPORTED);Registry::new(&a).unwrap()}
fn create<'r>(t:&Tmp,r:&'r Registry,entries:usize,budget:BudgetLimits)->Durable<'r>{Durable::create(t.fd(),r,C,FEET,budget,generator::limits(entries).unwrap(),SEED,WORLD).unwrap()}
fn open<'r>(t:&Tmp,r:&'r Registry,entries:usize,budget:BudgetLimits,c:Center,p:[f32;3])->Durable<'r>{Durable::open(t.fd(),r,c,p,budget,generator::limits(entries).unwrap(),SEED,WORLD).unwrap()}
fn close(d:Durable<'_>){if let Err((_s,e))=d.close(){panic!("strict close {e:?}")}}
fn save(d:&mut Durable<'_>)->durable::SaveReceipt{let i=d.info();d.save(i.live,i.prior_digest).unwrap()}
fn spawn(c:Center)->[f32;3]{let y=(14-(c.layer*16).rem_euclid(32)).rem_euclid(32)as f32+0.001;let z=(12-((c.z-1)*16).rem_euclid(32)).rem_euclid(32)as f32;[19.2,y,z]}
fn fill(d:&mut Durable<'_>,token:MoveToken)->usize{let mut n=0;while d.stage_next(token).unwrap(){n+=1;assert!(n<=18)}n}
fn move_to(d:&mut Durable<'_>,c:Center,p:[f32;3]){let t=d.begin_teleport(d.info().scene_revision,c,p).unwrap();fill(d,t);d.commit(t).unwrap();d.verify_resident().unwrap()}
fn ray(d:&mut Durable<'_>,action:u32)->Result<Option<EditReceipt>,Error>{let i=d.info();d.edit_ray(i.scene_revision,i.live,action)}
fn aim(d:&mut Durable<'_>,yaw:f32,pitch:f32){let p=d.game().pose();let mut dyaw=yaw-p[3];if dyaw>std::f32::consts::PI{dyaw-=std::f32::consts::TAU}if dyaw< -std::f32::consts::PI{dyaw+=std::f32::consts::TAU}d.look(dyaw,p[4]-pitch).unwrap();}
#[derive(PartialEq,Eq,Debug)]struct Snap{scene:u64,epoch:u64,pose:[u32;6],center:Center,live:u64,saved:u64,entries:usize,cell:Vec<(Entry,Box<[u16;HOT_CELLS]>)>}
fn snap(d:&Durable<'_>)->Snap{let g=d.game();let i=d.info();Snap{scene:g.revision(),epoch:g.epoch(),pose:g.pose().map(f32::to_bits),center:g.center(),live:i.live,saved:i.saved,entries:i.entries,cell:g.frame().keys().map(|k|{let v=g.view(k).unwrap();(v.stamp,Box::new(*v.cells))}).collect()}}
fn mat(k:DKey)->u8{let i=k.cell as usize;let x=k.x*16+(i%16)as i32;let y=k.y*16+(i/256)as i32;let z=k.z*16+((i/16)%16)as i32;
 let bx=x.rem_euclid(16);let bz=z.rem_euclid(32);let ly=y.rem_euclid(32);
 let h=(x as u32).wrapping_mul(0x9e3779b1)^(z as u32).wrapping_mul(0x85ebca77)^(SEED as u32);
 let corridor=(10..=14).contains(&bz);let height=if corridor{13+bx/4}else{12+(h%3)as i32};
 if ly<height-2{3}else if ly<height{2}else if ly==height{if corridor{4}else{1}}else if !corridor&&bx==10&&bz%8==2&&ly<=height+4{7}else if !corridor&&bx==5&&bz==25&&ly<=height+3{5}else{0}}
fn check_cells(d:&Durable<'_>,map:&std::collections::BTreeMap<DKey,u8>,r:&Registry)->usize{
 let ids:[u16;8]=std::array::from_fn(|i|r.parse_line(crate::adapter::ORIGINAL[i]).unwrap().raw());let mut n=0;
 for k in d.game().frame().keys(){let v=d.game().view(k).unwrap();for i in 0..HOT_CELLS{let key=DKey{x:k.x,y:k.y,z:k.z,cell:i as u16};let val=map.get(&key).copied().unwrap_or_else(||mat(key));assert_eq!(v.cells[i],ids[val as usize]);n+=1;}}
 n
}
fn record(map:&mut std::collections::BTreeMap<DKey,u8>,r:EditReceipt){
 assert_eq!(map.get(&r.key).copied().unwrap_or_else(||mat(r.key)),r.before);
 if r.after==mat(r.key){map.remove(&r.key);}else{map.insert(r.key,r.after);}
 assert!(r.stamp.dirty&&r.stamp.key==Key{x:r.key.x,y:r.key.y,z:r.key.z});
}
fn crc(b:&[u8])->u32{let mut c=0xffffffffu32;for &x in b{c^=x as u32;for _ in 0..8{c=(c>>1)^(0xedb88320u32&0u32.wrapping_sub(c&1));}}!c}
fn repair(b:&mut[u8]){let n=b.len();let c=crc(&b[..n-4]);b[n-4..].copy_from_slice(&c.to_le_bytes());}
fn wire_check(b:&[u8],id:Identity,map:&std::collections::BTreeMap<DKey,u8>,rev:u64){
 assert_eq!(&b[..8],b"SWD2\x02\x00\x00\x00");assert_eq!(i32::from_le_bytes(b[8..12].try_into().unwrap()),SEED);
 assert_eq!(&b[12..44],&id.generator);assert_eq!(&b[44..76],&id.registry);assert_eq!(&b[76..92],&id.world);
 assert_eq!(u64::from_le_bytes(b[92..100].try_into().unwrap()),rev);assert_eq!(u32::from_le_bytes(b[100..104].try_into().unwrap())as usize,map.len());assert_eq!(b.len(),108+16*map.len());
 assert_eq!(crc(&b[..b.len()-4]),u32::from_le_bytes(b[b.len()-4..].try_into().unwrap()));
 for (&(k,v),w) in map.iter().map(|(k,v)|(*k,*v)).collect::<Vec<_>>().iter().zip(b[104..b.len()-4].chunks_exact(16)){
  assert_eq!(i32::from_le_bytes(w[..4].try_into().unwrap()),k.x);assert_eq!(i32::from_le_bytes(w[4..8].try_into().unwrap()),k.y);assert_eq!(i32::from_le_bytes(w[8..12].try_into().unwrap()),k.z);assert_eq!(u16::from_le_bytes(w[12..14].try_into().unwrap()),k.cell);assert_eq!(w[14],mat(k));assert_eq!(w[15],v);
 }
}
#[test]fn swd2_exact_signed_keys_crc_identity_and_prepare(){
 let r=reg();let id=generator::identity(&r,SEED,WORLD).unwrap();let l=generator::limits(32).unwrap();let mut d=Delta::new(id,l).unwrap();let mut m=std::collections::BTreeMap::new();
 for k in [DKey{x:-1875000,y:-64,z:1875000,cell:4095},DKey{x:-1,y:-1,z:-1,cell:255},DKey{x:-1,y:0,z:-1,cell:255},DKey{x:-1,y:1,z:-1,cell:255},DKey{x:1875000,y:63,z:-1875000,cell:0}]{
  let base=mat(k);assert_eq!(generator::base(id,k),base);let v=(base+1)%8;let rev=d.revision();let old=d.encode(&generator::base).unwrap();drop(d.prepare_edit(rev,k,base,v,&generator::base).unwrap());assert_eq!(d.encode(&generator::base).unwrap(),old);
  assert!(d.prepare_edit(rev,k,base,v,&generator::base).unwrap().commit());m.insert(k,v);
 }
 let b=d.encode(&generator::base).unwrap();wire_check(&b,id,&m,d.revision());let q=Delta::decode(&b,id,l,&generator::base).unwrap();assert_eq!(q.encode(&generator::base).unwrap(),b);
 for(k,v)in m.iter(){assert_eq!(q.materialize(k.x,k.y,k.z,&generator::base).unwrap()[k.cell as usize],*v);}
 for (at,value) in [(0usize,b'X'),(3,b'1'),(4,1),(104+14,8),(104+15,8)]{
  let mut c=b.clone();c[at]=value;repair(&mut c);assert!(Delta::decode(&c,id,l,&generator::base).is_err());
 }
 let mut c=b.clone();c[108..112].copy_from_slice(&64i32.to_le_bytes());repair(&mut c);assert_eq!(Delta::decode(&c,id,l,&generator::base).err(),Some(delta::Error::Bounds));
 let mut c=b.clone();c[116..118].copy_from_slice(&4096u16.to_le_bytes());repair(&mut c);assert_eq!(Delta::decode(&c,id,l,&generator::base).err(),Some(delta::Error::Bounds));
 let mut c=b.clone();c[120..136].copy_from_slice(&b[104..120]);repair(&mut c);assert_eq!(Delta::decode(&c,id,l,&generator::base).err(),Some(delta::Error::Order));
 let mut c=b.clone();c[105]^=1;assert!(Delta::decode(&c,id,l,&generator::base).is_err());assert!(Delta::decode(&b,Identity{world:[9;16],..id},l,&generator::base).is_err());
 assert!(Delta::decode(&b,id,generator::limits(1).unwrap(),&generator::base).is_err());
}
#[test]fn actual_ray_negative_y_seams_save_shift_and_reopen(){
 let t=Tmp::new();let r=reg();let olddir=t.0.join("opencore-swd-private-v1");DirBuilder::new().mode(0o700).create(&olddir).unwrap();fs::write(olddir.join("legacy-sentinel"),b"untouched SWD1 fixture").unwrap();
 let mut d=create(&t,&r,64,PAYLOAD);let mut map=std::collections::BTreeMap::new();let mut verified=check_cells(&d,&map,&r);
 let initial=fs::read(t.primary()).unwrap();assert_eq!(initial.len(),108);assert_eq!(d.info().live,1);
 // Actual ray remove on two floors across Y=-16 seam at signed X/Z.
 aim(&mut d,0.,-1.50);let pose=d.game().pose().map(f32::to_bits);let a=ray(&mut d,1).unwrap().expect("lower real ray");assert_eq!(a.key.y,-2);assert_eq!(a.key.cell/256,15);assert_eq!(pose,d.game().pose().map(f32::to_bits));record(&mut map,a);
 d.teleport_current(d.info().scene_revision,[12.2,17.001,12.2]).unwrap();let b=ray(&mut d,1).unwrap().expect("upper real ray");assert_eq!(b.key.y,-1);assert_eq!(b.key.cell/256,0);record(&mut map,b);
 // Deliberate actual placement using shared ray gate, away from body.
 d.select(7).unwrap();let mut placement=None;
 'outer:for x in [4.2,8.2,12.2]{let y=14.+(x as i32%16/4)as f32+0.001;for yaw in [0.,1.57,3.14,4.71]{for pitch in [-0.3,-0.6,-0.9]{
   let q=[x,y,12.2];if d.teleport_current(d.info().scene_revision,q).is_err(){continue}
   aim(&mut d,yaw,pitch);if let Some(p)=ray(&mut d,2).unwrap(){placement=Some(p);break 'outer}
 }}}
 let p=placement.expect("actual ray amber placement");assert_eq!(p.after,7);record(&mut map,p);verified+=check_cells(&d,&map,&r);
 let old=snap(&d);assert!(d.begin_shift(d.info().scene_revision,Shift{dx:0,dy:1,dz:0}).is_err());assert_eq!(snap(&d),old);
 assert!(d.save(d.info().live,[0;32]).is_err());assert_eq!(fs::read(t.primary()).unwrap(),initial);
 assert!(d.edit_ray(d.info().scene_revision-1,d.info().live,1).is_err());assert_eq!(snap(&d),old);
 let saved=save(&mut d);assert_eq!(saved.revision,d.info().saved);assert!(saved.changed);let exact=fs::read(t.primary()).unwrap();
 wire_check(&exact,generator::identity(&r,SEED,WORLD).unwrap(),&map,saved.revision);assert_eq!(fs::read(t.prev()).unwrap(),initial);
 assert!(d.game().frame().keys().all(|k|!d.game().entry(k).unwrap().dirty));assert_eq!(d.info().entries,map.len());assert_eq!(save(&mut d).changed,false);
 // No automatic pose/frame changes: explicit checked vertical window move;
 // re-enter evicted signed layers and prove overlay re-materialization.
 let up=Center{x:-1,layer:-1,z:-1};move_to(&mut d,up,spawn(up));verified+=check_cells(&d,&map,&r);move_to(&mut d,C,FEET);verified+=check_cells(&d,&map,&r);
 for far in [Center{x:-1_874_999,layer:-64,z:1_874_999},Center{x:1_874_999,layer:62,z:-1_874_999}]{move_to(&mut d,far,spawn(far));verified+=check_cells(&d,&map,&r);}
 move_to(&mut d,C,FEET);verified+=check_cells(&d,&map,&r);close(d);
 let d=open(&t,&r,64,PAYLOAD,C,FEET);assert_eq!(d.info().live,saved.revision);verified+=check_cells(&d,&map,&r);assert_eq!(fs::read(t.primary()).unwrap(),exact);close(d);
 assert_eq!(fs::read(olddir.join("legacy-sentinel")).unwrap(),b"untouched SWD1 fixture");
 println!("PASS actual 3D ray remove across y=-17/-16 and amber placement, dirty global shift/CAS stale, exact SWD2 save+re-enter/reopen, {verified} independent cells");
}
#[test]fn actual_indeterminate_reconcile_and_residue_no_fallback(){
 let t=Tmp::new();let r=reg();let mut d=create(&t,&r,32,PAYLOAD);aim(&mut d,0.,-1.5);assert!(ray(&mut d,1).unwrap().is_some());
 let old=fs::read(t.primary()).unwrap();let i=d.info();d.inject_store("update-published",false);
 assert!(matches!(d.save(i.live,i.prior_digest),Err(Error::Store(store::Error::Indeterminate(..)))));
 assert!(d.info().blocked.is_some()&&d.info().saved==1);assert_ne!(fs::read(t.primary()).unwrap(),old);
 let state=snap(&d);assert!(ray(&mut d,1).is_err()&&d.begin_shift(d.info().scene_revision,Shift{dx:1,dy:0,dz:0}).is_err()&&d.can_close().is_err());assert_eq!(state,snap(&d));
 assert_eq!(d.reconcile(i.live,i.operation),Err(Error::Stale));let now=d.info();assert_eq!(d.reconcile(now.live,now.operation).unwrap(),Reconcile::CandidateCommitted);
 assert_eq!(d.info().live,d.info().saved);assert_eq!(fs::read(t.prev()).unwrap(),old);close(d);
 let mut d=open(&t,&r,32,PAYLOAD,C,FEET);let yes=d.edit_cell_test_only([10,15,12],0).unwrap();assert!(yes);let prior=fs::read(t.primary()).unwrap();
 let i=d.info();d.inject_store("pending-fsynced",false);assert!(d.save(i.live,i.prior_digest).is_err());assert_eq!(d.disk_status().unwrap(),store::Status::RecoveryRequired);
 let pending=t.primary().with_file_name(".world.swd2.pending");let candidate=fs::read(&pending).unwrap();assert_ne!(candidate,prior);assert_eq!(fs::read(t.primary()).unwrap(),prior);
 let i=d.info();assert!(d.reconcile(i.live,i.operation).is_err());assert_eq!(fs::read(&pending).unwrap(),candidate);
 let x=d.info();let (d,e)=match d.abandon(false,x.live,x.operation){Err(v)=>v,Ok(())=>panic!("unconfirmed abandon")};assert_eq!(e,Error::Confirm);
 let x=d.info();assert!(d.abandon(true,x.live,x.operation).is_ok());
 assert!(matches!(Durable::open(t.fd(),&r,C,FEET,PAYLOAD,generator::limits(32).unwrap(),SEED,WORLD),Err(Error::Store(store::Error::NotReady(store::Status::RecoveryRequired)))));
 assert_eq!(fs::read(t.primary()).unwrap(),prior);assert_eq!(fs::read(&pending).unwrap(),candidate);
 println!("PASS actual post-rename indeterminate exact candidate file+dir resync, prepublication residue blocked/no fallback, explicit volatile abandon only");
}
#[test]fn full_capacity_and_payload_budget_refusal_exact(){
 let t=Tmp::new();let r=reg();let l=generator::limits(delta::MAX_ENTRIES).unwrap();let id=generator::identity(&r,SEED,WORLD).unwrap();
 let empty=Delta::new(id,l).unwrap().encode(&generator::base).unwrap();
 let mut s=filesdir::open_app_files_dir(t.fd(),id,l,generator::base as fn(Identity,DKey)->u8).unwrap();s.create(&empty).unwrap();
 let mut d=Delta::new(id,l).unwrap();for i in 0..delta::MAX_ENTRIES{let k=DKey{x:99,y:-64+(i/HOT_CELLS)as i32,z:99,cell:(i%HOT_CELLS)as u16};let b=mat(k);d.edit(d.revision(),k,b,(b+1)%8,&generator::base).unwrap();}
 let full=d.encode(&generator::base).unwrap();assert_eq!(full.len(),generator::MAX_SAVE_WIRE);s.update(&empty,&full).unwrap();assert_eq!(s.load().unwrap().bytes,full);drop(s);
 let mut d=open(&t,&r,delta::MAX_ENTRIES,SMALL,C,FEET);assert_eq!(d.info().entries,delta::MAX_ENTRIES);aim(&mut d,0.,-1.5);
 let old=snap(&d);assert!(ray(&mut d,1).is_err());assert_eq!(snap(&d),old);assert!(!save(&mut d).changed);assert_eq!(fs::read(t.primary()).unwrap(),full);
 let old=snap(&d);let f=Center{x:800,layer:62,z:-800};assert!(d.begin_teleport(d.info().scene_revision,f,spawn(f)).is_err());assert_eq!(snap(&d),old);close(d);
 println!("PASS actual full SWD2 16384 entries/{} bytes reopen, new ray budget atomic, no-op save and tiny payload shift backpressure",full.len());
}
#[test]fn actual_same_renderer_pixels_save_reopen_and_stale_cache(){
 let t=Tmp::new();let r=reg();let mut d=create(&t,&r,32,PAYLOAD);
 let ctx=Context::new();let v=16384;let rb=RenderBudget{vertex_limit:v,proof_scratch_bytes:v*24,diagnostic_scratch_bytes:v*24,diagnostic_old_new_gpu_bytes:2*v*24,cache_cpu_bytes:512*1024,cache_gpu_bytes:2*1024*1024,attachment_bytes:(W*H*16)as usize};
 let mut p=Presenter::new(&r,Surface{width:W,height:H},rb).unwrap();let mut frames=0;
 let draw=|p:&mut Presenter,d:&Durable<'_>,frames:&mut usize|{
  let rc=p.draw(d.game()).unwrap();assert_eq!(rc.scene_revision,d.game().revision());let h=p.front_handles().unwrap();
  let got=crate::host_oracle::snapshot(d.game(),h,false);let exp=crate::host_oracle::snapshot(d.game(),h,true);assert_eq!(got,exp);*frames+=1;got};
 let before=draw(&mut p,&d,&mut frames);aim(&mut d,0.,-1.50);let aimed=draw(&mut p,&d,&mut frames);
 assert!(ray(&mut d,1).unwrap().is_some());assert!(!p.front_status(d.game()).unwrap().current);let edited=draw(&mut p,&d,&mut frames);assert_ne!(aimed,edited);
 save(&mut d);assert!(!p.front_status(d.game()).unwrap().current);assert_eq!(draw(&mut p,&d,&mut frames),edited);
 close(d);let mut d=open(&t,&r,32,PAYLOAD,C,FEET);aim(&mut d,0.,-1.50);assert_eq!(draw(&mut p,&d,&mut frames),edited);
 assert_ne!(before,edited);close(d);p.close().unwrap();ctx.destroy();println!("PASS actual original shared Presenter/independent flat {} RGBA8+quantizedD24 frames/{} pixels per format, edit/save/reopen exact and epoch invalidation",frames,frames*W as usize*H as usize);
}
#[test]fn child_durable_process(){
 let Some(path)=std::env::var_os("SWD2_SYNTHETIC_CHILD_PATH")else{return};
 let mode=std::env::var("SWD2_SYNTHETIC_CHILD_MODE").unwrap();let r=reg();
 let mut d=Durable::open(File::open(path).unwrap(),&r,C,FEET,PAYLOAD,generator::limits(64).unwrap(),SEED,WORLD).unwrap();
 aim(&mut d,0.,-1.5);let p=ray(&mut d,1).unwrap().expect("actual child ray");assert_eq!(p.key.y,-2);
 if mode=="pending"{d.inject_store("pending-fsynced",true)}else if mode=="published"{d.inject_store("update-published",true)}else{assert_eq!(mode,"save")}
 let rc=save(&mut d);assert_eq!(rc.revision,2);close(d);
}
#[test]fn actual_durable_cross_process_saved_and_crash_residue(){
 let r=reg();for mode in ["save","pending","published"]{
  let t=Tmp::new();let d=create(&t,&r,64,PAYLOAD);let old=fs::read(t.primary()).unwrap();close(d);
  let status=Command::new(std::env::current_exe().unwrap()).args(["--exact","verify::child_durable_process","--test-threads=1"]).env("SWD2_SYNTHETIC_CHILD_PATH",&t.0).env("SWD2_SYNTHETIC_CHILD_MODE",mode).output().unwrap();
  if mode=="save"{assert!(status.status.success(),"child failed {:?}",status)}else{assert_eq!(status.status.code(),Some(93),"cut process {:?}",status)}
  let next=fs::read(t.primary()).unwrap();
  if mode=="pending"{
   assert_eq!(next,old);let p=t.primary().with_file_name(".world.swd2.pending");assert!(p.is_file());
   assert!(matches!(Durable::open(t.fd(),&r,C,FEET,PAYLOAD,generator::limits(64).unwrap(),SEED,WORLD),Err(Error::Store(store::Error::NotReady(store::Status::RecoveryRequired)))));
   assert_eq!(fs::read(t.primary()).unwrap(),old);
  }else{assert_ne!(next,old);let d=open(&t,&r,64,PAYLOAD,C,FEET);assert_eq!((d.info().live,d.info().saved,d.info().entries),(2,2,1));d.verify_resident().unwrap();assert_eq!(fs::read(t.primary()).unwrap(),next);close(d);}
 }
 println!("PASS 3 actual subprocess durable SWD2 ray saves/cuts: clean save, pending-fsynced no fallback, published explicit Ready open re-sync; independent process");
}
#[test]fn actual_owner_refusal_drops_prepared_growth_and_failed_stage_atomic(){
 let t=Tmp::new();let r=reg();let mut d=create(&t,&r,32,PAYLOAD);
 aim(&mut d,0.,-1.50);d.look(-f32::MIN_POSITIVE,0.).unwrap();
 let old=snap(&d);let cap=d.game().delta().unwrap().backing();
 d.force_owner_refusal_test_only();assert!(ray(&mut d,1).is_err());assert_eq!(snap(&d),old);assert_eq!(d.game().delta().unwrap().backing(),cap);
 let receipt=ray(&mut d,1).unwrap().expect("actual retry after exact owner current mismatch");assert_eq!(receipt.key.y,-2);assert_eq!(d.game().pose().map(f32::to_bits),old.pose);save(&mut d);
 let old=snap(&d);let far=Center{x:800,layer:62,z:-800};let tok=d.begin_teleport(d.info().scene_revision,far,spawn(far)).unwrap();assert!(d.stage_next(tok).unwrap());
 assert!(d.corrupt_stage_test_only(tok).is_err());assert!(d.commit(tok).is_err());assert!(ray(&mut d,1).is_err());assert!(d.save(d.info().live,d.info().prior_digest).is_err());
 // Staged incoming actual owner payloads never exposed as committed, and
 // failed CRC/budget/read-only movement leaves old pose and stamps exact.
 assert_eq!(snap(&d),old);d.cancel(tok).unwrap();assert_eq!(snap(&d),old);assert!(d.stage_next(tok).is_err());
 move_to(&mut d,far,spawn(far));move_to(&mut d,C,FEET);let v=d.game().view(Key{x:receipt.key.x,y:receipt.key.y,z:receipt.key.z}).unwrap();assert_eq!(v.cells[receipt.key.cell as usize],r.parse_line(crate::adapter::ORIGINAL[receipt.after as usize]).unwrap().raw());
 close(d);println!("PASS exact actual owner-current rejection after prepared growth abort, tiny-negative yaw unchanged, corrupt staged MCC1/pending edit/save refusal and retry");
}
#[test]fn actual_post_save_partial_ack_and_exact_old_reconcile(){
 let t=Tmp::new();let r=reg();let mut d=create(&t,&r,32,PAYLOAD);
 aim(&mut d,0.,-1.50);let a=ray(&mut d,1).unwrap().unwrap();d.teleport_current(d.info().scene_revision,[12.2,17.001,12.2]).unwrap();
 let b=ray(&mut d,1).unwrap().unwrap();assert_ne!(a.stamp.key,b.stamp.key);let orig=fs::read(t.primary()).unwrap();let i=d.info();
 d.fail_ack_test_only(1);assert!(d.save(i.live,i.prior_digest).is_err());
 let partial=d.info();assert_eq!(partial.blocked,Some(durable::Block::Ack));assert_eq!(partial.saved,1);
 assert_eq!(d.game().frame().keys().filter(|&k|d.game().entry(k).unwrap().dirty).count(),1);
 assert_ne!(fs::read(t.primary()).unwrap(),orig);let published=fs::read(t.primary()).unwrap();assert!(d.can_close().is_err()&&ray(&mut d,1).is_err());
 assert_eq!(d.reconcile(partial.live,partial.operation).unwrap(),Reconcile::CandidateCommitted);assert_eq!(d.info().saved,partial.live);assert_eq!(fs::read(t.primary()).unwrap(),published);
 assert!(d.game().frame().keys().all(|k|!d.game().entry(k).unwrap().dirty));
 // Cause actual prepublication directory guard error before any pending
 // stage; restore exact private mode and explicitly reconcile old Ready.
 assert!(d.edit_cell_test_only([10,15,12],0).unwrap());let dir=t.primary().parent().unwrap().to_owned();
 fs::set_permissions(&dir,fs::Permissions::from_mode(0o755)).unwrap();
 let i=d.info();assert!(d.save(i.live,i.prior_digest).is_err());assert_eq!(fs::read(t.primary()).unwrap(),published);
 fs::set_permissions(&dir,fs::Permissions::from_mode(0o700)).unwrap();let i=d.info();
 assert_eq!(d.reconcile(i.live,i.operation).unwrap(),Reconcile::OldAuthoritative{dirty:true});assert_eq!(d.info().saved,partial.live);assert_eq!(fs::read(t.primary()).unwrap(),published);
 let i=d.info();assert!(d.save(i.live,i.prior_digest).unwrap().changed);close(d);
 println!("PASS actual full-byte CAS publication then injected partial stamped ack leaves global dirty blocked, explicit candidate re-sync/remaining ack; actual prepublication guard failure then exact old re-sync retains dirty until separate save");
}
