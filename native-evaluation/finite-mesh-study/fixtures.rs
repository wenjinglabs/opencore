// SPDX-License-Identifier: Apache-2.0
use crate::{slots::{Catalog,Approval,PlayableTypedWorld,TypedSlots,BoundMaterial},world::{WIDTH,HEIGHT,DEPTH,Vertex},finite,manifest};
pub fn finite_world(seed:u32)->PlayableTypedWorld{
    let p=finite::demo_pack().unwrap();let c=finite::demo_catalog(&p).unwrap();
    let mut t=TypedSlots::new(c);t.create(1,seed).unwrap();t.into_playable().unwrap()
}
pub fn typed_world(seed:u32,rgb:[u8;3])->PlayableTypedWorld{
    let p=finite::demo_pack().unwrap();let c=Catalog::new(&p,&[Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb}]).unwrap();
    let mut t=TypedSlots::new(c);t.create(1,seed).unwrap();t.into_playable().unwrap()
}
pub fn mats(w:&PlayableTypedWorld)->[BoundMaterial;9]{
    std::array::from_fn(|i|if i<=6{w.catalog().bind_legacy(i as u8).unwrap()}else{
        w.catalog().bind_line(if i==7{"native_demo:amber_tile\tfinish=matte"}else{"native_demo:slate_chunk\tgrade=rough"}).unwrap()
    })
}
fn next(s:&mut u32)->u32{*s^=*s<<13;*s^=*s>>17;*s^=*s<<5;*s}
pub fn fill(w:&mut PlayableTypedWorld,kind:&str,seed:u32){
    if kind=="terrain"{return}
    let m=mats(w);
    if kind=="finite_placed"{
        // One amber (weight2) and two slate (weight1 each), exact finite
        // demo starter budget, original terrain unchanged except these cells.
        for (x,y,z,id) in [(14,16,14,7),(16,16,14,8),(18,16,14,8)]{
            assert!(!w.solid(x,y,z));assert!(w.edit(x,y,z,m[id]).unwrap());
        }
        return
    }
    // Geometry stress only, NOT valid finite stock distribution.
    let mut r=seed^0x456a9821;
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        let q=next(&mut r);
        let id=match kind{
            "empty"=>0,
            "solid"=>1+(q%8)as usize,
            "checker"=>if (x+y+z)%2==0{1+(q%8)as usize}else{0},
            "sparse"=>if q%37==0{1+(q%8)as usize}else{0},
            "dense"=>if q%9==0{0}else{1+(q%8)as usize},
            "mixed"=>(q%9)as usize,
            "boundary"=>if x==0||x==WIDTH-1||y==0||y==HEIGHT-1||z==0||z==DEPTH-1{1+(q%8)as usize}else{if q%67==0{7+(q%2)as usize}else{0}},
            _=>panic!("unknown geometry fixture"),
        };
        w.edit(x,y,z,m[id]).unwrap();
    }}}
}
pub fn exact(a:&[Vertex],b:&[Vertex]){
    assert_eq!(a.len(),b.len());
    for (i,(a,b)) in a.iter().zip(b).enumerate(){
        assert_eq!(a.position.map(f32::to_bits),b.position.map(f32::to_bits),"position {i}");
        assert_eq!(a.color.map(f32::to_bits),b.color.map(f32::to_bits),"color {i}");
    }
}
pub fn ten_world()->PlayableTypedWorld{
    let d=include_str!("../native-mod-manifest/samples/native-demo.nmod");
    let extra="NMOD1\textra\t1.0.0\nblock\textra:tile\tstorage_only\nstate\textra:tile\n";
    let p=manifest::assemble(&[d,extra]).unwrap();
    let c=Catalog::new(&p,&[
      Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[230,141,47]},
      Approval{canonical:"native_demo:slate_chunk\tgrade=rough",rgb:[73,91,109]},
      Approval{canonical:"extra:tile",rgb:[1,2,3]},
    ]).unwrap();
    let mut t=TypedSlots::new(c);t.create(1,1).unwrap();t.into_playable().unwrap()
}
pub fn foreign_world()->PlayableTypedWorld{
    let p=finite::demo_pack().unwrap();let c=Catalog::new(&p,&[
      Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[1,2,3]},
      Approval{canonical:"native_demo:slate_chunk\tgrade=rough",rgb:[73,91,109]},
    ]).unwrap();
    let mut t=TypedSlots::new(c);t.create(1,1).unwrap();t.into_playable().unwrap()
}
