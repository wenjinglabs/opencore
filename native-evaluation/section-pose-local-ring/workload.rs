#![allow(dead_code)]
use local_ring::*;
pub const RAW_N:usize=200_000;
pub const STEP_N:usize=30_000;
pub const RAY_N:usize=50_000;
pub const RAW_CASES:[&str;4]=["local_seam","same_section","random","outside_heavy"];
pub const MOTION_CASES:[&str;5]=["idle_ground","walk_square","wall_jump","mixed","look_only"];
pub const RAY_CASES:[&str;3]=["down_hit","mixed","outside"];
pub fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>31)}
pub fn fold(h:u64,v:u64)->u64{(h^v).wrapping_mul(0x100000001b3)}
pub fn sample(c:[i32;3],codes:[u16;4])->u16{let[x,y,z]=c;let v=(x as u32).wrapping_mul(0x9e3779b1)^(y as u32).wrapping_mul(0x85ebca77)^(z as u32).wrapping_mul(0xc2b2ae3d);codes[(v^(v>>13))as usize%4]}
#[derive(Clone,Copy)]pub struct RawQ{pub c:[i32;3],pub want:Option<u16>}
pub fn raw_queries(r:&Registry,f:Frame,mode:&str)->Vec<RawQ>{let local=LocalFrame::from_frame(f);let ext=local.extent();let base=local.anchor();let codes=[air(r),rock(r),0,r.parse_line("native_demo:unsupported").unwrap().raw()];let mut seed=0x356194aea;let mut out=Vec::with_capacity(RAW_N);
 for i in 0..RAW_N{
   let v=rng(&mut seed);let c=match mode{
    "local_seam"=>{let k=(i/16)%2;[15+(i%2)as i32,15+((i/2)%3)as i32,15+((i/6)%2)as i32+k as i32*16]},
    "same_section"=>[5+(i%4)as i32,5+((i/4)%3)as i32,5+((i/12)%3)as i32],
    "random"|"outside_heavy"=>std::array::from_fn(|axis|{let n=((v>>(axis*16))&0xffff)as i32;if mode=="outside_heavy"&&i%3!=0&&axis==i%3{if i%2==0{-1-n%32}else{ext[axis]+n%32}}else{n%ext[axis]}}),
    _=>unreachable!()
   };
   let want=if (0..3).all(|axis|(0..ext[axis]).contains(&c[axis])){Some(sample(std::array::from_fn(|axis|base[axis]+c[axis]),codes))}else{None};
   out.push(RawQ{c,want});
 }out
}
pub fn raw_expected(q:&[RawQ])->(u64,usize){let mut h=0xcbf29ce484222325;let mut n=0;for x in q{n+=usize::from(x.want.is_some());h=fold(h,x.want.map_or(0x10000,u64::from))}(h,n)}
pub fn raw_run(o:&BudgetedOwner<'_>,map:&LocalLookup,local:LocalFrame,q:&[RawQ],path:usize)->(u64,usize){
 let mut h=0xcbf29ce484222325;let mut n=0;for x in q{let v=if path==0{direct(o,local,x.c)}else{map.raw(o,x.c)};assert_eq!(v,x.want);n+=usize::from(v.is_some());h=fold(h,v.map_or(0x10000,u64::from));}(h,n)
}
#[derive(Clone,Copy)]pub struct Control{pub kind:u8,pub dt:f32,pub s:f32,pub f:f32}
pub const CENTER:Center=Center{x:-2,layer:-4,z:0};
pub fn start(mode:&str)->[f32;3]{match mode{"idle_ground"|"walk_square"=>[24.5,16.001,28.5],"wall_jump"=>[47.5,25.5,28.5],"mixed"=>[24.5,22.5,28.5],"look_only"=>[24.5,16.001,28.5],_=>unreachable!()}}
pub fn controls(mode:&str)->Vec<Control>{let mut h=0x632abc12u64;(0..STEP_N).map(|i|{let v=rng(&mut h);match mode{
 "idle_ground"=>Control{kind:0,dt:1./60.,s:0.,f:0.},
 "walk_square"=>{let(s,f)=[(1.,0.),(0.,1.),(-1.,0.),(0.,-1.)][i/128%4];Control{kind:0,dt:1./60.,s,f}},
 "wall_jump"=>Control{kind:if i%73==0{1}else{0},dt:1./30.,s:1.,f:if i/128%2==0{0.2}else{-0.2}},
 "mixed"=>{let s=((v>>32)%5)as f32*0.5-1.;let f=((v>>40)%5)as f32*0.5-1.;if i%17==0{Control{kind:2,dt:0.,s:s*0.24,f:f*0.17}}else{Control{kind:if i%29==0{1}else{0},dt:((v%4)+1)as f32*0.02,s,f}}},
 "look_only"=>Control{kind:2,dt:0.,s:0.013,f:if i%2==0{0.03}else{-0.03}},
 _=>unreachable!()
 }}).collect()}
