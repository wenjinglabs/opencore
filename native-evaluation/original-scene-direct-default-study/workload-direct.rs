// Three actual complete renderer routes; only CPU-only author input varies.
const REPS:usize=6;
const PAIRS:usize=8;
fn fold(h:u64,v:u64)->u64{(h^v).wrapping_mul(0x100000001b3)}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]struct CpuWork{steps:u64,looks:u64,jumps:u64,rays:u64,hits:u64,ray_digest:u64,pose_digest:u64}
fn pose_digest(e:&impl Engine)->u64{let mut h=0xcbf29ce484222325;for v in e.pose(){h=fold(h,v.to_bits()as u64)}for v in e.global(){h=fold(h,v.to_bits())}h=fold(h,e.revision());fold(h,e.epoch())}
fn ray_digest(h:u64,r:Option<([i32;3],Option<[i32;3]>)>)->u64{if let Some((b,p))=r{let mut q=fold(h,1);for x in b{q=fold(q,x as u32 as u64)}if let Some(c)=p{q=fold(q,1);for x in c{q=fold(q,x as u32 as u64)}}else{q=fold(q,0)}q}else{fold(h,0)}}
fn start_pose(profile:&str)->[f32;3]{if profile=="contact"{[47.5,25.5,28.5]}else{[24.5,16.001,28.5]}}
fn center()->Center{Center{x:-2,layer:-4,z:0}}
fn cpu_scene(e:&mut impl Engine,profile:&str,i:usize)->CpuWork{
 let mut w=CpuWork{ray_digest:0xcbf29ce484222325,..Default::default()};
 match profile{
  "static"=>{},
  "mixed"=>{
    let s=[0.4,-0.65,0.9,-0.2][i%4];let f=[0.3,0.7,-0.55,0.2,-0.4][i%5];
    e.look(0.012-((i%3)as f32)*0.007,if i%2==0{0.002}else{-0.003});w.looks=1;
    if i%6==0{e.jump(0.066,s,f);w.jumps=1}else{e.step(0.05,s,f);w.steps=1;}
    let p=e.pose();let (sy,cy)=p[3].sin_cos();let(sp,cp)=p[4].sin_cos();let o=[p[0],p[1]+1.62,p[2]];
    for d in [[sy*cp,sp,-cy*cp],[0.,-1.,0.]]{let v=e.ray(o,d,5.);w.rays+=1;w.hits+=u64::from(v.is_some());w.ray_digest=ray_digest(w.ray_digest,v);}
  },
  "contact"=>{
    let f=if(i/6)%2==0{0.18}else{-0.18};if i%3==0{e.jump(0.1,1.,f);w.jumps=1}else{e.step(0.1,1.,f);w.steps=1}
    let p=e.pose();let o=[p[0],p[1]+1.62,p[2]];for d in [[1.,0.,0.],[0.,-1.,0.]]{let v=e.ray(o,d,5.);w.rays+=1;w.hits+=u64::from(v.is_some());w.ray_digest=ray_digest(w.ray_digest,v);}
  },_=>panic!()
 }
 w.pose_digest=pose_digest(e);w
}
