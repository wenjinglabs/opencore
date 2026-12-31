// SPDX-License-Identifier: Apache-2.0
#[path="../voxel-opt/native/world.rs"]mod world;
#[path="baseline.rs"]mod a;
#[path="candidate.rs"]mod b;
use world::World;
fn rng(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn unit(r:&mut u64)->f32{(rng(r)>>32)as u32 as f32/(u32::MAX as f32)}
fn near(x:f32,k:i32)->f32{
 if x>0.{f32::from_bits((x.to_bits()as i64+k as i64).clamp(0,u32::MAX as i64)as u32)}
 else{x+k as f32*1e-7}
}
fn fixtures(mode:u32)->Vec<u8>{
 let mut w=World::new(0x9fa23c1b+mode);let mut r=0x876af3+mode as u64;
 for y in 0..24{for z in 0..32{for x in 0..32{
  let v=match mode{0=>w.get(x,y,z),1=>if y==0{1}else{0},2=>if x%3==0&&y<10{2}else{0},3=>if y%2==0&&x%2==0{3}else{0},4=>if rng(&mut r)%7==0{(rng(&mut r)%6+1)as u8}else{0},5=>if(x+y+z)%2==0{1}else{0},_=>0};w.set(x,y,z,v);
 }}}
 w.save()
}
fn main(){
 let mut r=0x721acb3f983;
 let(mut probes,mut steps,mut state_checks)=(0u64,0u64,0u64);
 for mode in 0..7{
    let bytes=fixtures(mode);let mut aa=a::Game::new(0);let mut bb=b::Game::new(0);
    aa.replace_world(World::load(&bytes).unwrap());bb.replace_world(World::load(&bytes).unwrap());
    // Exact ULP grazing around wall, floor, sky limits and every voxel
    // face/corner; preserve float operations including signed zero.
    for j in 0..100000u64{
       let axis=(rng(&mut r)%3)as usize;
       let mut p=[unit(&mut r)*32.,unit(&mut r)*28.,unit(&mut r)*32.];
       if j%2==0{
         let base=if axis==1{(rng(&mut r)%29)as f32}else{(rng(&mut r)%33)as f32};
         let choices=[base,base+0.29,base-0.29,base+0.0001,base-0.0001,base-1.78+0.0001];
         p[axis]=near(choices[(rng(&mut r)%choices.len()as u64)as usize],(rng(&mut r)%9)as i32-4);
       }
       if j%17==0{p[0]=near(0.29,(rng(&mut r)%7)as i32-3);}
       if j%19==0{p[2]=near(31.71,(rng(&mut r)%7)as i32-3);}
       if j%23==0{p[1]=near(0.,(rng(&mut r)%7)as i32-3);}
       if j%29==0{p[1]=near(28.,(rng(&mut r)%7)as i32-3);}
       aa.position=p;bb.position=p;
       let amount=match j%11{0=>0.,1=>-0.,2=>f32::from_bits(1),3=>-f32::from_bits(1),4=>(unit(&mut r)-0.5)*64.,_=> (unit(&mut r)-0.5)*0.5};
       assert_eq!(a::probe_collides(&aa.world,p),b::probe_collides(&bb.world,p));
       assert_eq!(aa.probe_move_axis(axis,amount),bb.probe_move_axis(axis,amount),"collision diff at {p:?} axis{axis} amount{amount}");
       assert_eq!(aa.probe_state(),bb.probe_state(),"state diff at {p:?} axis{axis} amount{amount}");
       probes+=1;
    }
    // World action/physics route with frequent wall, crouch absent, jumping,
    // view rotations, dt extremes and nonfinite controls (normal path finite()).
    aa.replace_world(World::load(&bytes).unwrap());bb.replace_world(World::load(&bytes).unwrap());
    let mut last_revision=aa.world.revision();
    for j in 0..50000 {
       let vals:[f32;5]=std::array::from_fn(|k|{
          if j%541==k{f32::NAN}else if j%613==k{f32::INFINITY}else{if k==0{(unit(&mut r)-0.1)*0.12}else{(unit(&mut r)-0.5)*2.2}}
       });
       let act=if j%3==0{(rng(&mut r)%8)as u32}else{0};
       aa.step(vals[0],vals[1],vals[2],vals[3],vals[4],act);bb.step(vals[0],vals[1],vals[2],vals[3],vals[4],act);
       assert_eq!(aa.probe_state(),bb.probe_state());assert_eq!(aa.world.revision(),bb.world.revision());
       let aspect=if j%271==0{0.}else{0.5+unit(&mut r)*2.};
       assert_eq!(aa.view_projection(aspect).map(f32::to_bits),bb.view_projection(aspect).map(f32::to_bits));
       if j%113==0||aa.world.revision()!=last_revision{assert_eq!(aa.world.save(),bb.world.save());state_checks+=1;last_revision=aa.world.revision();}
       steps+=1;
    }
 }
 println!("PASS {probes} independent axis/ULP collision probes; {steps} full action/physics steps bit-exact positions/angles/vertical/matrix; {state_checks} exact saved state comparisons");
}
