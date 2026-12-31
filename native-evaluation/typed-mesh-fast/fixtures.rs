// SPDX-License-Identifier: Apache-2.0
//! Host fixtures use actual fixed approved typed runtime and durable create/load.
use crate::{typed_runtime::{self,Active},slots::BoundMaterial,world::{WIDTH,HEIGHT,DEPTH}};
use std::{fs,path::{Path,PathBuf},os::unix::fs::PermissionsExt,sync::atomic::{AtomicU64,Ordering}};
static NEXT:AtomicU64=AtomicU64::new(1);
pub struct Temp{path:PathBuf}
impl Temp{
    pub fn new(root:&Path)->Self{
        let n=NEXT.fetch_add(1,Ordering::Relaxed);
        let path=root.join(format!("typed-fixture-{}-{n}",std::process::id()));
        fs::create_dir(&path).unwrap();fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();Self{path}
    }
    pub fn active(&self,seed:u32)->Active{
        typed_runtime::create(&self.path,1,seed).unwrap();
        Active::load(&self.path,1,1).unwrap()
    }
}
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.path);}}
pub fn materials(a:&Active)->[BoundMaterial;8]{
    std::array::from_fn(|i|if i<=6{a.game.world.catalog().bind_legacy(i as u8).unwrap()}else{a.game.world.catalog().bind_line("native_demo:amber_tile\tfinish=matte").unwrap()})
}
fn next(r:&mut u32)->u32{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;*r}
pub fn fill(a:&mut Active,case:&str,seed:u32){
    if case=="terrain"{return}
    let m=materials(a);let mut rng=0x5ea4_87d1u32^seed;
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        let q=next(&mut rng);
        let id=match case{
            "empty"=>0,
            "solid"=>1+(q%7)as usize,
            "checker"=>if ((x+y+z)&1)==0{1+(q%7)as usize}else{0},
            "sparse"=>if q%37==0{1+(q%7)as usize}else{0},
            "dense"=>if q%9==0{0}else{1+(q%7)as usize},
            "mixed"=>q as usize%8,
            "boundary"=>if x==0||x==WIDTH-1||z==0||z==DEPTH-1||y==0||y==HEIGHT-1{1+(q%7)as usize}else{if q%67==0{7}else{0}},
            _=>panic!("unknown fixture {case}")
        };
        a.game.world.edit(x,y,z,m[id]).unwrap();
    }}}
}
