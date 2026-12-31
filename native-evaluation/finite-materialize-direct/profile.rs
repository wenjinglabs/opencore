// SPDX-License-Identifier: Apache-2.0
//! Actual selected F256 facade + durable store causal materialization probe.
//! Synthetic authored removal histories, actual fixed recipe & ray placement;
//! not user world/Java mods or actual rendered frame/phone latency.
use crate::{owner::{Registry,Key,Frame,Shape,HOT_CELLS,HOT_BYTES,WIRE_BYTES,BudgetLimits},original::Center,delta::{self,Delta,Identity},generator,facade::{self,Durable},pair::{self,Policy},crafting::{Inventory,Stack},counter,pair_filesdir};
use std::{sync::atomic::{AtomicBool,AtomicU64,AtomicUsize,Ordering::Relaxed},fs::{self,File,DirBuilder},os::unix::fs::{DirBuilderExt,PermissionsExt},path::PathBuf,time::Instant,hint::black_box};
const WORLD:[u8;16]=*b"material-probe01";const SEED:i32=41;const C:Center=Center{x:-1,layer:-2,z:-1};const FEET:[f32;3]=[8.2,16.001,12.2];
const L:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
static ON:AtomicBool=AtomicBool::new(false);static CALLS:AtomicUsize=AtomicUsize::new(0);static E:AtomicUsize=AtomicUsize::new(0);static T:AtomicU64=AtomicU64::new(0);
pub struct Trace{start:u64,count:usize,active:bool}
impl Drop for Trace{fn drop(&mut self){if self.active{T.fetch_add(cpu()-self.start,Relaxed);CALLS.fetch_add(1,Relaxed);E.fetch_add(self.count,Relaxed);}}}
pub fn enter(d:&Delta,k:Key)->Trace{
 if !ON.load(Relaxed){return Trace{start:0,count:0,active:false}}
 let lo=delta::Key{x:k.x,y:k.y,z:k.z,cell:0};let es=d.entries();let i=es.partition_point(|e|e.key<lo);
 let n=es[i..].iter().take_while(|e|(e.key.x,e.key.y,e.key.z)==(k.x,k.y,k.z)).count();
 Trace{start:cpu(),count:n,active:true}
}
struct M{cpu:u64,wall:u128,calls:usize,overlay:usize,mat_cpu:u64,mem:counter::M}
fn measure<T0>(f:impl FnOnce()->T0)->(T0,M){
 CALLS.store(0,Relaxed);E.store(0,Relaxed);T.store(0,Relaxed);ON.store(true,Relaxed);
 let clock=cpu();let wall=Instant::now();let (v,mem)=counter::measure(f);let elapsed=cpu()-clock;let wall=wall.elapsed().as_nanos();
 ON.store(false,Relaxed);
 (v,M{cpu:elapsed,wall,calls:CALLS.load(Relaxed),overlay:E.load(Relaxed),mat_cpu:T.load(Relaxed),mem})
}
static NEXT:AtomicUsize=AtomicUsize::new(1);
struct Temp(PathBuf);
impl Temp{
 fn new()->Self{let base=std::env::var_os("MATERIAL_ROOT").map_or_else(std::env::temp_dir,PathBuf::from);
 let p=base.join(format!("material-f256-{}-{}",std::process::id(),NEXT.fetch_add(1,Relaxed)));DirBuilder::new().mode(0o771).create(&p).unwrap();fs::set_permissions(&p,fs::Permissions::from_mode(0o771)).unwrap();Self(p)}
 fn fd(&self)->File{File::open(&self.0).unwrap()}
 fn primary(&self)->PathBuf{self.0.join("opencore-nwp-private-v2-3d/native-inventory-world-pair-v2-3d/world.nwp2")}
}
impl Drop for Temp{fn drop(&mut self){fs::remove_dir_all(&self.0).unwrap()}}
fn registry()->Registry{let mut a=crate::adapter::ORIGINAL.to_vec();a.push(crate::materials::UNSUPPORTED);Registry::new(&a).unwrap()}
fn stock(p:&crate::manifest::Pack)->Inventory{let mut a=[None;8];a[0]=Some(Stack{item:p.item_by_name("native_demo:slate_chunk").unwrap(),count:8});Inventory::from_slots(p,&a).unwrap()}
fn limits()->delta::Limits{generator::limits(delta::MAX_ENTRIES).unwrap()}
fn id(r:&Registry)->Identity{generator::identity(r,SEED,WORLD).unwrap()}
fn frame()->Frame{Frame::new(Shape::new(1,2).unwrap(),C.x,C.z,C.layer).unwrap()}
fn delta(r:&Registry,kind:&str)->Delta{
 let id=id(r);let mut d=Delta::new(id,limits()).unwrap();
 let add=|d:&mut Delta,k:delta::Key|{let v=generator::base(id,k);if v!=0{assert!(d.edit(d.revision(),k,v,0,&generator::base).unwrap())}};
 match kind{
 "empty"=>{},
 "sparse"=>{for x in [-1,0]{for z in [-1,0]{for i in (0..HOT_CELLS).step_by(97){if d.entries().len()>=96{break}add(&mut d,delta::Key{x,y:-2,z,cell:i as u16})}}}},
 "dense"=>{for i in 0..HOT_CELLS{add(&mut d,delta::Key{x:0,y:-2,z:0,cell:i as u16})}},
 "remote"=>{let mut i=0;while d.entries().len()<delta::MAX_ENTRIES-1{
 let k=delta::Key{x:99,y:-64+(i/HOT_CELLS)as i32,z:-99,cell:(i%HOT_CELLS)as u16};i+=1;add(&mut d,k)}},
 _=>panic!("unknown fixture")}
 d
}
fn pair_bytes(r:&Registry,p:&crate::manifest::Pack,d:&Delta)->Vec<u8>{pair::encode(p,&Policy::new(p,r).unwrap(),d.revision(),d,&stock(p)).unwrap().0}
fn seed(t:&Temp,r:&Registry,p:&crate::manifest::Pack,d:&Delta)->Vec<u8>{
 let old=pair_bytes(r,p,&Delta::new(id(r),limits()).unwrap());let next=pair_bytes(r,p,d);
 let mut s=pair_filesdir::open_app_files_dir(t.fd(),p,r,SEED,WORLD,limits()).unwrap();s.create(&old).unwrap();if next!=old{s.update(&old,&next).unwrap();}
 assert_eq!(s.load().unwrap().bytes,next);next
}
fn open<'a>(t:&Temp,r:&'a Registry)->Durable<'a>{Durable::open(t.fd(),r,C,FEET,L,limits(),SEED,WORLD).unwrap()}
fn close(d:Durable<'_>){assert!(d.close().is_ok())}
fn hash(b:&[u8])->String{crate::pair_durable::sha(b).iter().map(|x|format!("{x:02x}")).collect()}
fn digest(s:&crate::original::OriginalSession<'_>)->u64{
 let mut h=0x123456789abcdef0u64;
 for k in s.frame().keys(){let v=s.view(k).unwrap();for &w in v.cells{h=(h.rotate_left(11)^u64::from(w)).wrapping_mul(0x9e3779b185ebca87);}}
 for x in s.pose(){h=h.rotate_left(11)^u64::from(x.to_bits())}h
}
fn emit(kind:&str,mode:&str,i:usize,n:usize,m:M,wire:usize,sha:&str){
 println!("{kind},{mode},{i},{n},{},{},{},{},{},{},{},{},{},{wire},{sha}",m.cpu,m.wall,m.calls,m.overlay,m.mat_cpu,m.calls*HOT_CELLS,m.mem.n,m.mem.requested,m.mem.peak-m.mem.start);
}
fn direct(r:&Registry,d:&Delta,kind:&str,sample:usize){
 let ids:[u16;8]=std::array::from_fn(|i|r.parse_line(crate::adapter::ORIGINAL[i]).unwrap().raw());
 let mut out=[0u16;HOT_CELLS];let f=frame();let mut h=0u64;
 let (_,m)=measure(||for _ in 0..32{for k in f.keys(){generator::materialized(black_box(d),k,&ids,&mut out).unwrap();h=h.rotate_left(13)^u64::from(black_box(out[123]));black_box(&out);}});
 // Independent complete generic baseline materializer + exact mapped raw IDs.
 black_box(h);let mut proof=0xcbf29ce484222325u64;
 for k in f.keys(){generator::materialized(d,k,&ids,&mut out).unwrap();let base=d.materialize(k.x,k.y,k.z,&generator::base).unwrap();for i in 0..HOT_CELLS{assert_eq!(out[i],ids[base[i]as usize]);proof=(proof^u64::from(out[i])).wrapping_mul(0x100000001b3);}}
 emit(kind,"direct-32x18",sample,d.entries().len(),m,0,&format!("{proof:016x}"));
}
fn operations(r:&Registry,p:&crate::manifest::Pack,d:&Delta,kind:&str,sample:usize,mode:&str){
 let t=Temp::new();let initial=seed(&t,r,p,d);let count=d.entries().len();
 if mode=="open"{
  let(q,m)=measure(||open(&t,r));let info=q.info();assert_eq!(info.entries,count);q.game().verify_edit_resident().unwrap();
  assert_eq!(fs::read(t.primary()).unwrap(),initial);let h=hash(&initial);emit(kind,mode,sample,count,m,initial.len(),&h);close(q);return
 }
 let mut q=open(&t,r);
 if mode=="save-edit"{
  let i=q.info();let craft=q.apply(i.scene_revision,i.live,3).unwrap();assert!(matches!(craft,facade::Action::Craft{output:1,consumed:2}));
  q.look(-std::f32::consts::FRAC_PI_2,q.game().pose()[4]+0.9).unwrap();let i=q.info();let place=q.apply(i.scene_revision,i.live,2).unwrap();assert!(matches!(place,facade::Action::Ray(x)if (x.before,x.after)==(0,7)));
  assert_eq!(q.stock().unwrap().slate,6);assert_eq!(q.stock().unwrap().amber,0);
 }
 if mode=="shift"{
  let c=Center{x:C.x+1,layer:C.layer,z:C.z};let i=q.info();let (_,m)=measure(||{let t=q.begin_teleport(i.scene_revision,c,[19.2,14.001,12.]).unwrap();let mut n=0;while q.stage_next(t).unwrap(){n+=1}assert_eq!(n,6);q.commit(t).unwrap()});
  q.game().verify_edit_resident().unwrap();let h=format!("{:016x}",digest(q.game()));assert_eq!(fs::read(t.primary()).unwrap(),initial);emit(kind,mode,sample,count,m,initial.len(),&h);close(q);return
 }
 if mode=="verify"{let(_,m)=measure(||q.game().verify_edit_resident().unwrap());emit(kind,mode,sample,count,m,initial.len(),&format!("{:016x}",digest(q.game())));close(q);return;}
 let i=q.info();let (save,m)=measure(||q.save(i.live,i.prior_digest).unwrap());let after=q.info();let actual=fs::read(t.primary()).unwrap();
 assert_eq!(after.live,after.saved);assert!(!q.game().frame().keys().any(|k|q.game().entry(k).unwrap().dirty));
 assert_eq!(after.prior_digest,crate::pair_durable::sha(&actual));
 let parsed=pair::decode(p,&Policy::new(p,r).unwrap(),id(r),limits(),&actual).unwrap();
 assert_eq!(parsed.info.generation,after.live);assert_eq!(parsed.info.delta_revision,after.delta_revision);assert_eq!(parsed.info.entries,after.entries);
 assert_eq!(parsed.inventory.total(p,p.item_by_name("native_demo:slate_chunk").unwrap()).unwrap(),if mode=="save-edit"{6}else{8});
 assert_eq!(save.changed,mode=="save-edit");assert_eq!(actual==initial,mode=="save-noop");q.game().verify_edit_resident().unwrap();
 emit(kind,mode,sample,count,m,actual.len(),&hash(&actual));close(q)
}
pub fn run(){
 let a:Vec<_>=std::env::args().collect();let r=registry();let p=facade::pack().unwrap();
 println!("kind,mode,sample,entries,cpu_ns,wall_ns,material_calls,overlay_entries,material_cpu_ns,material_cells,alloc_requests,cumulative_requested,incremental_peak,wire_bytes,digest");
 if a.len()==1{
  for kind in ["empty","sparse","dense","remote"]{let d=delta(&r,kind);direct(&r,&d,kind,0);for mode in ["open","verify","shift","save-noop","save-edit"]{operations(&r,p,&d,kind,0,mode)}}
 }else{
  assert_eq!(a.len(),4);let kind=&a[1];let mode=&a[2];let reps=a[3].parse::<usize>().unwrap();assert!((1..=16).contains(&reps));let d=delta(&r,kind);
  for i in 0..reps{if mode=="direct"{direct(&r,&d,kind,i)}else{operations(&r,p,&d,kind,i,mode)}}
 }
}
