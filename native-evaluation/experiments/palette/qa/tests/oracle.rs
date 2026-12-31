// Independent flat-vector oracle; integers only, with no external game data.
use crate::paletted::{PalettedContainer as C, PaletteError as E, Strategy as S};

fn verify_reference(c: &C, expected: &[u32]) {
    assert_eq!(expected.len(), c.strategy().entries());
    let mut expanded=vec![u32::MAX; expected.len()];
    c.unpack(&mut expanded);
    assert_eq!(expanded, expected);
    for (i, &val) in expected.iter().enumerate(){assert_eq!(c.get(i),val);}
    // Use every possible two-cell span: specialized in-word + cross-word path.
    for start in 0..expected.len()-1 {
        let mut pair=[u32::MAX;2];
        c.get_run(start, &mut pair);
        assert_eq!(&pair, &expected[start..start+2]);
    }
}
fn verify_roundtrip(c:&C, expected:&[u32]){
    let (bits,pal,w)=c.to_wire();
    let a=C::from_wire(c.strategy(),bits,pal,w.to_vec()).unwrap();
    let p=c.pack(); let b=C::from_packed(c.strategy(),p.palette,p.data.as_deref()).unwrap();
    for cell in [&a,&b]{verify_reference(cell,expected);}
}
#[test]
fn seeded_edits_vs_flat_world() {
    for strat in [S::blocks(16), S::biomes(7)]{
        let mut c=C::new(strat,0);
        let n=strat.entries(); let mut v=vec![0;n];
        let mut rng=0xcafebabe_u32; let mut mix=||{rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;rng};
        for i in 0..16_384 {
            let at=mix() as usize % n;
            let val=mix() % if n==64 {127} else {65535};
            assert_eq!(c.set(at,val),std::mem::replace(&mut v[at],val));
            if [0,1,15,128,1023,4095,16383].contains(&i){
                verify_reference(&c,&v); verify_roundtrip(&c,&v);
            }
        }
    }
}
#[test]
fn independent_cardinality_boundaries(){
    for (s, counts) in [(S::blocks(16),&[1,2,15,16,17,31,32,33,64,65,128,129,256,257,4096][..]),(S::biomes(7),&[1,2,3,4,5,7,8,9,64][..])]{
        for &k in counts {
            let n=s.entries(); let v:Vec<u32>=(0..n).map(|i|(i%k) as u32).collect();
            let c=C::from_values(s,&v);
            verify_reference(&c,&v); verify_roundtrip(&c,&v);
            let bits=if k==1{0}else if n==64&&k<=8{usize::BITS - (k-1).leading_zeros()}else if n==64{7}else if k<=16{4}else if k<=256{usize::BITS-(k-1).leading_zeros()}else{16};
            assert_eq!(c.bits() as u32,bits);
        }
    }
}
#[test]
fn malformed_shape_and_tail(){
    let s=S::blocks(16);
    assert!(matches!(C::from_wire(s,0,vec![],vec![]),Err(E::BadPalette{..})));
    assert!(matches!(C::from_wire(s,5,vec![0;17],vec![0;341]),Err(E::BadStorage{..})));
    assert!(matches!(C::from_packed(s,vec![],None),Err(E::BadPalette{..})));
    assert!(matches!(C::from_packed(s,vec![0,1],None),Err(E::BadStorage{..})));
    // At width 5, 341 full words (12 IDs each) plus four used fields.
    let palette:Vec<_>=(0..17).collect(); let mut words=vec![0;342];
    words[341]=31<<20;
    assert!(C::from_wire(s,5,palette.clone(),words.clone()).is_ok());
    words[341]|=17<<15;
    assert!(matches!(C::from_wire(s,5,palette.clone(),words.clone()),Err(E::BadIndex{index:17,palette:17})));
    assert!(matches!(C::from_packed(s,palette,Some(&words)),Err(E::BadIndex{index:17,palette:17})));
}
