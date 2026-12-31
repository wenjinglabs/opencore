// SPDX-License-Identifier: Apache-2.0
#[path="storage.rs"] mod storage;
use storage::*;
fn assert_exact(s:&Section,d:&[StateId;CELLS]){
    let mut out=[0;CELLS];s.copy_into(&mut out);assert_eq!(&out,d);
    for (i,&v) in d.iter().enumerate(){assert_eq!(s.get(i),Some(v));}
    assert_eq!(s.get(CELLS),None);assert_eq!(s.get(usize::MAX),None);
    assert!(s.promotion_peak_bytes()>=s.resident_bytes());
}
fn rng(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
#[test]fn widths_and_exact_promotion(){
    let mut s=Section::uniform(u32::MAX);let mut d=[u32::MAX;CELLS];
    assert_eq!(s.mode(),Mode::Uniform);assert_eq!(s.resident_bytes(),0);
    for i in 0..64{
        let id=100_000+i as u32*33_333;
        assert!(s.set(i,id));d[i]=id;
        let n=i+2;let expected=match n{2=>Mode::Packed(1),3..=4=>Mode::Packed(2),5..=16=>Mode::Packed(4),17..=64=>Mode::Packed(8),_=>Mode::Dense};
        assert_eq!(s.mode(),expected);
        assert_exact(&s,&d);
    }
    assert_eq!(s.resident_bytes(),16384);
    assert_eq!(s.promotion_peak_bytes(),16384+4096+64*8);
    assert!(!s.compact_when_cold());
    for i in 0..CELLS{let v=7;assert_eq!(s.set(i,v),d[i]!=v);d[i]=v;}
    assert_eq!(s.mode(),Mode::Dense);assert!(s.compact_when_cold());assert_eq!(s.mode(),Mode::Uniform);
    assert_exact(&s,&d);
}
#[test]fn palette_churn_and_noops(){
    let mut s=Section::uniform(99);let mut d=[99;CELLS];
    for n in 0..10_000u32{
        let i=(n as usize*73)%CELLS;
        let v=u32::MAX-n;
        assert!(s.set(i,v));d[i]=v;
        let cap=s.resident_bytes();let t=s.transitions();
        assert!(!s.set(i,v));assert!(!s.set(usize::MAX,0));
        assert_eq!(s.resident_bytes(),cap);assert_eq!(s.transitions(),t);
        assert!(s.set(i,99));d[i]=99;
        assert_eq!(s.mode(),Mode::Packed(1));
        if n%251==0{assert_exact(&s,&d)}
    }
    assert!(s.compact_when_cold());assert_eq!(s.mode(),Mode::Uniform);
    assert_exact(&s,&d)
}
#[test]fn cross_word_and_section_order(){
    for n in [1,2,3,4,5,16,17,64,65,257,4096]{
        let mut d=[0;CELLS];for (i,p) in d.iter_mut().enumerate(){*p=(i%n)as u32*99_321;}
        let mut s=Section::from_cells(&d);assert_exact(&s,&d);
        for y in 0..16{for z in 0..16{for x in 0..16{assert_eq!(s.get_xyz(x,y,z),Some(d[x+16*z+256*y]));}}}
        assert_eq!(s.get_xyz(0,16,0),None);
        for i in [0,1,7,8,15,16,31,32,63,64,127,128,255,256,4095]{
            assert!(s.set(i,u32::MAX));d[i]=u32::MAX;assert_exact(&s,&d);
        }
    }
}
#[test]fn controlled_hysteresis_and_copy_roundtrip(){
    let mut d=[42;CELLS];for (i,p) in d.iter_mut().take(13).enumerate(){*p=0x80000000+i as u32;}
    let mut s=Section::from_cells(&d);
    assert_eq!(s.mode(),Mode::Packed(4));assert!(s.pin_hot_dense());
    assert_eq!(s.mode(),Mode::Dense);
    assert!(!s.pin_hot_dense());assert_exact(&s,&d);
    assert!(s.compact_when_cold());assert_eq!(s.mode(),Mode::Packed(4));
    assert!(!s.compact_when_cold());assert_exact(&s,&d);
    // Logical-copy reload only (no file format in this experiment).
    let mut out=[0;CELLS];s.copy_into(&mut out);assert_exact(&Section::from_cells(&out),&d);
}
#[test]fn every_cell_mutation_oracle(){
    let mut r=0x98765432_u64;
    for n in [1,2,5,16,64,65,4096]{
        let mut d=[0;CELLS];for (i,x) in d.iter_mut().enumerate(){*x=(i%n)as u32*77_927;}
        let mut s=Section::from_cells(&d);
        for step in 0..1400{
            let i=(rng(&mut r) as usize)%CELLS;
            let id=if step%7==0 {u32::MAX-(step as u32)} else {((rng(&mut r)%n as u64)as u32)*77_927};
            assert_eq!(s.set(i,id),d[i]!=id);d[i]=id;
            if step%149==0{let _=s.compact_when_cold();}
            if step%313==0{let _=s.pin_hot_dense();}
            assert_exact(&s,&d);
        }
    }
}
#[test]fn full_u32_extremes_and_reusing_existing_slots(){
    let mut d=[u32::MAX;CELLS];let mut s=Section::uniform(u32::MAX);
    for (i,id) in [0,u32::MIN,1,0x80000000,u32::MAX-1,u32::MAX,0].into_iter().enumerate(){
        assert_eq!(s.set(i,id),d[i]!=id);d[i]=id;assert_exact(&s,&d)
    }
    let mut b=DenseBaseline::from_cells(&d);
    assert_eq!(b.resident_bytes(),16384);assert!(!b.set(CELLS,0));assert_eq!(b.get(CELLS),None);
    assert!(b.set(0,123));let mut out=[0;CELLS];b.copy_into(&mut out);assert_eq!(out[0],123)
}

#[test]fn dominant_nonzero_slot_and_direct_dense_borrow(){
    let mut d=[1;CELLS];let mut s=Section::uniform(1);
    for i in 0..CELLS-11{assert!(s.set(i,99));d[i]=99;}
    assert_eq!(s.mode(),Mode::Packed(1));assert_exact(&s,&d);
    assert!(s.dense_cells_mut().is_none());assert!(s.pin_hot_dense());
    {let hot=s.dense_cells_mut().unwrap();for i in 0..CELLS {hot[i]=if i%17==0{u32::MAX}else{9};d[i]=hot[i];}}
    assert_exact(&s,&d);assert!(s.compact_when_cold());assert_exact(&s,&d);
}
