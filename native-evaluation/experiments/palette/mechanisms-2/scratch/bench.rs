//! Release fixture: full 4096-cell section construction, never just table probing.
#[cfg(not(feature="alloc"))]
mod cpu_clock;
use std::hint::black_box;
#[cfg(feature="alloc")]
mod alloc;
#[cfg(feature="alloc")]
#[global_allocator] static ALLOC: alloc::Meter = alloc::Meter;
const N:usize=4096;
const K:[&str;24]=["uniform","checker","low32","high32","broad32","above64k","dense512","broad512","crosswindow","latejump","zigzag","collide64","terrain","mixed","shift","random128","lowbit_collide64","wide_collide64","broad513","broad4096","high_run8","headout","tailout","high_65024"];
fn fixtures()->Vec<Vec<u32>>{
 let coll:Vec<u32>=(0u32..).filter(|v|v.wrapping_mul(0x9e3779b9)>>24 ==3 ).take(64).collect();
 (0..K.len()).map(|k|(0..N as u32).map(|i|match k {
 0=>7,1=>i%2,2=>i%32,3=>65000+i%32,4=>(i%32)*2101,5=>70000+i%32,6=>(i*37)%512,
 7=>((i*37)%512)*127,8=>1020+i%32,9=>if i<3000{65000+i%32}else{u32::MAX-i%32},10=>match i%3{0=>500+i%64,1=>15923+i%32,_=>70000+i%96},
 11=>coll[i as usize%64],12=>{let x=i%16;let z=(i/16)%16;let y=i/256; if y>12{0}else if y==12{64000+(x^(z*5))%26}else if (x+3*z+i/256)%9==0{2999+(i*33)%27}else{1846}},
 16=>(i%64)*1024,17=>(i%64)*0x1010400,18=>((i*37)%513)*127,19=>((i*37)%4096)*15,
 20=>65000+(i/8)%32,21=>if i==0{u32::MAX}else{65000+i%32},22=>if i==4095{u32::MAX}else{65000+i%32},
 23=>65018+((i*13)%32),
 15=>{let h=(i*37)%128;h.wrapping_mul(0x9e3779b9)^h.rotate_left(19)},_=>0} ).collect()).collect()
}
fn which(k:usize,i:usize)->usize{match k {
 13=>[0,0,0,12,12,12,2,3,4,1,6,8,5,7,10,15][i%16],
 14=>[3,4,3,6,7,6,3,5][i%8],_=>k}}
macro_rules! builder{($lib:ident,$x:expr,$pick:expr) => {{
 use $lib::paletted::{PalettedContainer as C,Strategy as S};
 let c=black_box(C::from_values(S::blocks(32), $x));
 u64::from(c.get($pick))+u64::from(c.bits())
}};}
#[inline(never)]
fn run<const V:usize>(f:&[Vec<u32>],k:usize,it:usize)->u64{
 let mut cs=0;
 for i in 0..it { let a=black_box(&f[which(k,i)][..]);let ix=(i*97)%N;
 cs+=match V{0=>builder!(base,a,ix),1=>builder!(prior,a,ix),2=>builder!(candidate,a,ix),_=>unreachable!()};}
 cs
}
fn main(){
 let f=fixtures();
 for (k,name) in K.iter().enumerate(){
  let c=run::<0>(&f,k,32);assert_eq!(c,run::<1>(&f,k,32));assert_eq!(c,run::<2>(&f,k,32));
  #[cfg(not(feature="alloc"))] {
    let reps=std::env::args().nth(1).and_then(|s|s.parse().ok()).unwrap_or(192);
    let n=std::env::args().nth(2).and_then(|s|s.parse().ok()).unwrap_or(15);
    let perms=[[0,1,2],[0,2,1],[2,0,1],[2,1,0],[1,2,0],[1,0,2]];
    for r in 0..n {
     let mut ts=[(0,0,0);3];
     for v in perms[(r+k)%6] {
      let w=std::time::Instant::now();let t=cpu_clock::now();
      let s=match v{0=>run::<0>(&f,k,reps),1=>run::<1>(&f,k,reps),_=>run::<2>(&f,k,reps)};
      ts[v]=(cpu_clock::now()-t,w.elapsed().as_nanos(),s);
     }
     assert_eq!(ts[0].2,ts[1].2);assert_eq!(ts[1].2,ts[2].2);
     println!("{name},{r},{reps},{},{},{},{},{},{}",ts[0].0,ts[1].0,ts[2].0,ts[0].1,ts[1].1,ts[2].1);
    }
  }
  #[cfg(feature="alloc")] {
    let reps=if k==13{16}else if k==14{8}else{1};
    let a=alloc::measure(||{black_box(run::<0>(&f,k,reps));});let b=alloc::measure(||{black_box(run::<1>(&f,k,reps));});let c=alloc::measure(||{black_box(run::<2>(&f,k,reps));});
    println!("{name},{reps},{a:?},{b:?},{c:?}");
  }
 }
}
