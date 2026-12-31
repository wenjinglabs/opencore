// SPDX-License-Identifier: Apache-2.0
//! Actual guarded original SWD2/NWP2 store + durable owner benchmarking.
//! Synthetic authored far removal history (not simulated timings or player
//! gameplay history); selected resident scene is untouched until real ray.
use crate::{alloc,delta::{self,Delta,Identity,Limits},owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES,HOT_CELLS},manifest::{self,Pack},crafting::{Inventory,Stack},original::Center,pair::{self,Policy},pair_durable, pair_filesdir,filesdir, durable,generator};
use std::{fs::{self,File,DirBuilder},path::PathBuf,os::unix::fs::{DirBuilderExt,PermissionsExt},sync::atomic::{AtomicUsize,Ordering::Relaxed},time::Instant,hint::black_box};
const WORLD:[u8;16]=*b"wire-validate-v1";const SEED:i32=41;const CENTER:Center=Center{x:-1,layer:-2,z:-1};const FEET:[f32;3]=[8.2,16.001,12.2];
const BUDGET:BudgetLimits=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
const DEMO:&str=include_str!("native-mod-manifest/samples/native-demo.nmod");
static NEXT:AtomicUsize=AtomicUsize::new(1);
struct Temp(PathBuf);
impl Temp{
 fn new()->Self{
  let root=std::env::var_os("WIRE_BENCH_ROOT").map_or_else(std::env::temp_dir,PathBuf::from);
  let q=root.join(format!("wire-validate-{}-{}",std::process::id(),NEXT.fetch_add(1,Relaxed)));
  DirBuilder::new().mode(0o771).create(&q).unwrap();fs::set_permissions(&q,fs::Permissions::from_mode(0o771)).unwrap();Self(q)
 }
 fn fd(&self)->File{File::open(&self.0).unwrap()}
 fn primary(&self,paired:bool)->PathBuf{self.0.join(if paired{"opencore-nwp-private-v2-3d/native-inventory-world-pair-v2-3d/world.nwp2"}else{"opencore-swd-private-v2-3d/streaming-world-delta-v2-3d/world.swd2"})}
}
impl Drop for Temp{fn drop(&mut self){fs::remove_dir_all(&self.0).unwrap()}}
pub(crate) fn reg()->Registry{let mut a=crate::adapter::ORIGINAL.to_vec();a.push(crate::materials::UNSUPPORTED);Registry::new(&a).unwrap()}
pub(crate) fn pack()->Pack{manifest::assemble(&[DEMO]).unwrap()}
pub(crate) fn stock(p:&Pack)->Inventory{
 let mut slots=[None;8];slots[0]=Some(Stack{item:p.item_by_name("native_demo:slate_chunk").unwrap(),count:8});Inventory::from_slots(p,&slots).unwrap()
}
pub(crate) fn delta(id:Identity,l:Limits,n:usize)->Delta{
 let mut d=Delta::new(id,l).unwrap();let mut i=0;
 while d.entries().len()<n{
  let k=delta::Key{x:99,y:-64+(i/HOT_CELLS)as i32,z:-99,cell:(i%HOT_CELLS)as u16};i+=1;
  let v=generator::base(id,k);if v!=0{assert!(d.edit(d.revision(),k,v,0,&generator::base).unwrap());}
 }d
}
struct Fixture{initial:Vec<u8>,mid:Vec<u8>,latest:Vec<u8>,len:usize}
fn fixture(r:&Registry,p:&Pack,l:Limits,n:usize,pairing:bool)->Fixture{
 let id=generator::identity(r,SEED,WORLD).unwrap();let pol=Policy::new(p,r).unwrap();let inv=stock(p);
 let wire=|d:&Delta,advance:u64|if pairing{pair::encode(p,&pol,d.revision()+advance,d,&inv).unwrap().0}else{d.encode(&generator::base).unwrap()};
 let initial=wire(&Delta::new(id,l).unwrap(),0);let mid=wire(&delta(id,l,n.saturating_sub(1)),0);
 let latest=wire(&delta(id,l,n),0);
 Fixture{initial,mid,latest,len:n}
}
fn store<'a>(t:&Temp,r:&Registry,l:Limits)->crate::store::DeltaStore<fn(Identity,delta::Key)->u8>{
 filesdir::open_app_files_dir(t.fd(),generator::identity(r,SEED,WORLD).unwrap(),l,generator::base as fn(Identity,delta::Key)->u8).unwrap()
}
fn pstore<'a>(t:&Temp,r:&Registry,p:&'a Pack,l:Limits)->crate::pair_store::PairStore<'a>{
 pair_filesdir::open_app_files_dir(t.fd(),p,r,SEED,WORLD,l).unwrap()
}
fn seed(t:&Temp,r:&Registry,p:&Pack,l:Limits,f:&Fixture,paired:bool){
 if paired{let mut s=pstore(t,r,p,l);s.create(&f.initial).unwrap();if f.mid!=f.initial{s.update(&f.initial,&f.mid).unwrap();}
  if f.latest!=f.mid{s.update(&f.mid,&f.latest).unwrap();}assert_eq!(s.load().unwrap().bytes,f.latest);
 }else{let mut s=store(t,r,l);s.create(&f.initial).unwrap();if f.mid!=f.initial{s.update(&f.initial,&f.mid).unwrap();}
  if f.latest!=f.mid{s.update(&f.mid,&f.latest).unwrap();}assert_eq!(s.load().unwrap().bytes,f.latest);}
}
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn thread_ns()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.ns as u64}
#[derive(Clone,Copy)]struct M{cpu:u64,wall:u128,alloc:alloc::Stats}
fn measure<T>(exact:usize,op:impl FnOnce()->T)->(T,M){
 alloc::begin(exact);let wall=Instant::now();let cpu=thread_ns();
 let out=black_box(op());let cpu=thread_ns()-cpu;let wall=wall.elapsed().as_nanos();let alloc=alloc::end();(out,M{cpu,wall,alloc})
}
fn hash(bytes:&[u8])->String{pair_durable::sha(bytes).into_iter().map(|x|format!("{x:02x}")).collect()}
fn emit(kind:&str,mode:&str,n:usize,i:usize,m:M,bytes:&[u8],delta:u64,generation:u64,changed:bool,stock:u16){
 let a=m.alloc;
 println!("{kind},{mode},{n},{i},{},{},{},{},{},{},{},{},{},{delta},{generation},{},{stock},{}",m.cpu,m.wall,a.n,a.bytes,a.peak,a.large_n,a.large_bytes,a.exact_n,bytes.len(),u8::from(changed),hash(bytes));
}
fn pair_close(d:pair_durable::Durable<'_>){let i=d.info();assert!(d.close(i.finite.horizon,i.operation).is_ok())}
fn scene_close(d:durable::Durable<'_>){assert!(d.close().is_ok())}
pub fn run(){
 let a:Vec<String>=std::env::args().collect();assert_eq!(a.len(),5,"kind mode entries repetitions");
 let kind=&a[1];let mode=&a[2];let n=a[3].parse::<usize>().unwrap();let repeat=a[4].parse::<usize>().unwrap();assert!(repeat>0&&repeat<=32&&n<=delta::MAX_ENTRIES);
 assert!(matches!(kind.as_str(),"swd2"|"nwp2"));let paired=kind=="nwp2";let r=reg();let p=pack();let l=generator::limits(delta::MAX_ENTRIES).unwrap();let f=fixture(&r,&p,l,n,paired);let exact=n*size_of::<delta::Entry>();
 println!("kind,mode,entries,sample,cpu_ns,wall_ns,alloc_count,alloc_requested,peak_requested,large_count,large_requested,exact_delta_size_count,wire_bytes,delta_revision,generation,changed,slate,sha256");
 let t=Temp::new();seed(&t,&r,&p,l,&f,paired);
 if mode=="load"||mode=="status"{
  if paired{let s=pstore(&t,&r,&p,l);for i in 0..repeat{let (_,time)=measure(exact,||{if mode=="status"{assert_eq!(s.status().unwrap(),crate::pair_store::Status::Ready)}else{let read=s.load().unwrap();assert_eq!(read.bytes,f.latest);black_box(read);}});emit(kind,mode,n,i,time,&f.latest,(n+1)as u64,(n+1)as u64,false,8);}}
  else{let s=store(&t,&r,l);for i in 0..repeat{let (_,time)=measure(exact,||{if mode=="status"{assert_eq!(s.status().unwrap(),crate::store::Status::Ready)}else{let read=s.load().unwrap();assert_eq!(read.bytes,f.latest);black_box(read);}});emit(kind,mode,n,i,time,&f.latest,(n+1)as u64,(n+1)as u64,false,0);}}
  return
 }
 for i in 0..repeat{
  // Each measured edit sample starts equal. Seed+preplan and actual oracle
  // readbacks run outside the timer, but save itself retains all fsync/CAS/ACK.
  let fresh=(mode=="save-edit").then(Temp::new);let t=if let Some(ref fresh)=fresh{seed(fresh,&r,&p,l,&f,paired);fresh}else{&t};
  if paired{
   let open=||pair_durable::Durable::open(t.fd(),&p,&r,SEED,WORLD,CENTER,FEET,BUDGET,l).unwrap();
   if mode=="open"{let (d,m)=measure(exact,open);let h=d.horizon();let snap=d.snapshot(h).unwrap();assert_eq!(snap,f.latest);assert_eq!(h.generation,(n+1)as u64);assert_eq!(d.info().blocked,None);
    emit(kind,mode,n,i,m,&snap,h.delta_revision,h.generation,false,8);pair_close(d);continue;}
   let mut d=open();
   if mode=="save-edit"{
    assert!(n<delta::MAX_ENTRIES);
    // Actual fixed recipe + one accepted original placement. This exercises
    // both inventory and owner stamp rather than merely rewriting a blob.
    d.craft_named(d.horizon(),"native_demo:make_amber_tile").unwrap();
    d.look(d.horizon(),-std::f32::consts::FRAC_PI_2,d.game().pose()[4]+0.9).unwrap();
    let edit=d.place_ray(d.horizon(),p.item_by_name("native_demo:amber_tile").unwrap()).unwrap().expect("real ray").edit;assert_eq!((edit.before,edit.after),(0,7));
   }else{assert_eq!(mode,"save-noop")}
   let before=d.info();let expected=d.snapshot(d.horizon()).unwrap();let (c,m)=measure(exact,||d.save(before.finite.horizon,before.operation,before.prior_digest).unwrap());
   let after=d.info();let disk=fs::read(t.primary(true)).unwrap();assert_eq!(expected,disk);assert_eq!(c.digest,pair_durable::sha(&expected));assert_eq!(after.saved_generation,d.horizon().generation);assert_eq!(after.saved_delta,d.horizon().delta_revision);assert!(!after.finite.dirty);assert_eq!(after.blocked,None);
   assert_eq!(c.changed,mode=="save-edit");let slate=d.inventory().total(&p,p.item_by_name("native_demo:slate_chunk").unwrap()).unwrap();
   emit(kind,mode,n,i,m,&disk,c.delta_revision,c.generation,c.changed,slate);pair_close(d);
  }else{
   let open=||durable::Durable::open(t.fd(),&r,CENTER,FEET,BUDGET,l,SEED,WORLD).unwrap();
   if mode=="open"{let (d,m)=measure(exact,open);d.verify_resident().unwrap();let i0=d.info();assert_eq!(i0.live,(n+1)as u64);assert_eq!(i0.blocked,None);
    let snap=d.game().delta().unwrap().encode(&generator::base).unwrap();assert_eq!(snap,f.latest);
    emit(kind,mode,n,i,m,&snap,i0.live,i0.live,false,0);scene_close(d);continue;}
   let mut d=open();
   if mode=="save-edit"{assert!(n<delta::MAX_ENTRIES);let pose=d.game().pose();d.look(-pose[3],pose[4]+1.50).unwrap();let j=d.info();let edit=d.edit_ray(j.scene_revision,j.live,1).unwrap().expect("real remove");assert_eq!(edit.after,0);}else{assert_eq!(mode,"save-noop")}
   let before=d.info();let expected=d.game().delta().unwrap().encode(&generator::base).unwrap();let(c,m)=measure(exact,||d.save(before.live,before.prior_digest).unwrap());
   let after=d.info();let disk=fs::read(t.primary(false)).unwrap();assert_eq!(expected,disk);assert_eq!(c.digest,pair_durable::sha(&expected));assert_eq!(after.saved,after.live);assert_eq!(after.blocked,None);assert_eq!(c.changed,mode=="save-edit");d.verify_resident().unwrap();
   emit(kind,mode,n,i,m,&disk,c.revision,c.revision,c.changed,0);scene_close(d);
  }
 }
}
