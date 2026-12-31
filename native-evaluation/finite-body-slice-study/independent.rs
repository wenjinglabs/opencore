#![allow(dead_code)]
include!("modules.rs");
fn code(c:[i32;3], air:u16, solid:u16, pattern:bool)->u16{
 let [x,y,z]=c;
 if !pattern || ((7..=10).contains(&x)&&(7..=12).contains(&y)&&(7..=10).contains(&z)){return air}
 let v=(x*17+y*31+z*53).rem_euclid(127);
 if v==1{0}else if v==0{solid}else{air}
}
fn expect(lo:[i32;3],hi:[i32;3],ext:[i32;3],air:u16,solid:u16,pat:bool)->bool{
 if (0..3).any(|i| lo[i]>hi[i]){return false}
 if (0..3).any(|i|lo[i]<0||hi[i]>=ext[i]){return true}
 if !pat{return false}
 for z in lo[2]..=hi[2]{for y in lo[1]..=hi[1]{for x in lo[0]..=hi[0]{if code([x,y,z],air,solid,pat)!=air{return true}}}}false
}
fn main(){
 let r=registry();let air=r.parse_line(adapter::ORIGINAL[0]).unwrap().raw();let solid=r.parse_line(adapter::ORIGINAL[6]).unwrap().raw();
 let mut rnd=0x16ccaf9934609u64;let mut rand=||{rnd^=rnd<<13;rnd^=rnd>>7;rnd^=rnd<<17;rnd};
 let (mut n,mut yes,mut no)=(0,0,0);let mut bins=[0usize;4];
 for rad in 0..=3{for h in 1..=8{for pat in [false,true]{
  let shape=owner::Shape::new(rad,h).unwrap();let rr=rad as i32;let hh=h as i32;
  let centerx=if pat{1_875_000-rr}else{-1_875_000+rr};
  let centerz=if pat{-1_875_000+rr}else{1_875_000-rr};
  let starty=if pat{64-hh}else{-64};
  let base=[(centerx-rr)*16,starty*16,(centerz-rr)*16];
  let ext=[(2*rr+1)*16,hh*16,(2*rr+1)*16];
  let frame=owner::Frame::new(shape,centerx,centerz,starty).unwrap();
  let lim=owner::BudgetLimits{bytes:owner::HOT_BYTES*shape.count()+3*owner::WIRE_BYTES,slots:shape.count()+3,jobs:2};
  let ow=owner::BudgetedOwner::new_original(&r,frame,lim,|k,raw|{
    for (i,v) in raw.iter_mut().enumerate(){*v=code([k.x*16-base[0]+(i%16)as i32,k.y*16-base[1]+(i/256)as i32,k.z*16-base[2]+((i/16)%16)as i32],air,solid,pat)}
  }).unwrap();
  let w=adapter::WindowSession::new(ow,[8.2,8.001,8.2]).unwrap();
  assert_eq!(w.local_frame().anchor(),base);assert_eq!(w.local_frame().extent(),ext);
  let mut check=|lo:[i32;3],hi:[i32;3]|{
    let e=expect(lo,hi,ext,air,solid,pat);
    assert_eq!(w.study_collision_box(lo,hi),e,"{rad}/{h}/{pat} {lo:?} {hi:?}");
    n+=1;if e{yes+=1}else{no+=1}
    if (0..3).any(|i|lo[i]>hi[i]||lo[i]<0||hi[i]>=ext[i]){bins[3]+=1}
    else if (0..3).all(|i|(lo[i]>>4)==(hi[i]>>4)){bins[0]+=1}
    else if (0..3).all(|i|(hi[i]>>4)-(lo[i]>>4)<=1){bins[1]+=1}
    else{bins[2]+=1}
  };
  for _ in 0..2000{
    let lo=std::array::from_fn(|i|(rand()%(ext[i]as u64+4))as i32-2);
    let hi=std::array::from_fn(|i|lo[i]+(rand()%5)as i32-1);check(lo,hi)
  }
  for _ in 0..500{
    let lo=std::array::from_fn(|i|(rand()%ext[i]as u64)as i32);
    let hi=std::array::from_fn(|i|(lo[i]+(rand()%32)as i32).min(ext[i]-1));check(lo,hi)
  }
  check([0;3],ext.map(|v|v-1));check([i32::MIN,0,0],[i32::MAX,0,0]);check([0,i32::MAX,0],[0,i32::MIN,0]);
  if ext.iter().all(|&v|v>=32){check([15;3],[16;3]);check([14;3],[17;3]);}
  if ext[1]>=48{check([0,15,0],[0,47,0])}
 }}}
 println!("PASS all 32 shapes, 64 opposite-edge signed worlds, {n} independent raw boxes, true {yes}, false {no}, same/seam/large/empty-or-outside {bins:?}");
}
