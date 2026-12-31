// SPDX-License-Identifier: Apache-2.0
//! Independent exact literal OLD scalar source generated from pinned .25;
//! compare actual new scalar and materialized paths with different oracle.
use crate::{delta::{self,Delta},owner::{Registry,Key,HOT_CELLS},generator};
mod old{include!("literal_terrain.rs");}
fn rng(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
fn old_cell(seed:i32,k:Key,i:usize)->u8{old::terrain_material(seed as u32,k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)}
fn registry()->Registry{let mut a=crate::adapter::ORIGINAL.to_vec();a.push(crate::materials::UNSUPPORTED);Registry::new(&a).unwrap()}
#[test]fn literal_scalar_extremes_and_all_signed_layers(){
 let mut s=0x4cb62a81;let mut n=0;
 // All residues, ly and sample seeds at negative/zero/positive extremes.
 for seed in [0,1,2,41,u32::MAX,0x80000000]{
  for anchor in [-30_000_000i32,-32,0,30_000_000]{
   for bx in 0..16{for bz in 0..32{for ly in 0..32{
    let(x,y,z)=(anchor+bx,anchor.rem_euclid(128)+ly-64,anchor+bz);
    assert_eq!(crate::original::terrain_material(seed,x,y,z),old::terrain_material(seed,x,y,z));n+=1;
   }}}
  }
 }
 for _ in 0..1_000_000{
  let seed=rng(&mut s);let x=rng(&mut s)as i32;let y=rng(&mut s)as i32;let z=rng(&mut s)as i32;
  assert_eq!(crate::original::terrain_material(seed,x,y,z),old::terrain_material(seed,x,y,z));n+=1;
 }
 println!("PASS {n} literal original scalar comparisons; all local residues and random signed full i32 coordinate extremals");
}
#[test]fn direct_against_literal_sections_and_authored_overlays(){
 let r=registry();let mut s=0x2bb54d17u32;let mut out=[0u16;HOT_CELLS];let mut sections=0;
 for seed in [i32::MIN,-1,0,41,2027,i32::MAX]{
  let id=generator::identity(&r,seed,*b"column-probe-001").unwrap();let mut d=Delta::new(id,generator::limits(delta::MAX_ENTRIES).unwrap()).unwrap();
  let fixed=[Key{x:-1_875_000,y:-64,z:1_875_000},Key{x:1_875_000,y:63,z:-1_875_000},Key{x:-1,y:-2,z:-1},Key{x:-1,y:-1,z:-1}];
  for (j,k) in fixed.iter().copied().enumerate(){
   for i in (0..HOT_CELLS).step_by(if j==2{1}else{29}){
    let q=delta::Key{x:k.x,y:k.y,z:k.z,cell:i as u16};let b=old_cell(seed,k,i);
    assert_eq!(generator::base(id,q),b);d.edit(d.revision(),q,b,(b+1)%8,&generator::base).unwrap();
   }
  }
  for j in 0..256{
   let k=if j%3==0{fixed[j%fixed.len()]}else{Key{x:(rng(&mut s)%3_750_001)as i32-1_875_000,y:(rng(&mut s)%128)as i32-64,z:(rng(&mut s)%3_750_001)as i32-1_875_000}};
   let ids:[u16;8]=std::array::from_fn(|_|rng(&mut s)as u16);
   let mut raw=std::array::from_fn::<_,HOT_CELLS,_>(|i|old_cell(seed,k,i));
   for &e in d.entries().iter().filter(|e|(e.key.x,e.key.y,e.key.z)==(k.x,k.y,k.z)){assert_eq!(raw[e.key.cell as usize],e.base);raw[e.key.cell as usize]=e.value;}
   generator::materialized(&d,k,&ids,&mut out).unwrap();assert_eq!(out,raw.map(|v|ids[v as usize]));sections+=1;
  }
 }
 println!("PASS {sections} independently literal scalar/overlay complete outputs ({} exact u16 cells), all signed boundaries and full dense local",sections*HOT_CELLS);
}
