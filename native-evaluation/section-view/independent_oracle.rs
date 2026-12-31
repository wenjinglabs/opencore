// SPDX-License-Identifier: Apache-2.0
#[path="../section-world/world.rs"]mod world;
use world::*;
use std::collections::HashMap;
fn id(x:u8)->StateId{StateId::from_byte(x).unwrap()}
fn rnd(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
const DIRS:[[i32;3];6]=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
type Grid=HashMap<[i32;3],Box<[u8;4096]>>;
fn expected(g:&Grid,origin:[i32;3],local:[i32;3])->Option<u8>{
 let p:[i64;3]=std::array::from_fn(|i|origin[i]as i64+local[i]as i64);
 let o64=p.map(|v|v&!15);
 if o64.iter().any(|&v|v.abs()>30_000_000){return None}
 let o=o64.map(|v|v as i32);
 let index=((p[0]-o64[0])+16*(p[2]-o64[2])+256*(p[1]-o64[1]))as usize;
 g.get(&o).map(|s|s[index])
}
fn add(w:&mut SparseWorld,g:&mut Grid,o:[i32;3],mode:u8,seed:&mut u64){
 if o.iter().any(|&x|x.abs()>30_000_000){return}
 if mode==0{return}
 let mut v=Box::new([0u8;4096]);
 for x in v.iter_mut(){*x=match mode{1=>(1+*seed%2)as u8,2=>3+(*seed%69)as u8,_=>(rnd(seed)%72)as u8};}
 // varied dense with air/snow/leaves and every StateId possible.
 if mode==3{for i in (0..4096).step_by(3){v[i]=(i%3)as u8;}}
 let s=StateSection::new(o,v.iter().map(|&b|id(b)).collect()).unwrap().save();
 w.import_mcsr(&s).unwrap();assert_eq!(w.export_mcsr(o).unwrap(),s);g.insert(o,v);
}
fn check(w:&SparseWorld,g:&Grid,o:[i32;3])->(u64,u64){
 let Some(n)=w.section_neighborhood(o).unwrap() else {assert!(!g.contains_key(&o));return(1,0)};
 assert_eq!(n.origin,o);
 let actual=n.center;
 assert_eq!(n.center.at(4096),None);assert_eq!(n.center.at(usize::MAX),None);
 for i in [16,usize::MAX]{assert_eq!(actual.at_xyz(i,0,0),None);assert_eq!(actual.at_xyz(0,i,0),None);assert_eq!(actual.at_xyz(0,0,i),None);}
 let mut copied=[id(71);4096];actual.copy_to(&mut copied);let mut visited=0;
 actual.visit(|i,v|{assert_eq!(i,visited);assert_eq!(v.byte(),g[&o][i]);visited+=1;});assert_eq!(visited,4096);
 let mut checks=0;let mut exp=Exposure::default();
 for y in -2..=17{for z in -2..=17{for x in -2..=17{
     let p=[x,y,z];let valid=p.iter().all(|&v|(-1..=16).contains(&v))&&p.iter().filter(|&&v|v<0||v>=16).count()<=1;
     if valid{assert_eq!(n.sample(p).unwrap().map(|v|v.byte()),expected(g,o,p));}else{assert_eq!(n.sample(p),Err(Error::Coordinate));}
     checks+=1;
 }}}
 for i in 0..4096{
    let p=[(i%16)as i32,(i/256)as i32,((i/16)%16)as i32];let own=g[&o][i];
    assert_eq!(copied[i],id(own));assert_eq!(actual.at(i),Some(id(own)));assert_eq!(actual.at_xyz(p[0]as usize,p[1]as usize,p[2]as usize),Some(id(own)));
    checks+=3;
    if own<3{continue}
    for d in DIRS{let q=std::array::from_fn(|a|p[a]+d[a]);match expected(g,o,q){
        None=>exp.unknown_boundary+=1,Some(n) if n<3=>exp.known_exposed+=1,_=>{}
    }}
 }
 assert_eq!(n.exposure(),exp,"origin {o:?}");
 assert_eq!(exposure(n.center,n.neighbors),exp);
 (checks,1)
}
fn main(){
 let mut seed=0x8a91f4ed3217;
 let mut checks=0;let mut scenes=0;
 // Enumerate all absent/air/solid neighbor combinations; rotate dense
 // center and neighbors through independent random/directed patterns.
 for combination in 0..729u32{
    let o=[0,0,0];let mut w=SparseWorld::new(7).unwrap();let mut g=Grid::new();
    let center=1+(combination%3)as u8;
    add(&mut w,&mut g,o,center,&mut seed);
    let mut c=combination;for (i,d) in DIRS.iter().enumerate(){
       let mut mode=(c%3)as u8;c/=3;
       if (combination+i as u32)%7==0&&mode==2{mode=3}
       add(&mut w,&mut g,d.map(|v|16*v),mode,&mut seed);
    }
    let (n,s)=check(&w,&g,o);checks+=n;scenes+=s;
 }
 // Domain edges with actual absent outside sections and varying axis offsets.
 for o in [[-30_000_000,0,0],[30_000_000,0,0],[0,-30_000_000,0],[0,30_000_000,0],[0,0,-30_000_000],[0,0,30_000_000],[-30_000_000,30_000_000,-30_000_000],[30_000_000,30_000_000,30_000_000]]{
    let mut w=SparseWorld::new(7).unwrap();let mut g=Grid::new();add(&mut w,&mut g,o,3,&mut seed);
    for d in DIRS{add(&mut w,&mut g,std::array::from_fn(|i|o[i]+16*d[i]),3,&mut seed);}
    let (n,s)=check(&w,&g,o);checks+=n;scenes+=s;
    let missing=o.map(|x|if x==0{32}else{x});if !g.contains_key(&missing){assert!(w.section_view(missing).unwrap().is_none());assert!(w.section_neighborhood(missing).unwrap().is_none());}
    for o in [[i32::MIN,0,0],[i32::MAX,0,0],[30_000_016,0,0],[1,0,0]]{assert!(matches!(w.section_view(o),Err(Error::Origin)));assert!(matches!(w.section_neighborhood(o),Err(Error::Origin)));}
 }
 println!("PASS independent section view {scenes} neighborhoods, {checks} cells/halo/invalid samples, exact per-face exposure and unknown boundaries");
}
