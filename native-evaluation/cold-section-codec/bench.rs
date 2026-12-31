#![allow(dead_code)]
#[path="codec.rs"]mod codec;
use codec::{ColdSection,DecodePath,CELLS};
use codec::registry::Registry;
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.nsec as u64}
fn next(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
fn random(n:usize,seed:u32)->Box<[u16;CELLS]>{let mut x=seed;let mut c=Box::new([0;CELLS]);for i in 0..n{c[i]=256+i as u16}for v in &mut c[n..]{*v=256+(next(&mut x)as usize%n)as u16}c}
fn sparse(n:usize,d:usize)->Box<[u16;CELLS]>{let mut c=Box::new([256+d as u16;CELLS]);for i in 0..n{c[(i*287)%CELLS]=256+i as u16}c}
fn registry()->Registry{let s:Vec<_>=(0..4096).map(|i|format!("bench:block_{i:04}")).collect();Registry::new(&s.iter().map(String::as_str).collect::<Vec<_>>()).unwrap()}
fn host_case(name:&str,cells:Vec<Box<[u16;CELLS]>>,reg:&Registry){
    let encoded:Vec<_>=cells.iter().map(|c|ColdSection::encode(reg,reg.fingerprint(),[0;3],c).unwrap()).collect();
    let mut o=Box::new([0;CELLS]);
    let bytes:usize=encoded.iter().map(|c|c.backing_bytes()).sum();
    let ops=(2048/cells.len()).max(4);
    let mut perms=Vec::new();
    for a in 0..4{for b in 0..4{for c in 0..4{for d in 0..4{if a!=b&&a!=c&&a!=d&&b!=c&&b!=d&&c!=d{perms.push([a,b,c,d]);}}}}}
    for (pair,order) in perms.iter().enumerate(){
        let mut t=[0u64;4];let mut wall=[0u128;4];
        for &arm in order{
            let wall0=Instant::now();let t0=cpu();
            for _ in 0..ops{for i in 0..cells.len(){
                if arm==0{o.copy_from_slice(black_box(cells[i].as_slice()));}
                else{black_box(&encoded[i]).decode_into(black_box(reg),black_box(&mut o),match arm{1=>DecodePath::Scalar,2=>DecodePath::Table,_=>DecodePath::Adaptive}).unwrap();}
                black_box(o.as_slice());
            }}
            t[arm]=cpu()-t0;wall[arm]=wall0.elapsed().as_nanos();
            // Full output parity outside timed body for every physical arm.
            for i in 0..cells.len(){
                if arm==0{o.copy_from_slice(&cells[i][..])}else{encoded[i].decode_into(reg,&mut o,match arm{1=>DecodePath::Scalar,2=>DecodePath::Table,_=>DecodePath::Adaptive}).unwrap()}
                assert_eq!(o,cells[i]);
            }
        }
        println!("{name},{pair},{:x},{},{},{},{},{},{},{},{},{},{},{}",((order[0]<<12)|(order[1]<<8)|(order[2]<<4)|order[3]),ops*cells.len(),cells.len()*CELLS*2,bytes,t[0],t[1],t[2],t[3],wall[0],wall[1],wall[2],wall[3]);
    }
    // Separate cold encode and validated parse+decode (allocation+CRC+validation),
    // no fake comparison of these transactions against in-memory copy.
    for pair in 0..12{
      let reps=(128/cells.len()).max(1);let mut t=[0;2];
      let order=if pair%2==0{[0,1]}else{[1,0]};
      for arm in order{let t0=cpu();
        for _ in 0..reps{for (c,b) in cells.iter().zip(&encoded){if arm==0{black_box(ColdSection::encode(reg,reg.fingerprint(),[0;3],black_box(c)).unwrap());}
          else{let x=ColdSection::parse(reg,black_box(b.bytes())).unwrap();x.decode_into(reg,&mut o,DecodePath::Adaptive).unwrap();black_box(&o);}
        }}t[arm]=cpu()-t0;
      }
      assert_eq!(&o,cells.last().unwrap());eprintln!("{name},{pair},{},{},{},{}",reps*cells.len(),bytes,t[0],t[1]);
    }
}
fn main(){
 let r=registry();println!("case,pair,order,sections_per_sample,dense_bytes,encoded_bytes,a_copy_ns,b_scalar_ns,c_table_ns,d_adaptive_ns,a_wall_ns,b_wall_ns,c_wall_ns,d_wall_ns");
 eprintln!("case,pair,operations,encoded_fixture_bytes,encode_ns,parse_decode_ns");
 host_case("uniform",vec![sparse(1,0)],&r);
 host_case("sparse3_low",vec![sparse(3,0)],&r);host_case("sparse3_high",vec![sparse(3,2)],&r);
 host_case("random2",vec![random(2,1001)],&r);host_case("random3",vec![random(3,1002)],&r);
 host_case("random13",vec![random(13,1003)],&r);host_case("sparse13",vec![sparse(13,12)],&r);host_case("random35",vec![random(35,1004)],&r);host_case("sparse35",vec![sparse(35,34)],&r);
 host_case("random256",vec![random(256,1005)],&r);host_case("dense257",vec![random(257,1006)],&r);
 host_case("dense4096",vec![random(4096,1007)],&r);
 // Exact INITIAL palette cardinality histogram from authorized aggregate
 // only. Artificial positions, state IDs and correlations; no actual section.
 let hist=[(1,135),(5,2),(6,4),(7,6),(8,13),(9,4),(10,9),(11,6),(12,5),(13,5),(14,2),(15,1),(16,2),(17,4),(18,1),(19,1),(20,5),(21,4),(22,3),(23,1),(25,1),(27,1),(35,1)];
 let mut v=Vec::new();for (n,count) in hist{for _ in 0..count{
   let i=v.len();v.push(if n==1||i%3==0{sparse(n,n-1)}else{random(n,0x9e37_7900+i as u32)});
 }}
 assert_eq!(v.len(),216);host_case("aggregate_shape216",v,&r);
}
