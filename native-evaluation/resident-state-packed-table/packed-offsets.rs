// Generated mechanically from pinned exact 115 canonical builtin strings.
// Plain immutable ASCII text and monotone u16 offsets; no pointer table.
// Each exact slice, count, bounds and ASCII invariant checked.
const BUILTIN_TEXT:&str=include_str!("packed-text.txt");
const BUILTIN_OFFSETS:[u16;BUILTIN_COUNT as usize+1]=[
    0,13,31,49,64,78,92,115,148,180,204,228,
    252,318,383,448,512,578,643,708,772,838,903,968,
    1032,1098,1163,1228,1292,1358,1423,1488,1552,1618,1683,1748,
    1812,1878,1943,2008,2072,2125,2177,2229,2280,2333,2385,2437,
    2488,2540,2591,2642,2692,2744,2795,2846,2896,2951,3005,3059,
    3112,3167,3221,3275,3328,3351,3374,3397,3420,3443,3466,3489,
    3512,3535,3558,3581,3604,3627,3650,3673,3696,3769,3842,3915,
    3988,4061,4134,4207,4280,4353,4426,4500,4574,4648,4722,4796,
    4870,4943,5016,5089,5162,5235,5308,5381,5454,5527,5600,5674,
    5748,5822,5896,5970,6044,6077,6109,6133,
];
const _:()={
    assert!(BUILTIN_TEXT.len()==6133);
    assert!(BUILTIN_OFFSETS[0]==0);
    assert!(BUILTIN_OFFSETS[BUILTIN_COUNT as usize]as usize==BUILTIN_TEXT.len());
    let mut i=0;
    while i<BUILTIN_COUNT as usize{
        assert!(BUILTIN_OFFSETS[i]<BUILTIN_OFFSETS[i+1]);
        i+=1;
    }
    let b=BUILTIN_TEXT.as_bytes();i=0;
    while i<b.len(){assert!(b[i]<128);i+=1;}
};
#[inline]fn builtin_canonical(raw:u16)->Option<&'static str>{
    let i=usize::from(raw);
    if i>=usize::from(BUILTIN_COUNT){return None}
    // Exact checked str slicing; every offset is monotone, total end
    // and ASCII boundaries proven above. No unchecked UTF-8 conversion.
    BUILTIN_TEXT.get(usize::from(BUILTIN_OFFSETS[i])..usize::from(BUILTIN_OFFSETS[i+1]))
}
