#[path="../../native/world.rs"]mod world;
use world::World;
fn main(){
 for seed in [0u32,1,0x80000000,0xffffffff,0x4e918b21]{
  let mut w=World::new(seed);
  let mut occupied=0;for y in 0..24{for z in 0..32{for x in 0..32{
    let state=((x+3*y+5*z+seed as i32).rem_euclid(7))as u8;w.set(x,y,z,state);occupied+=usize::from(state!=0);
  }}}
  let b=w.save();assert!(World::load(&b).is_ok());
  std::fs::write(std::env::args().nth(1).expect("fixture directory") + &format!("/{seed}-{occupied}.vxl"),b).unwrap();
 }
}
