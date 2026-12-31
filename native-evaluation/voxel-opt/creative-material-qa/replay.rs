// SPDX-License-Identifier: Apache-2.0
//! Exact replay against immutable pre-palette Game; independent directed edits.
#[path="../native/world.rs"] mod world;
mod baseline{include!(env!("MATERIAL_BASELINE_GAME"));pub fn vertical(g:&Game)->f32{g.vertical}}
mod candidate{include!(env!("MATERIAL_CANDIDATE_GAME"));pub fn vertical(g:&Game)->f32{g.vertical}}
use world::{World,WIDTH,HEIGHT,DEPTH};
fn flat(seed:u32,target:bool)->World{
    let mut w=World::new(seed);
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        w.set(x,y,z,if y==0{1}else{0});
    }}}
    if target{assert!(w.set(16,2,13,3));}
    w
}
fn material_gate(){
    for id in 1..=6{
        let mut g=candidate::Game::new(9);g.replace_world(flat(9,true));g.pitch=0.;
        assert_eq!(g.material(),1);
        let before=g.world.save();let r=g.world.revision();
        assert!(g.select_material(id));assert_eq!(g.material(),id as u8);
        assert_eq!(g.world.revision(),r);assert_eq!(g.world.save(),before);
        for bad in [i32::MIN,-257,-1,0,7,255,256,257,i32::MAX]{
            assert!(!g.select_material(bad));assert_eq!(g.material(),id as u8);
            assert_eq!(g.world.revision(),r);assert_eq!(g.world.save(),before);
        }
        g.step(0.,0.,0.,0.,0.,2);
        assert_eq!(g.world.get(16,2,14),id as u8);assert_eq!(g.world.revision(),r+1);
        let placed=g.world.save();
        let loaded=World::load(&placed).unwrap();assert_eq!(loaded.get(16,2,14),id as u8);
        g.replace_world(loaded);assert_eq!(g.material(),id as u8);assert_eq!(g.world.save(),placed);
        g.pitch=0.;
        // Remove wins if both action bits are pulsed, independent of selection.
        g.step(0.,0.,0.,0.,0.,3);assert_eq!(g.world.get(16,2,14),0);assert_eq!(g.world.get(16,2,13),3);
        g.replace_world(flat(9,false));g.pitch=0.;
        let empty=g.world.save();g.step(0.,0.,0.,0.,0.,2);assert_eq!(g.world.save(),empty,"no hit no place");
        assert!(g.world.set(16,2,15,2));let near=g.world.save();
        g.step(0.,0.,0.,0.,0.,2);assert_eq!(g.world.save(),near,"player overlap no place");
    }
    println!("PASS material gate six valid ids, 54 invalid selections, all exact save/reload, remove priority/no-hit/overlap");
}
fn same(a:&baseline::Game,b:&candidate::Game,aspect:f32){
    assert_eq!(a.position.map(f32::to_bits),b.position.map(f32::to_bits));
    assert_eq!(a.yaw.to_bits(),b.yaw.to_bits());assert_eq!(a.pitch.to_bits(),b.pitch.to_bits());
    assert_eq!(baseline::vertical(a).to_bits(),candidate::vertical(b).to_bits());
    assert_eq!(a.view_projection(aspect).map(f32::to_bits),b.view_projection(aspect).map(f32::to_bits));
    assert_eq!(a.world.mesh_blocks(),b.world.mesh_blocks());
    assert_eq!(a.world.revision(),b.world.revision());
    for i in 0..4{assert_eq!(a.world.chunk_revision(i),b.world.chunk_revision(i))}
    assert_eq!(b.material(),1);
}
fn next(r:&mut u32)->u32{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;*r}
fn signed(r:&mut u32)->f32{(next(r)%4097)as f32/2048.-1.}
fn main(){
    material_gate();
    println!("host Game logical struct size: baseline {} B, candidate {} B (not process RSS)",std::mem::size_of::<baseline::Game>(),std::mem::size_of::<candidate::Game>());
    let mut placed=0u64;let mut removed=0u64;let mut saves=0;let mut steps=0;
    for seed in 1u32..=8{
        let mut r=0x2c59_721bu32^seed;
        let mut a=baseline::Game::new(seed);let mut b=candidate::Game::new(seed);
        for i in 0..12500{
            // Re-enter known action scene at intervals, or re-load exact VXL bytes.
            if i%2500==0{
                a.replace_world(flat(seed,true));b.replace_world(flat(seed,true));a.pitch=0.;b.pitch=0.;
            }else if i%997==0{
                let old=a.world.save();assert_eq!(old,b.world.save());saves+=1;
                a.replace_world(World::load(&old).unwrap());b.replace_world(World::load(&old).unwrap());
            }
            let q=next(&mut r);
            let (dt,s,f,lx,ly,act)=if i%2500==0{(0.,0.,0.,0.,0.,2)}
                else if i%2500==1{(0.,0.,0.,0.,0.,3)}
                else{
                    let dt=[0.,0.0083,0.0167,0.05,0.1,0.25,f32::NAN][(q as usize)%7];
                    let s=signed(&mut r);let f=signed(&mut r);
                    let lx=if q%101==0{f32::INFINITY}else{signed(&mut r)*0.5};
                    let ly=if q%127==0{f32::NAN}else{signed(&mut r)*0.4};
                    (dt,s,f,lx,ly,q>>13&7)
                };
            let revision=a.world.revision();
            a.step(dt,s,f,lx,ly,act);b.step(dt,s,f,lx,ly,act);
            same(&a,&b,if q%113==0{f32::NAN}else{0.2+(q%600)as f32/100.});
            if a.world.revision()!=revision{
                if act&1!=0{removed+=1}else if act&2!=0{placed+=1}else{panic!("world mutation without action")}
            }
            if i%64==0||i==12499{assert_eq!(a.world.save(),b.world.save());saves+=1;}
            steps+=1;
        }
    }
    assert!(placed>0&&removed>0);
    println!("PASS default replay {steps} steps bit-exact controls/position/vertical/yaw/pitch/matrix/all voxels/revisions; {saves} VXL comparisons; {placed} placements,{removed} removals");
}
