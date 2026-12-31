use super::*;
use std::collections::BTreeMap;
fn limits(n:usize,p:usize,bytes:usize)->Limits{Limits{max_payload_bytes:bytes,max_metadata_bytes:8*1024*1024,max_pages:n*(CELLS/p),max_intern_entries:300.min(n*(CELLS/p))}}
fn make(reg:&Registry,n:usize)->Vec<ColdSection>{
    let mut h=0x452ef3bu64;let ids=[0u16,1,2,3,7,72,256,257];
    (0..n).map(|s|{
        let data=if s%5<3{[ids[s%8];CELLS]}else{std::array::from_fn(|i|{
            h=h.wrapping_mul(6364136223846793005).wrapping_add(1);
            if s%2==0{ids[(i/256+s)%8]}else{ids[(h%8)as usize]}
        })};
        ColdSection::encode(reg,reg.fingerprint(),[(s as i32-50)*16,-32,16],&data).unwrap()
    }).collect()
}
fn exact_refs<const P:usize,const N:usize>(w:&Tiles<P,N>){
    let mut counts=vec![0u32;w.pages.len()];
    for s in &w.sections{for &p in &s.pages{counts[p as usize]+=1;}}
    for (i,p) in w.pages.iter().enumerate(){
        assert_eq!(counts[i],p.refs);assert!(p.refs>0);
        if let Some(raw)=p.intern{
            let entry=w.intern.iter().find(|x|x.raw==raw).unwrap();assert_eq!(entry.page,i as u32);assert!(p.cells.iter().all(|v|*v==raw));
        }
    }
    let in_map=w.pages.iter().filter(|p|p.intern.is_some()).count();assert_eq!(in_map,w.intern.len());
    assert!(w.intern.windows(2).all(|a|a[0].raw<a[1].raw));
    let m=w.memory();assert!(m.payload_bytes<=w.limit.max_payload_bytes);assert!(m.metadata_bytes<=w.limit.max_metadata_bytes);assert!(m.pages<=w.limit.max_pages);
}
#[test]fn one_tile_copy_and_unique_intern_removal_exact(){
    let reg=Registry::builtin_only();
    let s=vec![
        ColdSection::encode(&reg,reg.fingerprint(),[0,0,0],&[0;CELLS]).unwrap(),
        ColdSection::encode(&reg,reg.fingerprint(),[16,0,0],&[0;CELLS]).unwrap(),
    ];
    // 16 tiles/section all share one zero page.
    let mut w=Tiles::<256,16>::load(&reg,&s,limits(2,256,2*DENSE_BYTES)).unwrap();
    assert_eq!(w.memory().pages,1);assert_eq!(w.pages[0].refs,32);
    let code=Code::new(&reg,3).unwrap();let air=Code::new(&reg,0).unwrap();
    assert_eq!(w.edit(0,7,air),Ok(false));assert_eq!(w.memory().pages,1);assert_eq!(w.stamp(0).unwrap().revision,0);
    assert_eq!(w.edit(0,7,code),Ok(true));assert_eq!(w.memory().pages,2);assert_eq!(w.stats().copied_bytes,512);
    assert_eq!(w.pages[0].refs,31);assert_eq!(w.get(0,7),Some(3));assert_eq!(w.get(1,7),Some(0));assert_eq!(w.get(0,263),Some(0));
    w.edit(0,8,code).unwrap();assert_eq!(w.memory().pages,2);assert_eq!(w.stats().copies,1);
    w.edit(0,7,air).unwrap();w.edit(0,8,air).unwrap();assert_eq!(w.memory().pages,2);assert_eq!(w.stats().copies,1); // no compaction
    for s in 0..2{for p in 0..16{if(s,p)!=(0,0){w.edit(s,p*256,code).unwrap();}}}
    assert_eq!(w.memory().pages,32);assert_eq!(w.pages[0].refs,1);assert!(w.pages[0].intern.is_none());assert_eq!(w.intern.len(),0);
    exact_refs(&w);
}
#[test]fn cap_bounds_foreign_revision_and_noop_atomic(){
    let reg=Registry::builtin_only();let other=Registry::builtin_only();
    let src=vec![ColdSection::encode(&reg,reg.fingerprint(),[0,0,0],&[0;CELLS]).unwrap()];
    let mut w=Tiles::<256,16>::load(&reg,&src,Limits{max_payload_bytes:512,max_metadata_bytes:4096,max_pages:1,max_intern_entries:1}).unwrap();
    let m=w.memory();let s=w.stamp(0);let stats=w.stats();let code=Code::new(&reg,3).unwrap();
    assert_eq!(w.edit(0,0,code),Err(Error::Budget));assert_eq!(w.memory(),m);assert_eq!(w.stamp(0),s);assert_eq!(w.stats(),stats);
    assert_eq!(w.edit(0,CELLS,code),Err(Error::Bounds));assert_eq!(w.edit(1,0,code),Err(Error::Bounds));
    assert_eq!(w.edit(0,0,Code::new(&other,3).unwrap()),Err(Error::Foreign));
    w.sections[0].revision=u64::MAX;assert_eq!(w.edit(0,0,code),Err(Error::Revision));
    assert_eq!(w.edit(0,0,Code::new(&reg,0).unwrap()),Ok(false));assert_eq!(w.get(0,0),Some(0));assert_eq!(w.memory(),m);
    assert_eq!(w.get(1,0),None);assert_eq!(w.get(0,CELLS),None);assert_eq!(w.get(usize::MAX,usize::MAX),None);
    exact_refs(&w);
    assert!(matches!(Tiles::<256,16>::load(&reg,&src,Limits{max_payload_bytes:512,max_metadata_bytes:0,max_pages:1,max_intern_entries:1}),Err(Error::Budget)));
    assert!(matches!(Tiles::<256,16>::load(&reg,&src,Limits{max_payload_bytes:511,max_metadata_bytes:4096,max_pages:1,max_intern_entries:1}),Err(Error::Budget)));
    assert!(matches!(Tiles::<128,16>::load(&reg,&src,limits(1,128,DENSE_BYTES)),Err(Error::Shape)));
}
#[test]fn intern_capacity_fallback_uses_unique_checked_pages(){
    let reg=Registry::builtin_only();let src=vec![
        ColdSection::encode(&reg,reg.fingerprint(),[0,0,0],&[3;CELLS]).unwrap(),
        ColdSection::encode(&reg,reg.fingerprint(),[16,0,0],&[4;CELLS]).unwrap(),
    ];
    let mut w=Tiles::<1024,4>::load(&reg,&src,Limits{max_payload_bytes:2*DENSE_BYTES,max_metadata_bytes:4096,max_pages:8,max_intern_entries:1}).unwrap();
    assert_eq!(w.memory().pages,5);assert_eq!(w.intern.len(),1);assert_eq!(w.get(0,0),Some(3));assert_eq!(w.get(1,4095),Some(4));
    w.edit(1,1,Code::new(&reg,0).unwrap()).unwrap();assert_eq!(w.memory().pages,5);exact_refs(&w);
    let d=vec![ColdSection::encode(&reg,reg.fingerprint(),[0,0,0],&[3;CELLS]).unwrap(),
       ColdSection::encode(&reg,reg.fingerprint(),[0,0,0],&[3;CELLS]).unwrap()];
    assert!(matches!(Tiles::<256,16>::load(&reg,&d,limits(2,256,2*DENSE_BYTES)),Err(Error::Shape)));
    let foreign=Registry::new(&["native_demo:x"]).unwrap();
    assert!(matches!(Tiles::<256,16>::load(&foreign,&src,limits(2,256,2*DENSE_BYTES)),Err(Error::Foreign)));
}
fn randomized<const P:usize,const N:usize>(reg:&Registry,src:&[ColdSection]){
    let n=src.len();let lim=limits(n,P,n*DENSE_BYTES);
    let mut d=Dense::load(reg,src,lim).unwrap();let mut u=Whole::<true>::load(reg,src,lim).unwrap();let mut t=Tiles::<P,N>::load(reg,src,lim).unwrap();
    // Independent straightforward raw-array and revision oracle.
    let mut expected:Vec<_>=src.iter().map(|s|{let mut a=Box::new([0;CELLS]);s.decode_into(reg,&mut a,DecodePath::Scalar).unwrap();a}).collect();
    let mut rev=vec![0u64;n];let mut rng=0x98ef71a531u64;let ids=[0u16,1,2,3,7,72,256,257];
    let mut ref_counts=BTreeMap::new();ref_counts.insert(t.memory().pages,1usize);
    for _round in 0..60{
        for j in 0..1000{
            rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let s=(rng%n as u64)as usize;let i=((rng>>11)%CELLS as u64)as usize;
            let raw=if j%11==0{expected[s][i]}else{ids[((rng>>31)%8)as usize]};
            let code=Code::new(reg,raw).unwrap();
            let changed=expected[s][i]!=raw;
            if changed{expected[s][i]=raw;rev[s]+=1}
            assert_eq!(d.edit(s,i,code),Ok(changed));assert_eq!(u.edit(s,i,code),Ok(changed));assert_eq!(t.edit(s,i,code),Ok(changed));
            for s in [s,(s+1)%n]{for i in [i,0,CELLS-1]{
                let v=Some(expected[s][i]);assert_eq!(d.get(s,i),v);assert_eq!(u.get(s,i),v);assert_eq!(t.get(s,i),v)
            }}
        }
        exact_refs(&t);
        for s in 0..n{
            let stamp=Stamp{origin:src[s].origin(),revision:rev[s],dirty:rev[s]!=0};
            assert_eq!(d.stamp(s),Some(stamp));assert_eq!(u.stamp(s),Some(stamp));assert_eq!(t.stamp(s),Some(stamp));
            let mut a=[0;CELLS];let mut b=[0;CELLS];let mut c=[0;CELLS];
            d.copy_into(s,&mut a).unwrap();u.copy_into(s,&mut b).unwrap();t.copy_into(s,&mut c).unwrap();
            assert_eq!(&a,&**expected.get(s).unwrap());assert_eq!(a,b);assert_eq!(a,c);
            *ref_counts.entry(t.memory().pages).or_insert(0usize)+=1;
        }
    }
    for s in 0..n{
        let mut a=[0;CELLS];t.copy_into(s,&mut a).unwrap();
        let x=ColdSection::encode(reg,reg.fingerprint(),src[s].origin(),&a).unwrap();
        let y=ColdSection::encode(reg,reg.fingerprint(),src[s].origin(),&expected[s]).unwrap();assert_eq!(x.bytes(),y.bytes());
    }
    assert_eq!(d.stats().changes,t.stats().changes);assert_eq!(u.stats().noops,t.stats().noops);
    assert!(ref_counts.len()>1);
}
#[test]fn randomized_exact_all_page_sizes_dense_uniform_oracle(){
    let reg=Registry::new(&["native_demo:a","native_demo:b"]).unwrap();let src=make(&reg,24);
    randomized::<256,16>(&reg,&src);randomized::<1024,4>(&reg,&src);randomized::<4096,1>(&reg,&src);
}
