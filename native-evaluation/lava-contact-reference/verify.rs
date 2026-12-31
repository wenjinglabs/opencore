// SPDX-License-Identifier: Apache-2.0
mod contact;
use contact::*;
fn fixture(shape:Shape,cells:&mut[Cell],x:usize,y:usize,z:usize){
    for xx in [x,x+1]{
        for yy in [y-1,y+1]{cells[shape.index(xx,yy,z).unwrap()]=Cell::Stone;}
        for zz in [z-1,z+1]{cells[shape.index(xx,y,zz).unwrap()]=Cell::Stone;}
    }
    for xx in [x-1,x+2]{cells[shape.index(xx,y,z).unwrap()]=Cell::Stone;}
    cells[shape.index(x,y,z).unwrap()]=Cell::Stone;
    cells[shape.index(x+1,y,z).unwrap()]=Cell::WaterSource;
}
fn main(){
    let mut cases=0;let mut total=0;
    for side in [5,8,16,32,64]{
        let sh=Shape::new(side,side,side).unwrap();let mut input=vec![Cell::Air;sh.count()];
        let mut ops=Vec::new();
        for y in (1..side-1).step_by(3){for z in (1..side-1).step_by(3){for x in (1..side-2).step_by(4){
            if ops.len()>=4096{break}
            fixture(sh,&mut input,x,y,z);
            ops.push(Place{at:sh.index(x,y,z).unwrap(),lava:if (x+y+z)%2==0{Lava::Source}else{Lava::Level1}});
        }}}
        let old=input.clone();let mut expected=old.clone();let mut counts=Products::default();
        for op in &ops{expected[op.at]=match op.lava{Lava::Source=>{counts.obsidian+=1;Cell::Obsidian},Lava::Level1=>{counts.cobblestone+=1;Cell::Cobblestone}}}
        assert_eq!(apply(sh,&mut input,&ops),Ok(counts));assert_eq!(input,expected);total+=ops.len();cases+=1;
        assert_eq!(apply(sh,&mut input,&ops),Err(Fault::State));assert_eq!(input,expected);cases+=1;
        // Refuse malformed batch without changing even valid earlier targets.
        for q in [Cell::Air,Cell::Unknown,Cell::Obsidian,Cell::WaterSource]{
            let mut invalid=old.clone();let last=ops.last().unwrap().at;invalid[last-1]=q;let before=invalid.clone();
            assert_eq!(apply(sh,&mut invalid,&ops),Err(Fault::Unsupported));assert_eq!(invalid,before);cases+=1;
        }
        let mut bad=ops.clone();bad.push(*ops.last().unwrap());let mut c=old.clone();
        assert!(apply(sh,&mut c,&bad).is_err());assert_eq!(c,old);cases+=1;
    }
    // Explicit changed pair fixture, same exact source and level1 result.
    let sh=Shape::new(16,3,16).unwrap();let mut g=vec![Cell::Air;sh.count()];
    fixture(sh,&mut g,8,1,4);fixture(sh,&mut g,8,1,12);
    let x=sh.index(8,1,4).unwrap();let y=sh.index(8,1,12).unwrap();
    assert_eq!(apply(sh,&mut g,&[Place{at:x,lava:Lava::Source},Place{at:y,lava:Lava::Level1}]),Ok(Products{obsidian:1,cobblestone:1}));
    assert_eq!(g[x],Cell::Obsidian);assert_eq!(g[y],Cell::Cobblestone);
    assert_eq!(g[x+1],Cell::WaterSource);assert_eq!(g[y+1],Cell::WaterSource);
    println!("PASS {cases} atomic batch fixtures / {total} accepted sealed contact placements plus exact actual authored two-product fixture; not general fluid simulation");
}
