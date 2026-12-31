// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use owner::{Key,Registry,Format,Limits,HOT_BYTES,codec::{ColdSection,DecodePath,CELLS,MAX_BYTES},residency::MAX_COORD};
use section_play::{Frame,Session,ORIGINAL,UNSUPPORTED};
use terrain::{Terrain,Error};
use std::collections::BTreeMap;
fn reg(extra:bool)->Registry{let mut l=ORIGINAL.to_vec();l.push(UNSUPPORTED);if extra{l.push("aa:shift_raw")}Registry::new(&l).unwrap()}
fn lattice(seed:u32,x:i32,z:i32)->u64{
 let mut n=(seed as u64).wrapping_add(0x9e3779b97f4a7c15)^
     (x as u32 as u64).wrapping_mul(0xbf58476d1ce4e5b9)^
     (z as u32 as u64).wrapping_mul(0x94d049bb133111eb);
 n=(n^(n>>30)).wrapping_mul(0xbf58476d1ce4e5b9);n=(n^(n>>27)).wrapping_mul(0x94d049bb133111eb);(n^(n>>31))%6
}
fn height(seed:u32,x:i32,z:i32)->u8{
 // Independently expanded bilinear numerator using signed floor division
 // via quotient adjustment, not production column/tile descriptor methods.
 let floor=|v:i32|if v<0&&v%32!=0{v/32-1}else{v/32};
 let gx=floor(x);let gz=floor(z);let dx=(i64::from(x)-i64::from(gx)*32)as u64;let dz=(i64::from(z)-i64::from(gz)*32)as u64;
 let sum=lattice(seed,gx,gz)*(32-dx)*(32-dz)+lattice(seed,gx+1,gz)*dx*(32-dz)
     +lattice(seed,gx,gz+1)*(32-dx)*dz+lattice(seed,gx+1,gz+1)*dx*dz;
 2+(sum/1024)as u8
}
fn path(seed:u32,x:i32,z:i32)->bool{
 let div=|v:i64,m:i64|{let r=v%m;if r<0{r+m}else{r}};
 let phase=div(i64::from(x)+i64::from(seed%64),64);
 let wave=if phase<=32{phase/4}else{(64-phase)/4};
 let d=div(i64::from(z)-wave-i64::from((seed/64)%64),64);
 d==0||d==1||d==63
}
fn index(seed:u32,x:i32,y:u8,z:i32)->usize{
 let h=height(seed,x,z);if y>h{0}else if y==h{if path(seed,x,z){4}else{1}}
 else if h-y<=2{2}else{3}
}
fn rng(v:&mut u64)->u32{*v=v.wrapping_mul(6364136223846793005).wrapping_add(1);(*v>>32)as u32}
fn main(){
 let mut all=0usize;let mut edges=0usize;let mut path_pairs=0usize;let mut size_min=usize::MAX;let mut size_max=0;let mut hist=BTreeMap::new();
 let mut order=BTreeMap::new();let mut random=991u64;
 for variant in [false,true]{
  let r=reg(variant);let ids:[u16;8]=std::array::from_fn(|i|r.parse_line(ORIGINAL[i]).unwrap().raw());
  for seed in [0,1,2,41,255,1234567,u32::MAX,0xdeadbeef]{
   let t=Terrain::new(&r,seed).unwrap();
   let mut keys=Vec::new();
   // Adjacent pairs straddle zero, negative 32-tile boundaries, both far
   // origin extremes, and varied random signed positions.
   for (x,z) in [(0,0),(-1,-1),(-2,-3),(1,2),(-MAX_COORD,-MAX_COORD),(MAX_COORD-1,MAX_COORD-1),(-MAX_COORD,MAX_COORD-1),
                ((rng(&mut random)%3_749_998)as i32-MAX_COORD+1,(rng(&mut random)%3_749_998)as i32-MAX_COORD+1)]{
    let a=Key{x,z};let b=Key{x:x+1,z};let c=Key{x,z:z+1};
    keys.extend([a,b,c]);
    // Independent cross-seam heights/path continuity checks.
    for q in 0..16{
     let x0=x*16;let z0=z*16;
     for (xx,zz,nx,nz) in [(x0+15,z0+q,x0+16,z0+q),(x0+q,z0+15,x0+q,z0+16)]{
      let h=t.height_at(xx,zz);let nh=t.height_at(nx,nz);
      assert_eq!(h,height(seed,xx,zz));assert_eq!(nh,height(seed,nx,nz));assert!(h.abs_diff(nh)<=1);edges+=1;
     }
    }
    for xx in [x*16+15,x*16+16]{
     let mut overlap=0;
     for zz in z*16-64..z*16+64{
      let p=t.path_at(xx,zz);assert_eq!(p,path(seed,xx,zz));
      if p&&t.path_at(xx+1,zz){overlap+=1;}
     }assert!(overlap>=4);path_pairs+=1;
    }
   }
   let(mut a,mut b,mut c,mut d)=([0u16;CELLS],[0u16;CELLS],[0u16;CELLS],[0u16;CELLS]);
   for k in keys{
    t.fill_ref(&r,k,0,&mut a).unwrap();t.fill_columns(&r,k,0,&mut b).unwrap();t.fill_rows(&r,k,0,&mut c).unwrap();
    assert_eq!(a,b);assert_eq!(a,c);
    t.fill_tile_columns(&r,k,0,&mut c).unwrap();assert_eq!(a,c);
    for i in 0..CELLS{
     let x=k.x*16+(i%16)as i32;let z=k.z*16+((i/16)%16)as i32;let y=(i/256)as u8;
     assert_eq!(a[i],ids[index(seed,x,y,z)]);
     // Every height is bounded, and neighboring global columns step <=1.
     if y==0{let h=height(seed,x,z);assert!((2..=7).contains(&h));assert!(h.abs_diff(height(seed,x+1,z))<=1);assert!(h.abs_diff(height(seed,x,z+1))<=1);}
    }
    let ref_bytes=ColdSection::encode(&r,r.fingerprint(),[k.x*16,0,k.z*16],&a).unwrap();
    let fast=t.encode_direct(&r,k,0).unwrap();assert_eq!(ref_bytes.bytes(),fast.bytes());
    for p in [DecodePath::Scalar,DecodePath::Table,DecodePath::Adaptive]{fast.decode_into(&r,&mut d,p).unwrap();assert_eq!(a,d);}
    *hist.entry(fast.palette_count()).or_insert(0usize)+=1;
    size_min=size_min.min(fast.backing_bytes());size_max=size_max.max(fast.backing_bytes());
    if let Some(prior)=order.insert((variant,seed,k.x,k.z),fast.bytes().to_vec()){assert_eq!(prior,fast.bytes());}
    all+=1;
   }
   let marker=[0xBEEFu16;CELLS];let mut out=marker;
   for k in [Key{x:i32::MAX,z:0},Key{x:0,z:i32::MIN},Key{x:MAX_COORD+1,z:0}]{
    assert_eq!(t.fill_ref(&r,k,0,&mut out),Err(Error::Coordinate));assert_eq!(t.fill_columns(&r,k,0,&mut out),Err(Error::Coordinate));assert_eq!(t.fill_rows(&r,k,0,&mut out),Err(Error::Coordinate));assert_eq!(t.fill_tile_columns(&r,k,0,&mut out),Err(Error::Coordinate));assert!(matches!(t.encode_direct(&r,k,0),Err(Error::Coordinate)));assert_eq!(out,marker);
   }
   for layer in [-1,1,i32::MIN,i32::MAX]{
    assert_eq!(t.fill_rows(&r,Key{x:0,z:0},layer,&mut out),Err(Error::Layer));assert!(matches!(t.encode_direct(&r,Key{x:0,z:0},layer),Err(Error::Layer)));assert_eq!(out,marker);
   }
   let wrong=reg(!variant);assert_eq!(t.fill_ref(&wrong,Key{x:0,z:0},0,&mut out),Err(Error::Policy));assert_eq!(t.fill_rows(&wrong,Key{x:0,z:0},0,&mut out),Err(Error::Policy));assert_eq!(t.fill_tile_columns(&wrong,Key{x:0,z:0},0,&mut out),Err(Error::Policy));assert!(matches!(t.encode_direct(&wrong,Key{x:0,z:0},0),Err(Error::Policy)));assert_eq!(out,marker);
  }
 }
 assert!(matches!(Terrain::new(&Registry::builtin_only(),1),Err(Error::Policy)));
 // Reverse generation order, no mutable RNG/neighbor state or input order.
 for ((variant,seed,x,z),expected)in order.iter().rev(){let r=reg(*variant);let t=Terrain::new(&r,*seed).unwrap();assert_eq!(t.encode_direct(&r,Key{x:*x,z:*z},0).unwrap().bytes(),expected);}
 // Actual existing controller on explicit synthetic generated windows:
 // no second controller or implicit loading/teleport. Hold jump while
 // walking across signed section seam and ensure every pose remains clear.
 let r=reg(false);let mut routes=0;let mut steps=0;
 for(center,seed)in [(Key{x:-1,z:-1},7),(Key{x:MAX_COORD-1,z:-MAX_COORD+1},91)]{
  let t=Terrain::new(&r,seed).unwrap();let f=Frame::new(center,1,0).unwrap();
  let a=f.anchor();let mut sections=Vec::new();
  for x in center.x-1..=center.x+1{for z in center.z-1..=center.z+1{let k=Key{x,z};sections.push((k,t.encode_direct(&r,k,0).unwrap()));}}
  let refs:Vec<_>=sections.iter().map(|(k,v)|(*k,v.bytes())).collect();
  let y=t.height_at(a[0]+8,a[2]+8)as f32+1.01;
  let mut s=Session::<true>::load(&r,f,Limits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES},Format::Mcc1,&refs,[8.5,y,8.5]).unwrap();
  assert!(s.clear_body());let start=s.global_position();
  s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,0.,0).unwrap();
  for _ in 0..48{s.step(0.1,0.,1.,0.,0.,4).unwrap();assert!(s.clear_body());steps+=1;}
  let end=s.global_position();assert!(end[0]-start[0]>8.0,"route stalled: {start:?}->{end:?}");assert!(s.pose().0[0]>16.);assert!(s.pose().0[1]<14.2);
  println!("actual controlled generated route seed {seed}: x delta {:.3}, clear {}/48",end[0]-start[0],48);routes+=1;
 }
 println!("PASS {all} sections / {} independently checked cells per path, {edges} seam pairs, {path_pairs} overlapping path strips, {} reverse-order exact MCC1, palette histogram {:?}, exact bytes {size_min}..{size_max}, {routes} controller routes / {steps} clear-body steps",all*CELLS,order.len(),hist);
}
