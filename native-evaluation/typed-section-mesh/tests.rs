// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code,unused_imports)]#[path="../section-world/world.rs"]mod world;
mod mesh;mod oracle;
use world::*;use mesh::*;
fn id(v:u8)->StateId{StateId::from_byte(v).unwrap()}
fn uniform(v:u8)->Option<SectionView<'static>>{Some(SectionView::Uniform(id(v)))}
fn n<'a>(c:SectionView<'a>,ns:[Option<SectionView<'a>>;6])->Neighborhood<'a>{Neighborhood{origin:[-16,96,-32],center:c,neighbors:ns}}
fn verify(n:&Neighborhood<'_>)->(Mesh,Mesh){
    let expected=oracle::expected(n);let mut a=Mesh::default();let mut b=Mesh::default();
    build(n,&mut a,false).unwrap();build(n,&mut b,true).unwrap();
    assert_eq!(oracle::actual(&a),expected);assert_eq!(oracle::actual(&b),expected);
    assert!(b.quads.len()<=a.quads.len());(a,b)
}
#[test]fn uniform_seams_and_unknown(){
    let center=SectionView::Uniform(id(3));
    let(a,b)=verify(&n(center,[uniform(0);6]));assert_eq!(a.quads.len(),1536);assert_eq!(b.quads.len(),6);
    let(a,b)=verify(&n(center,[None;6]));assert_eq!(a.quads.len(),0);assert_eq!(b.deferred_count(),1536);
    let mut neighbor=[id(1);4096];neighbor[0]=id(4);
    let(_,b)=verify(&n(center,[uniform(2),uniform(5),Some(SectionView::Dense(&neighbor)),None,None,None]));
    assert_eq!(b.deferred_count(),768);
}
#[test]fn all_supported_log_orientations(){
    let mut cells=[id(0);4096];
    for (i,x)in [3,4,5,6,9,10,11].into_iter().enumerate(){cells[2+2*i+16*3+256*3]=id(x);}
    let(a,b)=verify(&n(SectionView::Dense(&cells),[None;6]));
    assert_eq!(a.quads.len(),42);assert_eq!(b.quads.len(),42);
    for v in 9..=11{
        let roles:Vec<_>=b.quads.iter().filter(|q|q.state()==v).map(|q|q.role()).collect();
        assert_eq!(roles.iter().filter(|&&r|r==2).count(),2);assert_eq!(roles.iter().filter(|&&r|r==1).count(),4);
    }
}
#[test]fn unsupported_transaction_and_relevant_neighbor_only(){
    let mut out=Mesh::default();build(&n(SectionView::Uniform(id(3)),[uniform(0);6]),&mut out,true).unwrap();
    let before=out.quads.clone();let old_deferred=out.deferred;
    for v in 0..72{if matches!(v,0..=6|9..=11){continue}
        assert!(matches!(build(&n(SectionView::Uniform(id(v)),[None;6]),&mut out,true),Err(Unsupported{state,..}) if state==v));
        assert_eq!(out.quads,before);assert_eq!(out.deferred,old_deferred);
    }
    let mut neighbor=[id(0);4096];neighbor[8+16*8+256*8]=id(40);
    let mut center=[id(0);4096];center[15+16*4+256*4]=id(3);
    let mut ns=[None;6];ns[0]=Some(SectionView::Dense(&neighbor));
    verify(&n(SectionView::Dense(&center),ns)); // unrelated neighbor interior ignored (oracle only face access)
    neighbor[16*4+256*4]=id(40);let mut ns=[None;6];ns[0]=Some(SectionView::Dense(&neighbor));
    assert!(build(&n(SectionView::Dense(&center),ns),&mut out,true).is_err());
    assert_eq!(out.quads,before);assert_eq!(out.deferred,old_deferred);
    assert!(build(&n(SectionView::Uniform(id(1)),[uniform(40);6]),&mut out,true).is_ok());assert!(out.quads.is_empty());
}
fn rng(x:&mut u64)->u64{*x^=*x<<13;*x^=*x>>7;*x^=*x<<17;*x}
#[test]fn checkerboard_and_random_all_faces(){
    let mut cells=[id(0);4096];
    for(i,v)in cells.iter_mut().enumerate(){if ((i%16)+(i/256)+(i/16)%16)%2==0{*v=id(6);}}
    let(a,b)=verify(&n(SectionView::Dense(&cells),[uniform(0);6]));assert_eq!(a.quads.len(),12288);assert_eq!(a.quads,b.quads);
    let mut r=0x12345677u64;let ids=[0,1,2,3,4,5,6,9,10,11];
    for _ in 0..12{
        let arrays:[ [StateId;4096];7 ]=std::array::from_fn(|_|std::array::from_fn(|_|id(ids[(rng(&mut r)%10)as usize])));
        let ns=std::array::from_fn(|i|if i%3==0{None}else{Some(SectionView::Dense(&arrays[i+1]))});
        verify(&n(SectionView::Dense(&arrays[0]),ns));
    }
}
#[test]fn sparse_world_real_views_reload_and_edit(){
    let mut w=SparseWorld::new(2).unwrap();
    let o=[-16,96,-32];
    w.insert_uniform(o,id(0)).unwrap();
    w.insert_uniform([0,96,-32],id(2)).unwrap();
    for y in 0..16{for z in 0..16{w.set([-1,y+96,z-32],id(9)).unwrap();}}
    let (_,b)=verify(&w.section_neighborhood(o).unwrap().unwrap());
    let bytes=w.save().unwrap();let loaded=SparseWorld::load(&bytes,2,2).unwrap();
    let (_,c)=verify(&loaded.section_neighborhood(o).unwrap().unwrap());assert_eq!(b,c);
}