pub trait Motion{fn control(&mut self,c:Control);fn pose_bits(&self)->[u32;6];fn revision(&self)->u64;}
impl Motion for OriginalSession<'_>{fn control(&mut self,c:Control){match c.kind{0=>self.step(c.dt,c.s,c.f).unwrap(),1=>self.jump(c.dt,c.s,c.f).unwrap(),2=>self.look(c.s,c.f).unwrap(),_=>unreachable!()}}fn pose_bits(&self)->[u32;6]{self.pose().map(f32::to_bits)}fn revision(&self)->u64{self.revision()}}
impl Motion for RingOriginalSession<'_>{fn control(&mut self,c:Control){match c.kind{0=>self.step(c.dt,c.s,c.f).unwrap(),1=>self.jump(c.dt,c.s,c.f).unwrap(),2=>self.look(c.s,c.f).unwrap(),_=>unreachable!()}}fn pose_bits(&self)->[u32;6]{self.pose().map(f32::to_bits)}fn revision(&self)->u64{self.revision()}}
pub fn setup_motion<'r>(r:&'r Registry,mode:&str)->(OriginalSession<'r>,RingOriginalSession<'r>){let f=frame(1,2,CENTER.x,CENTER.layer,CENTER.z);let a=OriginalSession::new(r,71,CENTER,start(mode),limits(f)).unwrap();let b=RingOriginalSession::new(r,71,ring_center(CENTER),start(mode),limits(f)).unwrap();(a,b)}
pub fn motion_run(m:&mut impl Motion,cs:&[Control])->u64{let mut h=0xcbf29ce484222325;for(i,&c)in cs.iter().enumerate(){m.control(c);if i%256==255{for v in m.pose_bits(){h=fold(h,v as u64)}}}for v in m.pose_bits(){h=fold(h,v as u64)}fold(h,m.revision())}
pub fn oracle_motion(r:&Registry,mode:&str,cs:&[Control])->u64{
 let(mut a,mut b)=setup_motion(r,mode);let mut h=0xcbf29ce484222325;
 for(i,&c)in cs.iter().enumerate(){a.control(c);b.control(c);assert_eq!(a.pose_bits(),b.pose_bits());assert_eq!(a.revision(),b.revision());if i%256==255{for v in a.pose_bits(){h=fold(h,v as u64)}}}
 for v in a.pose_bits(){h=fold(h,v as u64)}fold(h,a.revision())
}
#[derive(Clone,Copy)]pub struct Ray{pub o:[f32;3],pub d:[f32;3],pub reach:f32}
pub fn rays(mode:&str)->Vec<Ray>{let mut h=0x873abc14u64;(0..RAY_N).map(|i|{let v=rng(&mut h);let x=(v%46+1)as f32+0.5;let z=((v>>12)%46+1)as f32+0.5;
    if mode=="down_hit"{Ray{o:[x,17.5,z],d:[0.,-1.,0.],reach:5.}}
    else if mode=="outside"{Ray{o:[if i%2==0{-0.5}else{48.5},16.5,z],d:[0.,-1.,0.],reach:5.}}
    else {let dirs=[[1.,0.,0.],[-1.,0.,0.],[0.,1.,0.],[0.,-1.,0.],[0.,0.,1.],[0.,0.,-1.],[0.70710677,0.70710677,0.],[-0.70710677,0.,0.70710677]];Ray{o:[x,((v>>24)%30+1)as f32+0.5,z],d:dirs[(v>>40)as usize%dirs.len()],reach:5.}}
 }).collect()}
pub fn ray_fold(h:u64,x:Option<([i32;3],Option<[i32;3]>)>)->u64{if let Some((b,p))=x{let mut h=fold(h,1);for k in b{h=fold(h,k as u32 as u64)}if let Some(c)=p{h=fold(h,1);for k in c{h=fold(h,k as u32 as u64)}}else{h=fold(h,0)}h}else{fold(h,0)}}
pub fn ray_run(r:&[Ray],mut f:impl FnMut(Ray)->Option<([i32;3],Option<[i32;3]>)>)->(u64,usize){let mut h=0xcbf29ce484222325;let mut n=0;for &ray in r{let v=f(ray);n+=usize::from(v.is_some());h=ray_fold(h,v)}(h,n)}
