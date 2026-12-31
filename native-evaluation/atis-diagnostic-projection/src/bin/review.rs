// SPDX-License-Identifier: Apache-2.0
// Independent authored ATIS bytes/CRC and geometry review; no actual data.
use anvil_typed_import::{Builtins,ImportedSection,codec,CELLS};
use atis_diagnostic_projection::{self as p,View,Neighborhood,Vertex,Stats,Error,MAX_VERTICES};
fn crc(bytes:&[u8])->u32{let mut c=!0u32;for &v in bytes{c^=v as u32;for _ in 0..8{c=(c>>1)^(if c&1!=0{0xedb88320}else{0});}}!c}
fn key(name:&str,props:&[(&str,&str)])->Vec<u8>{let mut b=vec![];fn txt(b:&mut Vec<u8>,s:&str){b.extend((s.len()as u16).to_be_bytes());b.extend(s.as_bytes());}txt(&mut b,name);b.extend((props.len()as u16).to_be_bytes());for (k,v) in props{txt(&mut b,k);txt(&mut b,v);}b}
fn keys()->Vec<Vec<u8>>{vec![key("minecraft:air",&[]),key("minecraft:stone",&[]),key("minecraft:dirt",&[]),key("minecraft:cave_air",&[]),key("minecraft:void_air",&[]),key("minecraft:air",&[("false","value")]),key("minecraft:stone",&[("a=b","c")]),key("minecraft:dirt",&[("a","b=c")]),key("example:stone",&[]),key("minecraft:water",&[("level","0")])]}
fn shape(case:u32,p:[i32;3])->usize{
 let h=(p[0]as u32).wrapping_mul(0x67a910bb)^(p[1]as u32).wrapping_mul(0x71b8c131)^(p[2]as u32).wrapping_mul(0xc2a9d8ff)^case.wrapping_mul(137);
 match case%6{0=>(h%10)as usize,1=>if ((p[0]^p[1]^p[2])&1)==0{0}else{1+(h%2)as usize},2=>1,3=>if h%13==0{2}else if h%7==0{5}else{0},4=>if h%3==0{3+(h%7)as usize}else{2},_=>0}
}
fn make(b:&Builtins,o:[i32;3],case:u32)->ImportedSection{
 let keys=keys();let mut order=keys.clone();order.sort();let n=order.len();let bits=4u8;let mut packed=vec![0u8;CELLS/2];
 for i in 0..CELLS{let p=[o[0]+(i%16)as i32,o[1]+((i/256)%16)as i32,o[2]+((i/16)%16)as i32];let val=order.binary_search(&keys[shape(case,p)]).unwrap();packed[i/2]|=(val as u8)<<((i%2)*4);}
 let mut f=b"ATIS".to_vec();f.extend([1,0,bits,0]);f.extend(b.fingerprint());for v in o{f.extend(v.to_be_bytes());}f.extend((n as u16).to_be_bytes());f.extend([0,0]);f.extend((order.iter().map(Vec::len).sum::<usize>()as u32).to_be_bytes());f.extend((packed.len()as u32).to_be_bytes());for k in &order{f.extend((k.len()as u32).to_be_bytes());f.extend(k);}f.extend(packed);let c=crc(&f);f.extend(c.to_be_bytes());codec::decode(&f,b).unwrap().into_section()
}
const D:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
fn sub(a:[i32;3],b:[i32;3])->[i32;3]{std::array::from_fn(|i|a[i]-b[i])}
fn cross(a:[i32;3],b:[i32;3])->[i32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn main(){let b=Builtins::new().unwrap();let mut count=0;let mut total=0;let mut cap=0;let mut rejected=0;
 for case in 0..30u32{
  for o in [[-29_999_984,0,29_999_968],[0,-16,16],[16,16,-16]]{
   let center=make(&b,o,case);let mut neighbors=Vec::new();let present=std::array::from_fn::<_,6,_>(|i|case%3==0||((case>>i)&1)!=0);
   for (f,dir)in D.iter().enumerate(){let pos=std::array::from_fn(|j|o[j]+16*dir[j]);neighbors.push(if present[f]{Some(make(&b,pos,case))}else{None});}
   let v=View::new(&center).unwrap();let nv:Vec<_>=neighbors.iter().map(|s|s.as_ref().map(|s|View::new(s).unwrap())).collect();
   let hood=Neighborhood::new(&v,std::array::from_fn(|i|nv[i].as_ref())).unwrap();let mut a=Vec::new();let mut c=Vec::new();
   let pa=p::build::<true>(&hood,&mut a,MAX_VERTICES).unwrap();let pc=p::build::<false>(&hood,&mut c,MAX_VERTICES).unwrap();assert_eq!(pa,pc);assert_eq!(a,c);assert_eq!(a.capacity(),c.capacity());assert_eq!(v.class_backing_bytes(),10);
   let mut want=Stats::default();let mut at=0;
   for y in 0..16{for z in 0..16{for x in 0..16{
    let p0=[x,y,z];let glob=std::array::from_fn(|i|o[i]+p0[i]);let class=shape(case,glob);
    match class{0=>{want.air_cells+=1;continue},1=>want.stone_cells+=1,2=>want.dirt_cells+=1,_=>{want.unsupported_cells+=1;continue}}
    for (f,d)in D.iter().enumerate(){let q=std::array::from_fn::<_,3,_>(|i|p0[i]+d[i]);if q.iter().any(|&v|v<0||v>=16)&&!present[f]{want.deferred_missing_faces+=1;continue}
     let global=std::array::from_fn(|i|o[i]+q[i]);match shape(case,global){0=>{},1|2=>{want.hidden_supported_faces+=1;continue},_=>{want.deferred_unsupported_faces+=1;continue}}
     let vs=&a[at..at+6];at+=6;let axis=f/2;let sign=if f%2==0{1}else{-1};let tag=(class-1)*6+f;let mut corners=std::collections::BTreeSet::new();
     for &v in vs{assert_eq!(v.tag as usize,tag);let q=v.xyz.map(i32::from);let local=sub(q,p0);assert!(local.iter().all(|&x|(0..=1).contains(&x)));assert_eq!(local[axis],if sign>0{1}else{0});corners.insert(local);let neutral=v.expand().unwrap();let rgb:[f32;3]=if class==1{[0.62,0.64,0.65]}else{[0.54,0.43,0.32]};let shade=[0.79f32,0.66,1.,0.53,0.72,0.86][f];assert_eq!(neutral.color.map(f32::to_bits),rgb.map(|x|(x*shade).to_bits()));}
     assert_eq!(corners.len(),4);for j in [0,3]{let a=vs[j].xyz.map(i32::from);let b=vs[j+1].xyz.map(i32::from);let c=vs[j+2].xyz.map(i32::from);assert_eq!(cross(sub(b,a),sub(c,a)),*d);}
     want.known_faces+=1;
    }
   }}}
   assert_eq!(pa,want);assert_eq!(at,a.len());count+=1;total+=at;
   if at>0{let mut bad=vec![Vertex{xyz:[0;3],tag:0};1];assert!(matches!(p::build::<false>(&hood,&mut bad,5),Err(Error::Cap)));assert!(bad.is_empty());cap+=1;}
   assert!(matches!(Neighborhood::new(&v,[Some(&v),None,None,None,None,None]),Err(Error::Coordinate)));rejected+=1;
  }
 }
 for tag in 12..=255{assert_eq!(Vertex{xyz:[0;3],tag}.expand(),Err(Error::Invariant));}
 for n in 17..=255{assert_eq!(Vertex{xyz:[n,0,0],tag:0}.expand(),Err(Error::Invariant));}
 println!("PASS independent ATIS diagnostic projection {count} synthetic 7-neighbor cases, {total} exact ordered vertices, classification/stats RGB and CCW, {cap} no partial geometry cap, {rejected} wrong origin refusals")
}
