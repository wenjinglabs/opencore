// SPDX-License-Identifier: Apache-2.0
#[path="registry.rs"]mod registry;
use registry::*;
fn crc(b:&[u8])->u32{
 let table:[u32;256]=std::array::from_fn(|i|{let mut s=i as u32;for _ in 0..8{s=if s&1!=0{(s>>1)^0xedb88320}else{s>>1}};s});
 !b.iter().fold(!0u32,|s,&v|(s>>8)^table[((s&255)as u8^v)as usize])
}
fn fix(b:&mut[u8]){let k=b.len()-4;let c=crc(&b[..k]);b[k..].copy_from_slice(&c.to_le_bytes());}
fn hx(a:[u8;32])->String{a.iter().map(|x|format!("{x:02x}")).collect()}
fn main(){
 let reg=Registry::builtin_only();assert_eq!(reg.len(),115);
 let mut ids=0u64;
 for raw in 0..=u16::MAX{
  let got=reg.from_raw(raw);assert_eq!(got.is_some(),raw<115);ids+=1;
  if let Some(id)=got{
   assert_eq!(id.raw(),raw);let s=reg.canonical(id).unwrap();
   assert_eq!(reg.parse_line(s),Ok(id));let mut fields:Vec<_>=s.split('\t').collect();fields[1..].reverse();
   assert_eq!(reg.parse_line(&fields.join("\t")),Ok(id));
   println!("B\t{raw}\t{s}");
  }
 }
 println!("F\tbuiltin\t{}",hx(reg.fingerprint()));
 let mut declared:Vec<String>=(0..4096).rev().map(|i|format!("example:variant/{i:04}\tzeta={}\talpha=mode-{}",i%7,i%19)).collect();
 // Exact maximum line length512 with bounded property token pieces.
 let mut longest="custom:".to_string();longest.push_str(&"a".repeat(505));assert_eq!(longest.len(),512);
 declared[0]=longest.clone();
 let raw:Vec<_>=declared.iter().map(String::as_str).collect();
 let ext=Registry::new(&raw).unwrap();assert_eq!(ext.len(),4211);
 let reverse:Vec<_>=raw.iter().rev().copied().collect();let ext2=Registry::new(&reverse).unwrap();assert_eq!(ext.fingerprint(),ext2.fingerprint());
 for raw in 0..=u16::MAX{
  let got=ext.from_raw(raw);assert_eq!(got.is_some(),raw<115||(256..4352).contains(&raw));ids+=1;
  if let Some(id)=got{let s=ext.canonical(id).unwrap();assert_eq!(ext.parse_line(s),Ok(id));assert_eq!(ext2.parse_line(s),Ok(id));if raw>=256{println!("E\t{raw}\t{s}");}}
 }
 println!("F\textended\t{}",hx(ext.fingerprint()));
 let mut too_many=raw.clone();too_many.push("custom:extralimit");assert!(matches!(Registry::new(&too_many),Err(Error::ManifestLimit)));
 let duplicate=["custom:a\tz=1\ta=2","custom:a\ta=2\tz=1"];assert!(matches!(Registry::new(&duplicate),Err(Error::Duplicate)));
 for text in ["minecraft:unknown","minecraft:water\tlevel=1","Custom:a","custom:","a:b:c","a:b\tx=1\tx=2","a:b\tx=1=2","a:b\tx=\n","a:b\tx=UP","a:b\tx=","a:b\t"]{
   assert!(Registry::new(&[text]).is_err(),"{text}");
 }
 longest.push('x');assert!(Registry::new(&[&longest]).is_err());
 let props=(0..17).map(|i|format!("\tp{i}=v")).collect::<String>();assert!(Registry::new(&[&format!("custom:a{props}")]).is_err());
 for text in ["minecraft:water\tlevel=8","minecraft:water\tlevel=00","minecraft:water","minecraft:redstone_wire\teast=up\tnorth=none\tpower=1\tsouth=none\twest=side","minecraft:redstone_wire\teast=side\tnorth=side\tpower=1\tsouth=side\twest=side","minecraft:redstone_lamp\tlit=1","minecraft:redstone_block\tpower=15","custom:unknown"]{assert!(ext.parse_line(text).is_err(),"{text}");}
 // Byte-independent legacy MCSR fixture includes exact all72 IDs.
 let mut old=b"MCSR\x01\x01\0\0".to_vec();for v in [-30_000_000_i32,0,30_000_000]{old.extend(v.to_le_bytes());}
 for i in 0..4096{old.push((i%72)as u8);}old.extend([0;4]);fix(&mut old);
 let s=Section::from_v1(&old,&ext).unwrap();assert_eq!(s.to_v1(&ext).unwrap(),old);assert!(s.to_v1(&reg).is_err());
 for i in 0..4096{assert_eq!(s.cells()[i].raw(),(i%72)as u16);assert_eq!(s.canonical_at(&ext,i).unwrap(),reg.canonical(reg.from_raw((i%72)as u16).unwrap()).unwrap());}
 let save=s.save(&ext).unwrap();assert_eq!(save.len(),SECTION_BYTES);assert_eq!(Section::load(&save,&ext).unwrap(),s);
 // Independent selected raw codes span registry, canonical line parser.
 let all:Vec<u16>=(0..115).chain(256..4352).collect();
 let expected:Vec<u16>=(0..4096).map(|i|all[(i*17)%all.len()]).collect();
 let lines:Vec<_>=expected.iter().map(|&i|ext.canonical(ext.from_raw(i).unwrap()).unwrap()).collect();
 let mut s=Section::from_lines([-16,96,16],&ext,&lines).unwrap();
 let bytes=s.save(&ext).unwrap();assert_eq!(&bytes[..8],b"MCS2\x01\x02\x02\0");
 assert_eq!(&bytes[8..40],&ext.fingerprint());assert_eq!(&bytes[40..52],&[-16i32,96,16].into_iter().flat_map(|n|n.to_le_bytes()).collect::<Vec<_>>());
 for (i,&raw)in expected.iter().enumerate(){assert_eq!(&bytes[52+2*i..54+2*i],&raw.to_le_bytes());assert_eq!(s.get(i%16,i/256,i/16%16).unwrap().raw(),raw);}
 assert_eq!(&bytes[SECTION_BYTES-4..],&crc(&bytes[..SECTION_BYTES-4]).to_le_bytes());
 assert!(s.to_v1(&ext).is_err());assert!(Section::load(&bytes,&reg).is_err());
 assert!(s.set_line(&reg,0,"minecraft:air").is_err());assert!(s.set_line(&ext,4096,"minecraft:air").is_err());assert!(s.set_line(&ext,0,"minecraft:water\tlevel=8").is_err());
 assert_eq!(s.save(&ext).unwrap(),bytes);
 for i in [0,4,5,6,7,8,39,40,44,48,52,53,SECTION_BYTES-5,SECTION_BYTES-1]{
    let mut bad=bytes.clone();bad[i]^=1;
    assert!(s.replace_from_bytes(&bad,&ext).is_err());assert_eq!(s.save(&ext).unwrap(),bytes);
 }
 for raw in [115u16,255,4352,u16::MAX]{let mut bad=bytes.clone();bad[52..54].copy_from_slice(&raw.to_le_bytes());fix(&mut bad);assert_eq!(s.replace_from_bytes(&bad,&ext),Err(Error::UnknownCode));assert_eq!(s.save(&ext).unwrap(),bytes);}
 let mut bad=bytes.clone();bad[40]|=1;fix(&mut bad);assert_eq!(s.replace_from_bytes(&bad,&ext),Err(Error::Origin));
 for n in [0,1,12,52,SECTION_BYTES-1]{assert!(Section::load(&bytes[..n],&ext).is_err());}
 let mut bad=bytes.clone();bad.push(0);assert!(Section::load(&bad,&ext).is_err());
 if let Some(path)=std::env::args().nth(1){std::fs::write(path,&bytes).unwrap();}
 // LocalPalette 256 exact distinct values -> all u8 indices used, 257 fails.
 for n in [1usize,72,115,256,257]{
   let lines:Vec<_>=(0..4096).map(|i|ext.canonical(ext.from_raw(all[i%n]).unwrap()).unwrap()).collect();
   let s=Section::from_lines([0;3],&ext,&lines).unwrap();
   if n==257{assert!(matches!(LocalPalette::from_section(&s),Err(Error::PaletteLimit)));continue}
   let p=LocalPalette::from_section(&s).unwrap();assert!(p.backing_bytes()>=4096+n*2);
   for i in 0..4096{assert_eq!(p.get(i),Some(s.cells()[i]));}
   assert_eq!(p.get(4096),None);let mut out=[ext.from_raw(0).unwrap();4096];p.copy_to(&mut out);assert_eq!(&out,s.cells());
   assert_eq!(p.decode(&ext).unwrap(),s);assert!(p.decode(&reg).is_err());
 }
 eprintln!("PASS {ids} all-u16 domain validations, 4,096 declared extensions sorted independent, v1 exact migration, MCS2 atomic invalid checks/256 local palette");
}
