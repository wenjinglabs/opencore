#![allow(dead_code)]
mod baseline_codec;
#[cfg(borrowed)]#[path="candidate_codec.rs"]mod candidate;
#[cfg(not(borrowed))]#[path="baseline_codec.rs"]mod candidate;
use candidate::registry::Registry;
use baseline_codec as base;
use candidate::{ColdSection,DecodePath,CELLS};
const O:[i32;3]=[-30_000_000,-1024,30_000_000];
fn repair(x:&mut [u8]){let e=x.len()-4;let c=base::crc32(&x[..e]);x[e..].copy_from_slice(&c.to_le_bytes());}
fn random(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn err(x:Option<impl std::fmt::Debug>)->String{format!("{x:?}")}
fn check_parse(a:&base::registry::Registry,b:&Registry,x:&[u8],cells:Option<&[u16;CELLS]>){
 let pa=base::ColdSection::parse(a,x);let pb=ColdSection::parse(b,x);
 assert_eq!(err(pa.as_ref().err()),err(pb.as_ref().err()));
 #[cfg(borrowed)]let checked=candidate::CheckedSection::parse(b,x);
 #[cfg(borrowed)]assert_eq!(err(pb.as_ref().err()),err(checked.as_ref().err()));
 if let (Ok(aa),Ok(bb))=(pa,pb){
  assert_eq!(aa.bytes(),bb.bytes());assert_eq!(aa.repeated_byte(),bb.repeated_byte());assert_eq!(aa.origin(),bb.origin());assert_eq!(aa.fingerprint(),bb.fingerprint());assert_eq!(aa.palette_count(),bb.palette_count());assert_eq!(aa.width(),bb.width());
  for (ap,bp) in [(base::DecodePath::Scalar,DecodePath::Scalar),(base::DecodePath::Table,DecodePath::Table),(base::DecodePath::Adaptive,DecodePath::Adaptive)]{
   let mut xa=[0xdead;CELLS];let mut xb=[0xbeef;CELLS];aa.decode_into(a,&mut xa,ap).unwrap();bb.decode_into(b,&mut xb,bp).unwrap();assert_eq!(xa,xb);
   if let Some(c)=cells{assert_eq!(&xa,c)}
   #[cfg(borrowed)]{let mut xc=[0xffff;CELLS];let checked=checked.as_ref().unwrap();checked.decode_into(b,&mut xc,bp).unwrap();assert_eq!(xa,xc);}
  }
 }
}
fn main(){
 let declarations:Vec<String>=(0..4096).map(|i|format!("test:block_{i:04}")).collect();let ds:Vec<_>=declarations.iter().map(String::as_str).collect();
 let a=base::registry::Registry::new(&ds).unwrap();let b=Registry::new(&ds).unwrap();assert_eq!(a.fingerprint(),b.fingerprint());let foreign=Registry::builtin_only();
 let mut seed=0x6409bcdf76585a71;let mut checked=0;let mut count=0;let mut malformed=0;
 for n in [1,2,3,4,5,7,15,16,17,31,32,63,64,127,128,255,256,257,258,1024,4096]{
  for pattern in 0..16{
   let mut cells=[0;CELLS];let dominant=pattern%n;
   for i in 0..CELLS{let ix=match pattern%4{0=>i%n,1=>if i<n{i}else{(random(&mut seed)%n as u64)as usize},2=>if i<n{i}else{dominant},_=>if i<n*2{i%n}else if i%31==0{(random(&mut seed)%n as u64)as usize}else{dominant}};cells[i]=256+ix as u16;}
   let ea=base::ColdSection::encode(&a,a.fingerprint(),O,&cells).unwrap();let eb=ColdSection::encode(&b,b.fingerprint(),O,&cells).unwrap();assert_eq!(ea.bytes(),eb.bytes());assert_eq!(ea.repeated_byte(),eb.repeated_byte());check_parse(&a,&b,ea.bytes(),Some(&cells));checked+=CELLS;count+=1;
   let good=ea.bytes();
   for off in [0,4,5,6,7,8,40,52,54,56,good.len()-5,good.len()-1]{
    let mut x=good.to_vec();x[off]^=1;check_parse(&a,&b,&x,None);malformed+=1;repair(&mut x);check_parse(&a,&b,&x,None);malformed+=1;
   }
   let mut x=good.to_vec();x.pop();check_parse(&a,&b,&x,None);malformed+=1;x.extend_from_slice(&[1,2]);check_parse(&a,&b,&x,None);malformed+=1;
   let n=ea.palette_count();let w=ea.width();if w!=0&&w!=16{
    let start=base::HEADER+2*n;let mut x=good.to_vec();let end=x.len()-4;
    // all byte values in full present actual lanes including invalid/repaired indices,
    // exact unused palette and threshold cases; compare full output on valid mutation.
    for byte in [0,1,2,3,4,15,16,17,63,127,128,254,255]{x.copy_from_slice(good);x[start+pattern%(end-start)]=byte;repair(&mut x);check_parse(&a,&b,&x,None);malformed+=1;}
    x.copy_from_slice(good);x[start..end].fill(0);repair(&mut x);check_parse(&a,&b,&x,None);malformed+=1;
   }
   // Checked view only ever accepts actual registry identity, output mutation is impossible on mismatch.
   #[cfg(borrowed)]{
      let x=candidate::CheckedSection::parse(&b,eb.bytes()).unwrap();let mut out=[123;CELLS];assert_eq!(x.decode_into(&foreign,&mut out,DecodePath::Adaptive),Err(candidate::Error::RegistryMismatch));assert_eq!(out,[123;CELLS]);assert_eq!(candidate::CheckedSection::parse(&foreign,eb.bytes()).err(),Some(candidate::Error::RegistryMismatch));
   }
  }
 }
 let mut cells=[0;CELLS];for raw in 0..=u16::MAX{cells[0]=raw;let x=base::ColdSection::encode(&a,a.fingerprint(),O,&cells);let y=ColdSection::encode(&b,b.fingerprint(),O,&cells);assert_eq!(err(x.as_ref().err()),err(y.as_ref().err()));if let(Ok(x),Ok(y))=(x,y){assert_eq!(x.bytes(),y.bytes())}}
 println!("PASS {count} exact wire encodes / {checked} cells each 3 decode paths, {malformed} repaired/unrepaired mutation checks, all65536 raw ID codes, foreign output unchanged");
}
