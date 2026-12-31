// SPDX-License-Identifier: Apache-2.0
use crate::world::{World,WIDTH,HEIGHT,DEPTH};
pub const CASES:[&str;6]=["idle","flat_walk","wall_jump","terrain_mixed","touch_edit","touch_miss"];
#[derive(Clone,Copy)]
pub struct Control{pub dt:f32,pub s:f32,pub f:f32,pub x:f32,pub y:f32,pub action:u32}
pub struct Fixture{pub save:Vec<u8>,pub pose:Option<([f32;3],f32,f32)>}
fn floor(mut w:World)->World{
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w.set(x,y,z,if y==0{1}else{0});}}}
    w
}
pub fn fixture(case:&str)->Fixture{
    let mut w=World::new(0x45a9_77c1);
    let pose=match case{
        "idle"|"terrain_mixed"=>None,
        "flat_walk"=>{w=floor(w);Some(([16.5,1.01,16.5],0.,0.))}
        "wall_jump"=>{
            w=floor(w);
            for y in 1..6{for q in 11..22{
                w.set(q,y,11,3);w.set(q,y,21,3);w.set(11,y,q,3);w.set(21,y,q,3);
            }}
            Some(([16.5,1.01,16.5],0.,0.))
        }
        "touch_edit"=>{
            w=floor(w);
            // Eye at y=2.63,z=16.5. Fixed opaque target at z=13,
            // alternating place into z=14 and remove it on next pulse.
            w.set(16,2,13,3);Some(([16.5,1.01,16.5],0.,0.))
        }
        "touch_miss"=>{w=floor(w);Some(([16.5,1.01,16.5],0.,1.54))}
        _=>panic!("case")
    };
    Fixture{save:w.save(),pose}
}
fn rnd(s:&mut u64)->u32{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;(*s>>16)as u32}
pub fn route(case:&str,n:usize)->Vec<Control>{
    let mut rng=0xed32cc04ad7bu64;
    (0..n).map(|i|{
        let dt=[1./60.,1./120.,1./60.,1./30.][i%4];
        match case{
            "idle"=>Control{dt,s:0.,f:0.,x:0.,y:0.,action:0},
            "flat_walk"=>Control{dt,s:0.,f:1.,x:if i>0&&i%120==0{std::f32::consts::FRAC_PI_2}else{0.},y:0.,action:0},
            "wall_jump"=>Control{dt,s:if (i/500)%2==0{0.25}else{-0.25},f:1.,
                x:if i>0&&i%500==0{std::f32::consts::FRAC_PI_2}else{0.},
                y:0.,action:if i%180==0{4}else{0}},
            "terrain_mixed"=>{
                // Retain realistic continuous motion while introducing varied yaw,
                // jump/edit pulses and occasional extreme finite/nonfinite controls.
                let v=rnd(&mut rng);
                Control{dt:if i%997==0{0.1}else{dt},s:[-0.5,0.,0.5][(i/130)%3],f:if i%430<340{1.}else{-0.35},
                    x:if i%97==0{((v%1400)as f32-700.)/500.}else{0.},
                    y:if i%151==0{((v%240)as f32-120.)/400.}else{0.},
                    action:(if i%197==0{4}else{0})|(if i%211==0{1}else if i%317==0{2}else{0})}
            }
            "touch_edit"=>Control{dt:0.,s:0.,f:0.,x:0.,y:0.,action:if i%2==0{2}else{1}},
            "touch_miss"=>Control{dt:0.,s:0.,f:0.,x:if i%16==0{0.2}else{0.},y:0.,action:if i%2==0{1}else{2}},
            _=>panic!("case")
        }
    }).collect()
}
