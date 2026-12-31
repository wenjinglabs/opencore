// QA-owned coordinates and expected values; not based on baseline's Padded, palette get_run,
// section_at, index or light nibble decoder.
#![allow(dead_code,unused)]
mod before;mod after;mod chunk;mod storage;mod paletted;
use std::sync::Arc;
use chunk::{Chunk,Section,Light};
use paletted::{PalettedContainer,Strategy};
struct Truth{lo:i32,levels:Vec<(Vec<u32>,Vec<u8>)>}
impl Truth {
  fn get(&self,x:i32,y:i32,z:i32)->(u32,u8){
    if y<self.lo{return(0,0)}let dy=(y-self.lo) as usize;
    if dy/16>=self.levels.len(){return(0,240)}
    let (blocks,light)=&self.levels[dy/16];
    let i=(dy%16)*256+(z.rem_euclid(16) as usize)*16+x.rem_euclid(16) as usize;
    (blocks[i],light[i])
  }
}
fn make(mode:usize)->(Vec<Chunk>,Vec<Truth>) {
  let mut cs=Vec::new(); let mut ts=Vec::new();
  for col in 0..9usize {
    let lo=[-80,-64,-48,-32,-64,-48,-80,-16,-32][col];
    let height=[4,1,4,2,3,1,3,2,4][col];
    let mut secs=Vec::new();let mut levels=Vec::new();
    for sy in 0..height {
      let mut v=Vec::new();let mut l=Vec::new();let ty=(mode+col+sy)%4;
      let salt=col*17+sy*31+7;
      for i in 0..4096usize {
       let x=i%16;let z=(i/16)%16;let y=i/256;
       let r=i.wrapping_mul(11400714819323198485usize).rotate_left(((salt%15)+1) as u32);
       let state=match mode {
          0=>0, 1=>salt, 2=>if i%97==0||((x==0||x==15)&&(z==0||z==15)&&(y==0||y==15)){(i+salt)%31+1}else{0},
          3=>(i*11+salt*7)%253, 4=>(i*29+salt*868)%59215, _=>r%768,
       }; v.push(state as u32);
       let sky=((x+5*y+3*z+salt)%16) as u8;
       let block=((11*x+7*y+2*z+salt)%16) as u8;
       l.push(match ty {0=>((salt*91)%256) as u8,1=>sky*16+7,2=>9*16+block,_=>sky*16+block});
      }
      let nibs=|shift:u32|Box::new(std::array::from_fn(|k|((l[2*k]>>shift)&15)|(((l[2*k+1]>>shift)&15)<<4)));
      let light=match ty {0=>Light::Uniform(l[0]),1=>Light::Sky(nibs(4),7),2=>Light::Block(nibs(0),9),_=>Light::Full(Box::new(std::array::from_fn(|i|l[i])))};
      secs.push(Arc::new(Section{blocks:PalettedContainer::from_values(Strategy::blocks(16),&v),light}));
      levels.push((v,l));
    }
    cs.push(Chunk{min_y:lo,sections:secs});ts.push(Truth{lo,levels});
  }
  (cs,ts)
}
fn main(){
 let(mut a,mut b)=(before::Harness::default(),after::Harness::default());
 let(mut wa,mut wb)=([0xdead_u32;4096],[0xbeef_u32;4096]);
 let mut contexts=0; let mut cells=0u64;
 for mode in 0..6 {
  let(cs,ts)=make(mode);
  for mask in 0..512 {let has=|i:usize|mask&(1<<i)!=0;
   let reg=std::array::from_fn(|z|std::array::from_fn(|x|has(z*3+x).then_some(&cs[z*3+x])));
   for &sy in if has(4){[0,1,2].as_slice()}else{[-1,0,3].as_slice()} {
    a.fill(&reg,sy,&mut wa); b.fill(&reg,sy,&mut wb); let (aa,al)=a.data();let (bb,bl)=b.data();
    assert_eq!((aa.len(),al.len(),bb.len(),bl.len()),(8000,8000,8000,8000));
    let lo=if has(4){ts[4].lo}else{-64};let mut out=0;
    for y in -2..=17i32{let wy=lo+sy*16+y; for z in -2..=17i32 {for x in -2..=17i32{
      let col=((z.div_euclid(16)+1)*3+x.div_euclid(16)+1) as usize;
      let exp=if has(col){ts[col].get(x,wy,z)}else if has(4){ts[4].get(x.clamp(0,15),wy,z.clamp(0,15))}else{(0,240)};
      assert_eq!((aa[out],al[out]),exp,"base mode={mode} mask={mask} sy={sy}, [{x},{y},{z}]");
      assert_eq!((bb[out],bl[out]),exp,"after mode={mode} mask={mask} sy={sy}, [{x},{y},{z}]");
      if (0..16).contains(&x)&&(0..16).contains(&y)&&(0..16).contains(&z) {
       let dst=(y*256+z*16+x)as usize;assert_eq!((wa[dst],wb[dst]),(exp.0,exp.0));}
      out+=1;
    }}}
    contexts+=1; cells+=out as u64;
   }
  }
 }
 println!("padding contexts={contexts}; exact state+light pairs against raw oracle={cells}; center scratch matched every interior cell");
}
