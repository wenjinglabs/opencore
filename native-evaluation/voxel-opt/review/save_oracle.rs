// Independent save contract and face-neighbour dirty oracle. No device or GL.
#[path="../../voxel-slice/native/world.rs"] mod old;
#[path="../native/world.rs"] mod new;
fn main(){
 let mut checks=0;
 for seed in [0,1,42,0x45a977c1,u32::MAX]{
  let mut a=old::World::new(seed);let mut b=new::World::new(seed);
  assert_eq!(a.save(),b.save());
  let mut rng=seed as u64|1;
  for _ in 0..2000 {
    rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
    let x=(rng%36)as i32-2;let y=((rng>>8)%28)as i32-2;let z=((rng>>17)%36)as i32-2;let id=((rng>>25)%9)as u8;
    let before:[u64;4]=std::array::from_fn(|i|b.chunk_revision(i).unwrap());
    let changed=a.set(x,y,z,id);assert_eq!(changed,b.set(x,y,z,id));
    let mut expected=before;
    if changed{
      let mut dirty=[false;4];
      for (px,pz) in [(x,z),(x-1,z),(x+1,z),(x,z-1),(x,z+1)]{
        if (0..32).contains(&px)&&(0..32).contains(&pz){dirty[(px/16+2*(pz/16))as usize]=true;}
      }
      for i in 0..4{if dirty[i]{expected[i]=expected[i].wrapping_add(1);}}
    }
    for i in 0..4{assert_eq!(b.chunk_revision(i),Some(expected[i]));}
    if checks%50==0{assert_eq!(a.save(),b.save());let fresh=new::World::load(&a.save()).unwrap();assert_eq!(fresh.save(),a.save());for i in 0..4{assert_eq!(fresh.chunk_revision(i),Some(1));}}
    checks+=1;
  }
  let bytes=a.save();assert_eq!(bytes,b.save());assert_eq!(old::World::load(&b.save()).unwrap().save(),bytes);
  for n in [0,1,12,bytes.len()-1]{assert!(new::World::load(&bytes[..n]).is_err());}
  let mut bad=bytes.clone();bad[211]^=0x80;assert!(new::World::load(&bad).is_err());
 }
 println!("original VXL1 bytes plus exact independent dirty revisions: {checks} random edits across 5 seeds");
}
