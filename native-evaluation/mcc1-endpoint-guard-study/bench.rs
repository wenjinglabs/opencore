#![allow(dead_code)]
include!("modules.rs");mod alloc;
use std::{ffi::c_long,time::Instant,hint::black_box,io::{self,BufRead,Write}};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
#[inline]fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
#[derive(Debug,Default)]struct Sample{cpu:u64,wall:u128,digest:u64,units:usize,allocs:u64,reallocs:u64,cumulative:u64,peak:usize,live:usize,baseline:usize}
impl Sample{
 fn finish(&mut self,t:u64,w:Instant,base:usize,units:usize){self.cpu+=cpu()-t;self.wall+=w.elapsed().as_nanos();let a=alloc::read();self.allocs+=a.allocs;self.reallocs+=a.reallocs;self.cumulative+=a.cumulative;self.peak=self.peak.max(a.peak);self.live=self.live.max(a.live);self.baseline=self.baseline.max(base);self.units+=units;}
 fn output(&self){println!("{},{},{},{:016x},{},{},{},{},{},{}",self.cpu,self.wall,self.units,self.digest,self.allocs,self.reallocs,self.cumulative,self.peak,self.live,self.baseline);}
}
fn sample_scene(r:&Registry,name:&str,work:&str,reps:usize)->Sample{
 let (case,p)=if name=="ui_exact"{(CASES[0],[19.2,14.001,28.])}else{let c=*CASES.iter().find(|c|c.name==name).unwrap();(c,spawn(c.center))};let mut out=Sample::default();
 for _ in 0..reps{
  alloc::start();
  if work=="open"{
   let t=cpu();let w=Instant::now();let s=original::OriginalSession::new(black_box(r),black_box(case.seed),center(case.center),p,PAYLOAD).unwrap();black_box(&s);
   out.finish(t,w,0,18);out.digest=mix(out.digest,digest_session(&s));drop(s);
  }else{
   let mut s=original::OriginalSession::new(r,case.seed,center(case.center),p,PAYLOAD).unwrap();alloc::phase();let base=alloc::read().live;
   let t=cpu();let w=Instant::now();
   let tok=if work=="teleport_commit"{s.begin_teleport(center(case.target),spawn(case.target)).unwrap()}else{s.begin_shift(shift(case.shift)).unwrap()};
   let mut n=0;while s.stage_next(tok).unwrap(){n+=1;}
   if work=="shift_cancel"{s.cancel(tok).unwrap()}else{s.commit(tok).unwrap()}
   black_box(&s);out.finish(t,w,base,n);out.digest=mix(out.digest,digest_session(&s));drop(s);
  }
  alloc::stop();
 }
 out
}
fn sample_raw(r:&Registry,cells:&[u16;HOT_CELLS],work:&str,reps:usize)->Sample{
 let origin=[-30_000_000,-1024,30_000_000];let wire=ColdSection::encode(r,r.fingerprint(),origin,cells).unwrap();let mut out=Sample::default();let mut output=[0;HOT_CELLS];
 alloc::start();let t=cpu();let w=Instant::now();
 for _ in 0..reps{
  if work=="encode"{let x=ColdSection::encode(black_box(r),r.fingerprint(),origin,black_box(cells)).unwrap();black_box(x.bytes());}
  else{
   #[cfg(not(borrowed))]let x=ColdSection::parse(black_box(r),black_box(wire.bytes())).unwrap();
   #[cfg(borrowed)]let x=owner::codec::CheckedSection::parse(black_box(r),black_box(wire.bytes())).unwrap();
   x.decode_into(r,black_box(&mut output),DecodePath::Adaptive).unwrap();black_box(&output);
  }
 }
 out.finish(t,w,0,reps);alloc::stop();
 if work=="reopen"{assert_eq!(&output,cells)}out.digest=wire.bytes().iter().fold(digest_cells(cells),|h,&x|mix(h,u64::from(x)));out
}
fn raw_cases()->Vec<(String,[u16;HOT_CELLS])>{
 let mut s=0x1234babeu64;
 let mut cases:Vec<_>=[(1,false),(2,true),(3,false),(8,false),(8,true),(16,false),(64,false),(256,false),(257,false)].into_iter().map(|(n,sparse)|{
 let name=format!("p{n}_{}",if sparse{"sparse"}else{"mixed"});
 let c=std::array::from_fn(|i|{s^=s<<13;s^=s>>7;s^=s<<17;let x=if i<n{i}else if sparse&&i%37!=0{n-1}else{s as usize%n};256+x as u16});(name,c)
 }).collect();
 for (name,shape) in [("p8_blocks16",0),("p8_last_mismatch",1),("p8_alternate_blocks",2),("p256_blocks16",3),("p8_middle_mismatch",4)]{
   let cells=std::array::from_fn(|i|{let block=i/16;let lane=i%16;let x=match shape{0=>block%8,1=>if lane==15{(block+1)%8}else{block%8},2=>if block%2==0{block/2%8}else{(lane+block)%8},3=>block%256,_=>if lane==8{(block+1)%8}else{block%8}};256+x as u16});cases.push((name.to_string(),cells));
 }cases
}
fn main(){
 let d:Vec<_>=(0..512).map(|i|format!("test:block_{i:04}")).collect();let rawreg=Registry::new(&d.iter().map(String::as_str).collect::<Vec<_>>()).unwrap();let cases=raw_cases();let r=registry(true);let ui=registry(false);
 let input=io::stdin().lock();for line in input.lines(){let line=line.unwrap();let args:Vec<_>=line.split_whitespace().collect();if args.is_empty(){break}assert_eq!(args.len(),3);
 let reps=args[2].parse::<usize>().unwrap();assert!((1..=1024).contains(&reps));
 let a=if let Some((_,cells))=cases.iter().find(|(name,_)|name==args[0]){sample_raw(&rawreg,cells,args[1],reps)}else{sample_scene(if args[0]=="ui_exact"{&ui}else{&r},args[0],args[1],reps)};
 a.output();io::stdout().flush().unwrap();
 }
}
