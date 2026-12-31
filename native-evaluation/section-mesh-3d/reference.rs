// SPDX-License-Identifier: Apache-2.0
//! Independent global signed block-cell oracle (no optimized neighbor views).
use crate::{owner::{PayloadOwner,Key},mesh3::Stats,fixtures,world::Vertex};
include!("faces.rs");
pub fn section(o:&PayloadOwner<'_>,k:Key)->(Vec<Vertex>,Stats,[u32;2]){
 let ids=fixtures::ids(o.registry());let class=|raw:u16|ids[..8].iter().position(|&x|x==raw);
 let mut v=Vec::new();let mut st=Stats::default();let mut vertical=[0u32;2];
 for y in 0..16{for z in 0..16{for x in 0..16{
  let gx=k.x*16+x;let gy=k.y*16+y;let gz=k.z*16+z;
  let raw=o.block_cell(gx,gy,gz).expect("committed center");
  let Some(id)=class(raw)else{st.unsupported_cells+=1;continue};
  if id==0{continue}
  let rgb=if id==7{[230f32/255.,141f32/255.,47f32/255.]}else{PALETTE[id]};
  for face in &FACES{
   let n=face.normal;let value=o.block_cell(gx+n[0],gy+n[1],gz+n[2]).and_then(class);
   let cross_y=(y==0&&n[1]==-1)||(y==15&&n[1]==1);
   match value{Some(0)=>{if cross_y{vertical[0]+=1}},Some(_)=>continue,None=>{st.deferred_faces+=1;if cross_y{vertical[1]+=1}continue}}
   st.known_faces+=1;let color=rgb.map(|a|a*face.brightness);
   for j in [0,1,2,0,2,3]{let[u,w,q]=face.corners[j];v.push(Vertex{position:[x as f32+u,y as f32+w,z as f32+q],color});}
  }
 }}}
 (v,st,vertical)
}
pub fn exact(a:&[Vertex],b:&[Vertex]){
 assert_eq!(a.len(),b.len());for(a,b)in a.iter().zip(b){assert_eq!(a.position.map(f32::to_bits),b.position.map(f32::to_bits));assert_eq!(a.color.map(f32::to_bits),b.color.map(f32::to_bits));}
}
/// Independent flatten: relative integer section differences only, no
/// float global coordinate subtraction, original X/Y/Z draw order.
pub fn flat(o:&PayloadOwner<'_>,anchor:Key)->(Vec<Vertex>,Stats){
 let mut out=Vec::new();let mut stats=Stats::default();
 for k in o.frame().keys(){
  let(v,s,_)=section(o,k);stats.add(s).unwrap();
  let d=[k.x-anchor.x,k.y-anchor.y,k.z-anchor.z].map(|x|(x*16)as f32);
  out.extend(v.into_iter().map(|v|Vertex{position:std::array::from_fn(|i|v.position[i]+d[i]),color:v.color}));
 }(out,stats)
}
