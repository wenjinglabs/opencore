#![allow(dead_code)]
mod portable;
mod base;mod slice4;mod slice8;
use std::{hint::black_box,time::Instant};
const N:usize=4096;
#[repr(C)]struct Ts{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.nsec as u64}
fn next(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
fn random(n:usize,seed:u32)->Box<[u16;N]>{let mut x=seed;let mut c=Box::new([0;N]);for i in 0..n{c[i]=256+i as u16}for v in &mut c[n..]{*v=256+(next(&mut x)as usize%n)as u16}c}
fn sparse(n:usize,d:usize)->Box<[u16;N]>{let mut c=Box::new([256+d as u16;N]);for i in 0..n{c[(i*287)%N]=256+i as u16}c}
fn run(name:&str,cells:Vec<Box<[u16;N]>>,decl:&[&str]){
 let a=base::registry::Registry::new(decl).unwrap();
 let b=slice4::registry::Registry::new(decl).unwrap();
 let c=slice8::registry::Registry::new(decl).unwrap();
 assert_eq!(a.fingerprint(),b.fingerprint());assert_eq!(a.fingerprint(),c.fingerprint());
 let wire:Vec<_>=cells.iter().map(|x|base::ColdSection::encode(&a,a.fingerprint(),[0;3],x).unwrap().bytes().to_vec()).collect();
 let bytes:usize=wire.iter().map(Vec::len).sum();
 let mut out=Box::new([0;N]);
 macro_rules! oracle{
  ($m:ident,$r:ident)=>{{
   for (x,w) in cells.iter().zip(&wire){
    let s=$m::ColdSection::encode(&$r,$r.fingerprint(),[0;3],x).unwrap();
    assert_eq!(s.bytes(),w);
    let p=$m::ColdSection::parse(&$r,w).unwrap();
    p.decode_into(&$r,&mut out,$m::DecodePath::Adaptive).unwrap();assert_eq!(&out,x);
   }
  }}
 }
 oracle!(base,a);oracle!(slice4,b);oracle!(slice8,c);
 let perms=[[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]];
 let repeats=(512/cells.len()).max(2);
 macro_rules! timed{
  ($m:ident,$r:ident,$crc:path,$arm:expr,$op:expr)=>{{
   match $op{
    0=>{for _ in 0..repeats{for w in &wire{black_box($crc(black_box(&w[..w.len()-4])));}}},
    1=>{for _ in 0..repeats{for x in &cells{black_box($m::ColdSection::encode(black_box(&$r),$r.fingerprint(),[0;3],black_box(x)).unwrap());}}},
    _=>{for _ in 0..repeats{for w in &wire{let p=$m::ColdSection::parse(black_box(&$r),black_box(w)).unwrap();p.decode_into(&$r,black_box(&mut out),$m::DecodePath::Adaptive).unwrap();black_box(&out);}}},
   }
  }}
 }
 for pair in 0..18{
  let order=perms[pair%6];
  for op in 0..3{
   let mut times=[0;3];let mut wall=[0u128;3];
   for arm in order{
    let t0=cpu();let w0=Instant::now();
    match arm{0=>timed!(base,a,portable::byte,0,op),1=>timed!(slice4,b,portable::four,1,op),_=>timed!(slice8,c,portable::eight,2,op)}
    times[arm]=cpu()-t0;wall[arm]=w0.elapsed().as_nanos();
   }
   if op==2{assert_eq!(&out,cells.last().unwrap());}
   let nameop=["crc","encode","parse_decode"][op];
   println!("{name},{nameop},{pair},{}{}{}, {},{bytes},{},{},{},{},{},{}",order[0],order[1],order[2],repeats*cells.len(),times[0],times[1],times[2],wall[0],wall[1],wall[2]);
  }
  oracle!(base,a);oracle!(slice4,b);oracle!(slice8,c);
 }
}
fn main(){
 let strings:Vec<_>=(0..4096).map(|i|format!("bench:block_{i:04}")).collect();
 let decl:Vec<_>=strings.iter().map(String::as_str).collect();
 println!("case,operation,pair,order,sections_per_sample,encoded_fixture_bytes,byte_cpu_ns,slice4_cpu_ns,slice8_cpu_ns,byte_wall_ns,slice4_wall_ns,slice8_wall_ns");
 run("uniform",vec![sparse(1,0)],&decl);
 run("sparse3",vec![sparse(3,2)],&decl);
 run("random13",vec![random(13,1003)],&decl);
 run("random35",vec![random(35,1004)],&decl);
 run("random256",vec![random(256,1005)],&decl);
 run("dense4096",vec![random(4096,1007)],&decl);
 let hist=[(1,135),(5,2),(6,4),(7,6),(8,13),(9,4),(10,9),(11,6),(12,5),(13,5),(14,2),(15,1),(16,2),(17,4),(18,1),(19,1),(20,5),(21,4),(22,3),(23,1),(25,1),(27,1),(35,1)];
 let mut v=Vec::new();for (n,count) in hist{for _ in 0..count{
  let i=v.len();v.push(if n==1||i%3==0{sparse(n,n-1)}else{random(n,0x9e37_7900+i as u32)});
 }}
 assert_eq!(v.len(),216);run("aggregate216",v,&decl);
}
