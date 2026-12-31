// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code,unused_imports)] #[path="../section-world/world.rs"] mod world;
use world::*;
fn id(v:u8)->StateId{StateId::from_byte(v).unwrap()}
fn add(a:[i32;3],b:[i32;3])->[i32;3]{[a[0]+b[0],a[1]+b[1],a[2]+b[2]]}
fn origin_neighbors(o:Origin)->[Origin;6]{FACE_DIRS.map(|d|add(o,d.map(|x|x*16)))}
fn oracle(w:&SparseWorld,o:Origin)->Exposure{
    let mut n=Exposure::default();
    for y in 0..16{for z in 0..16{for x in 0..16{
        let p=add(o,[x,y,z]);let a=w.get(p).unwrap().unwrap();
        if a.byte()<3{continue}
        for d in FACE_DIRS{
            match w.get(add(p,d)){
                Ok(Some(b)) if b.byte()<3=>n.known_exposed+=1,
                Ok(None)|Err(Error::Coordinate)=>n.unknown_boundary+=1,
                Ok(Some(_))=>{},
                x=>panic!("unexpected error {x:?}"),
            }
        }
    }}}
    n
}
#[test]fn typed_views_all_cells_and_negative_origin(){
    let o=[-32,-16,16];let mut w=SparseWorld::new(2).unwrap();
    w.insert_uniform(o,id(1)).unwrap();
    let v=w.section_view(o).unwrap().unwrap();
    assert!(matches!(v,SectionView::Uniform(x) if x==id(1)));
    let mut output=[id(71);SECTION_CELLS];v.copy_to(&mut output);assert_eq!(output,[id(1);SECTION_CELLS]);
    assert!(w.section_view([0,0,0]).unwrap().is_none());
    assert!(matches!(w.section_view([-1,0,0]),Err(Error::Origin)));
    for i in 0..SECTION_CELLS{
        let p=[(i%16)as i32,(i/256)as i32,((i/16)%16)as i32];
        w.set(add(o,p),id((i%72)as u8)).unwrap();
    }
    let v=w.section_view(o).unwrap().unwrap();assert!(matches!(v,SectionView::Dense(_)));
    assert_eq!(v.at(SECTION_CELLS),None);assert_eq!(v.at(usize::MAX),None);
    assert_eq!(v.at_xyz(0,16,0),None);
    let mut output=[id(0);SECTION_CELLS];v.copy_to(&mut output);
    let mut visited=0;
    v.visit(|i,s|{assert_eq!(i,visited);assert_eq!(s,id((i%72)as u8));assert_eq!(s,output[i]);visited+=1;});
    assert_eq!(visited,SECTION_CELLS);
    for y in 0..16{for z in 0..16{for x in 0..16{
        let i=x+16*z+256*y;assert_eq!(v.at(i),Some(output[i]));
        assert_eq!(v.at_xyz(x,y,z),Some(output[i]));
        assert_eq!(w.get(add(o,[x as i32,y as i32,z as i32])),Ok(Some(output[i])));
    }}}
    w.set(o,id(12)).unwrap(); // succeeds once view no longer used
    assert_eq!(w.section_view(o).unwrap().unwrap().at(0),Some(id(12)));
}
#[test]fn all_six_seams_and_unknown_not_air(){
    let o=[-16,-16,-16];let mut w=SparseWorld::new(8).unwrap();
    assert!(w.section_neighborhood(o).unwrap().is_none());
    w.insert_uniform(o,id(3)).unwrap();
    let n=w.section_neighborhood(o).unwrap().unwrap();assert_eq!(n.exposure(),Exposure{known_exposed:0,unknown_boundary:1536});
    assert_eq!(n.sample([15,4,2]),Ok(Some(id(3))));
    assert_eq!(n.sample([16,4,2]),Ok(None));
    assert_eq!(n.sample([-1,-1,0]),Err(Error::Coordinate));
    assert_eq!(n.sample([16,16,16]),Err(Error::Coordinate));
    assert_eq!(n.sample([i32::MIN,0,0]),Err(Error::Coordinate));
    assert_eq!(n.sample([0,0,17]),Err(Error::Coordinate));
    let adjacent=origin_neighbors(o);
    for (i,&p)in adjacent.iter().enumerate(){w.insert_uniform(p,id((i%3)as u8)).unwrap();}
    let n=w.section_neighborhood(o).unwrap().unwrap();assert_eq!(n.exposure(),Exposure{known_exposed:1536,unknown_boundary:0});
    for (f,d) in FACE_DIRS.into_iter().enumerate(){
        for u in 0..16{for v in 0..16{
            let p=if d[0]!=0{[if d[0]>0{16}else{-1},v,u]}
                else if d[1]!=0{[u,if d[1]>0{16}else{-1},v]}
                else{[u,v,if d[2]>0{16}else{-1}]};
            assert_eq!(n.sample(p),Ok(Some(id((f%3)as u8))));
            assert_eq!(n.sample(p),w.get(add(o,p)));
        }}
    }
    // All six neighbors become mixed; change exact opposite-face cell.
    for d in FACE_DIRS{
        let p=[if d[0]>0{16}else if d[0]<0{-1}else{6},
               if d[1]>0{16}else if d[1]<0{-1}else{7},
               if d[2]>0{16}else if d[2]<0{-1}else{8}];
        w.set(add(o,p),id(71)).unwrap();
    }
    let n=w.section_neighborhood(o).unwrap().unwrap();
    assert_eq!(n.exposure(),Exposure{known_exposed:1530,unknown_boundary:0});
    assert_eq!(n.exposure(),oracle(&w,o));
}
#[test]fn edge_of_world_unknown_not_air(){
    let o=[30_000_000,-30_000_000,0];let mut w=SparseWorld::new(4).unwrap();w.insert_uniform(o,id(3)).unwrap();
    let n=w.section_neighborhood(o).unwrap().unwrap();
    assert_eq!(n.sample([16,0,0]),Ok(None));assert_eq!(n.sample([0,-1,0]),Ok(None));
    assert_eq!(n.exposure(),oracle(&w,o));
    assert!(matches!(w.section_neighborhood([30_000_016,0,0]),Err(Error::Origin)));
}
fn rng(x:&mut u64)->u64{*x^=*x<<13;*x^=*x>>7;*x^=*x<<17;*x}
#[test]fn deterministic_mixed_world_face_oracle_and_reloaded_views(){
    let mut w=SparseWorld::new(27).unwrap();let mut origins=Vec::new();
    let mut state=0xe7239515u64;
    for x in -1i32..2{for y in -1i32..2{for z in -1i32..2{
        let o=[x*16,y*16,z*16];
        if (x+y+z).rem_euclid(5)==0{continue}
        origins.push(o);let v=id((rng(&mut state)%6)as u8);w.insert_uniform(o,v).unwrap();
        if (x+y+z).rem_euclid(3)!=0{
            for _ in 0..1800{let i=(rng(&mut state)%4096)as i32;let p=[i%16,i/256,(i/16)%16];
                w.set(add(o,p),id((rng(&mut state)%72)as u8)).unwrap();}
        }
    }}}
    let bytes=w.save().unwrap();let loaded=SparseWorld::load(&bytes,27,27).unwrap();
    for o in origins{
        let actual=w.section_neighborhood(o).unwrap().unwrap().exposure();
        assert_eq!(actual,oracle(&w,o));assert_eq!(actual,loaded.section_neighborhood(o).unwrap().unwrap().exposure());
        let mut a=[id(0);SECTION_CELLS];let mut b=a;
        w.section_view(o).unwrap().unwrap().copy_to(&mut a);loaded.section_view(o).unwrap().unwrap().copy_to(&mut b);assert_eq!(a,b);
    }
    assert_eq!(loaded.save().unwrap(),bytes);
}
