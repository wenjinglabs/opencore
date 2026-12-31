// SPDX-License-Identifier: Apache-2.0
//! Original synthetic data only. Actual 3D owner uses checked MCC1.
use crate::{owner::{Registry,PayloadOwner,OwnerLimits,Frame,Key,codec::{ColdSection,MAX_BYTES},HOT_BYTES},materials::{ORIGINAL,UNSUPPORTED}};
pub fn registry(extra:bool)->Registry{let mut lines=ORIGINAL.to_vec();lines.push(UNSUPPORTED);if extra{lines.push("aa:other")}Registry::new(&lines).unwrap()}
pub fn ids(r:&Registry)->[u16;10]{std::array::from_fn(|i|r.parse_line(if i<8{ORIGINAL[i]}else if i==8{UNSUPPORTED}else{"minecraft:air"}).unwrap().raw())}
pub fn section(r:&Registry,k:Key,shape:impl Fn(i32,i32,i32)->usize)->ColdSection{
 let ids=ids(r);let o=[k.x*16,k.y*16,k.z*16];
 let cells=std::array::from_fn(|i|ids[shape(o[0]+(i%16)as i32,o[1]+(i/256)as i32,o[2]+((i/16)%16)as i32)]);
 ColdSection::encode(r,r.fingerprint(),o,&cells).unwrap()
}
pub fn load<'a>(r:&'a Registry,f:Frame,shape:impl Fn(i32,i32,i32)->usize)->PayloadOwner<'a>{
 let data:Vec<_>=f.keys().map(|k|section(r,k,&shape)).collect();let n=data.len();
 let refs:Vec<_>=data.iter().map(|v|v.bytes()).collect();
 PayloadOwner::new(r,f,OwnerLimits{max_payloads:2*n+1,max_payload_bytes:2*n*HOT_BYTES+MAX_BYTES},&refs).unwrap()
}
pub fn shape(case:&str,seed:u32,x:i32,y:i32,z:i32)->usize{
 let q=(x as u32).wrapping_mul(0x9e3779b1)^(z as u32).wrapping_mul(0x85ebca77)^(y as u32).wrapping_mul(0xc2b2ae3d)^seed;
 match case{
  "empty"=>0,
  "solid"=>1+(q%7)as usize,
  "unsupported"=>if q&1==0{8}else{9},
  "checker"=>if (x+y+z)&1==0{1+(q%7)as usize}else{0},
  "sparse"=>if q%41==0{1+(q%7)as usize}else if q%83==0{8+(q%2)as usize}else{0},
  "dense"=>if q%11==0{0}else if q%13==0{8+(q%2)as usize}else{1+(q%7)as usize},
  "vertical"=>{
      // Deliberate faces along every Y-section seam, plus unknown columns.
      // Even layer solid top, adjacent odd layer mostly air bottom; odd
      // layer top opaque and next even bottom mixed known/unsupported.
      let yy=y.rem_euclid(16);
      if (x.rem_euclid(16)+z.rem_euclid(16))%7==0&&yy<=1{8+(q%2)as usize}
      else if yy==15||yy==0&&y.div_euclid(16)%2==0{1+(q%7)as usize}
      else if yy==7&&q%11==0{7}else{0}
  }
  _=>unreachable!()
 }
}
