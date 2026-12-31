#![allow(dead_code)]
#[path="codec.rs"]mod codec;
use codec::*;
use codec::registry::Registry;
fn reg(n:usize)->Registry{let s:Vec<_>=(0..n).map(|i|format!("test:block_{i:04}")).collect();Registry::new(&s.iter().map(String::as_str).collect::<Vec<_>>()).unwrap()}
fn repair(b:&mut [u8]){let e=b.len()-4;let c=codec::crc32(&b[..e]);b[e..].copy_from_slice(&c.to_le_bytes())}
fn round(r:&Registry,c:&[u16;CELLS],w:u8,n:usize){
 let o=[-30_000_000,0,30_000_000];let a=ColdSection::encode(r,r.fingerprint(),o,c).unwrap();
 assert_eq!(a.width(),w);assert_eq!(a.palette_count(),n);assert_eq!(a.origin(),o);
 assert_eq!(a.backing_bytes(),HEADER+2*n+CELLS*w as usize/8+4);
 let b=ColdSection::parse(r,a.bytes()).unwrap();assert_eq!(b.bytes(),a.bytes());assert_eq!(a.repeated_byte(),b.repeated_byte());
 for p in [DecodePath::Scalar,DecodePath::Table,DecodePath::Adaptive]{
  let mut out=[u16::MAX;CELLS];b.decode_into(r,&mut out,p).unwrap();assert_eq!(&out,c);
 }
 assert_eq!(ColdSection::encode(r,r.fingerprint(),o,c).unwrap().bytes(),b.bytes());
}
#[test]fn all_widths_and_exact_dense_boundary(){
 let r=reg(4096);
 for (n,w,p) in [(1,0,1),(2,1,2),(3,2,3),(4,2,4),(5,4,5),(16,4,16),(17,8,17),(255,8,255),(256,8,256),(257,16,0),(4096,16,0)]{
  let mut c=[0;CELLS];for (i,v) in c.iter_mut().enumerate(){*v=256+((i*313)%n)as u16;}
  round(&r,&c,w,p);
 }
}
#[test]fn sparse_dominant_nonzero_and_exact_thresholds(){
 let r=reg(4096);
 for n in [2,3,5,17,256]{
  for dominant in [0,n-1]{
   let mut c=[256+dominant as u16;CELLS];for (i,j) in (0..n).enumerate(){c[(i*73)%CELLS]=256+j as u16}
   let w=match n{2=>1,3=>2,5=>4,_=>8};
   round(&r,&c,w,n);
   let b=ColdSection::encode(&r,r.fingerprint(),[0;3],&c).unwrap();
   if n<256{assert!(b.repeated_byte().is_some());}
  }
 }
 // Exact 7/8 repeated-byte AND full-word boundary, not simply cell count.
 for (w,n) in [(1,2),(2,4),(4,16),(8,256)]{
  let lanes=8/w as usize;let total=CELLS/lanes;
  for non in [total/8,total/8+1]{let mut c=[0;CELLS];for i in 0..non*lanes{c[i]=256+(i%(n-1))as u16}
   // Dominant code0 plus n-1 nonzero codes gives exact width.
   let b=ColdSection::encode(&r,r.fingerprint(),[0;3],&c).unwrap();
   assert_eq!(b.width(),w);assert_eq!(b.repeated_byte().is_some(),non==total/8);
   let mut out=[0;CELLS];b.decode_into(&r,&mut out,DecodePath::Adaptive).unwrap();assert_eq!(out,c);
  }
 }
}
#[test]fn random_2048_full_sections_and_reordered_registry(){
 let r=reg(512);let mut seed=0x1234_5678u32;
 for i in 0..2048{let n=[1,2,3,4,5,16,17,64,255,256,257,512][i%12];
  let mut c=[0;CELLS];for j in 0..n{c[j]=256+j as u16}
  for x in &mut c[n..]{seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;*x=256+(seed as usize%n)as u16}
  let w=match n{1=>0,2=>1,3..=4=>2,5..=16=>4,17..=256=>8,_=>16};
  round(&r,&c,w,if w==16{0}else{n});
 }
}
#[test]fn all_raw_codes_and_identity_before_output_mutation(){
 let r=reg(4096);let foreign=reg(0);
 for raw in u16::MIN..=u16::MAX{
   let c=[raw;CELLS];let a=ColdSection::encode(&r,r.fingerprint(),[0;3],&c);
   assert_eq!(a.is_ok(),r.from_raw(raw).is_some());
 }
 let c=[256;CELLS];let a=ColdSection::encode(&r,r.fingerprint(),[0;3],&c).unwrap();
 assert_eq!(ColdSection::encode(&foreign,r.fingerprint(),[0;3],&c).err(),Some(Error::RegistryMismatch));
 assert_eq!(ColdSection::parse(&foreign,a.bytes()).err(),Some(Error::RegistryMismatch));
 let mut out=[77;CELLS];assert_eq!(a.decode_into(&foreign,&mut out,DecodePath::Adaptive),Err(Error::RegistryMismatch));assert_eq!(out,[77;CELLS]);
 for o in [[1,0,0],[i32::MAX,0,0],[-30_000_016,0,0]]{assert_eq!(ColdSection::encode(&r,r.fingerprint(),o,&c).err(),Some(Error::Origin));}
}
#[test]fn malformed_crc_repaired_strict_width_and_palette(){
 let r=reg(512);let c=std::array::from_fn(|i|256+(i%3)as u16);
 let a=ColdSection::encode(&r,r.fingerprint(),[0;3],&c).unwrap();let bytes=a.bytes();
 for (off,e) in [(0,Error::Header),(4,Error::Header),(5,Error::Header),(6,Error::NonCanonical),(7,Error::Header),(8,Error::RegistryMismatch),(40,Error::Origin),(52,Error::NonCanonical),(54,Error::Header)]{
  let mut b=bytes.to_vec();b[off]^=1;repair(&mut b);
  assert_eq!(ColdSection::parse(&r,&b).err(),Some(e),"off={off}");
 }
 let mut b=bytes.to_vec();b[HEADER]^=1;assert_eq!(ColdSection::parse(&r,&b).err(),Some(Error::Checksum));
 for raw in [115u16,255,65535]{let mut b=bytes.to_vec();b[HEADER..HEADER+2].copy_from_slice(&raw.to_le_bytes());repair(&mut b);assert_eq!(ColdSection::parse(&r,&b).err(),Some(Error::UnknownCode));}
 let mut b=bytes.to_vec();b[HEADER..HEADER+2].copy_from_slice(&257u16.to_le_bytes());repair(&mut b);assert_eq!(ColdSection::parse(&r,&b).err(),Some(Error::Palette));
 let mut b=bytes.to_vec();b[HEADER+6]=0xff;repair(&mut b);assert_eq!(ColdSection::parse(&r,&b).err(),Some(Error::Index));
 let mut b=bytes.to_vec();let e=b.len()-4;b[HEADER+6..e].fill(0);repair(&mut b);assert_eq!(ColdSection::parse(&r,&b).err(),Some(Error::NonCanonical));
 let mut b=bytes.to_vec();b.push(0);assert_eq!(ColdSection::parse(&r,&b).err(),Some(Error::Length));
 let dense=std::array::from_fn(|i|256+(i%257)as u16);let a=ColdSection::encode(&r,r.fingerprint(),[0;3],&dense).unwrap();
 let mut b=a.bytes().to_vec();let end=b.len()-4;for p in b[HEADER..end].chunks_exact_mut(2){p.copy_from_slice(&0u16.to_le_bytes())}repair(&mut b);assert_eq!(ColdSection::parse(&r,&b).err(),Some(Error::NonCanonical));
 b[HEADER..HEADER+2].copy_from_slice(&115u16.to_le_bytes());repair(&mut b);assert_eq!(ColdSection::parse(&r,&b).err(),Some(Error::UnknownCode));
}
#[test]fn registry_section_bridge_and_crc_oracle(){
 let r=reg(1);let line="test:block_0000";let lines=vec![line;CELLS];
 let s=codec::registry::Section::from_lines([-16,32,0],&r,&lines).unwrap();
 let b=ColdSection::from_section(&r,&s).unwrap();assert_eq!(b.origin(),s.origin());
 let mut out=[0;CELLS];b.decode_into(&r,&mut out,DecodePath::Adaptive).unwrap();assert_eq!(out,[256;CELLS]);
 assert_eq!(ColdSection::from_section(&reg(0),&s).err(),Some(Error::RegistryMismatch));
 assert_eq!(codec::crc32(b"123456789"),0xcbf43926);
 assert_eq!(codec::crc32(b.bytes()),codec::registry::crc32(b.bytes()));
}
