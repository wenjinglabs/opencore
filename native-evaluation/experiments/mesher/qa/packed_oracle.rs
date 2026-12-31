fn words(q:&TerrainVertex)->[u32;6] {
    [q.pos[0].to_bits(),q.pos[1].to_bits(),q.pos[2].to_bits(),
     u32::from(q.uv[0]) | u32::from(q.uv[1]) << 16,
     u32::from(q.layer) | u32::from(q.light)<<16,q.color]
}
fn quad(i:usize,broken:bool, seed:usize)->([TerrainVertex;4],u32){
    // Generate different grid faces including section boundary plane 16, centerline,
    // rotated/reversed corner order, mixed layer flags, independent sky/block/nibble values,
    // alpha encodings and tinted colours. Input words are legal, not optimized output.
    let s=(i.wrapping_mul(4969).wrapping_add(seed)) as u32;
    let b=s&0xfff;
    let orient=b|((s%3)<<12)|(((s>>1)&1)<<14)|(((s>>3)&3)<<15)|(((s>>4)&1)<<17);
    let tint=[0,0x00ffffff,0x005569d7,0x00ff3388][(s%4)as usize];
    let w=[(s.rotate_left(9)&0xff000000)|tint,s.rotate_left(18)^0xb431ad4e,
           3|(28<<6)|(1<<12)|(32<<18)|0xc9000000,
           (s&0xffff)|(s%4096)<<16|((s>>3)%6)<<28,
           (s.rotate_left(11)&0xffffff)|((s>>2)%6)<<24|((s>>4)%6)<<27,
           s%4096|orient<<12];
    let mut q=std::array::from_fn(|c|baseline::packed_vertex(&w,c));
    let tint=if tint==0xffffff && s%8==1 {u32::MAX}else{tint};
    if broken {
        match (i+seed)%8 {
            0=>q[2].pos[1]=f32::from_bits(0x7fc12345),
            1=>q[1].pos[0]=f32::INFINITY,
            2=>q[3].uv[1]|=1,
            3=>q[1].light|=1,
            4=>q[2].layer^=1,
            5=>q[0].pos[2]=-0.25,
            6=>{q[3].color=(q[3].color&0xffffff)|0x13000000;
                q[0].color=(q[0].color&0xffffff)|0xea000000;},
            _=>q[2].pos[1]=-0.0, // may match integer position geometrically but not bytewise
        }
        // no grid coordinate is negative-zero, so final case always fails exact round-trip.
    }
    assert_eq!(baseline::pack_quad(&q,tint).is_none(),broken,"i={i}, seed={seed}");
    (q,tint)
}
fn check(v:&[TerrainVertex],t:&[u32],old:&mut Vec<[u32;6]>,new:&mut Vec<[u32;6]>) -> usize {
    let cap=new.capacity();
    baseline::layout_into(v,t,old);
    candidate::layout_into(v,t,new);
    assert_eq!(old.as_slice(),new.as_slice(),"n={} tints={}",v.len(),t.len());
    if new.is_empty() { assert_eq!(new.capacity(),cap,"rejected mesh bloats retained output");return 0; }
    let n=v.len()/4;
    let mut next=n.next_multiple_of(4);
    let m=n.min(t.len());
    for i in 0..m {
        let rec=new[i];
        let orig=&v[i*4..i*4+4];
        if rec[5]&(1<<31)!=0 {
            assert_eq!(i+rec[0] as usize,next);
            assert_eq!(rec[1..],[0,0,0,0,1<<31]);
            for c in 0..4 {assert_eq!(new[next+c],words(&orig[c]));}
            next+=4;
        } else {
            for c in 0..4 {assert_eq!(words(&baseline::packed_vertex(&rec,c)),words(&orig[c]));}
        }
    }
    assert!(new[m..n.next_multiple_of(4)].iter().all(|&w|w==[0;6]));
    assert_eq!(next,new.len());
    m
}
fn main(){
    assert!(cfg!(target_endian="little")); assert_eq!(std::mem::size_of::<TerrainVertex>(),24);
    let mut cases=0;let mut decoded=0;let (mut a,mut b)=(Vec::new(),Vec::new());
    for n in 0..=10 {for mask in 0..(1<<n) {
        let seed=(mask as usize)*17+n;
        let mut v=Vec::new();let mut t=Vec::new();
        for i in 0..n {let (q,tint)=quad(i,(mask&(1<<i))!=0,seed);v.extend(q);t.push(tint);}
        // Both production and malformed size contracts: short/empty/overlong tint arrays,
        // zero-to-three trailing vertices, repeatedly dirty and reuse same buffers.
        for rem in 0..4 {
            if rem!=0 {v.push(quad(rem,false,0).0[rem]);}
            for trims in [0,n.saturating_sub(1),n/2,n,n+1,n+3] {
                t.resize(n+3,0xc0ffee);
                decoded+=check(&v,&t[..trims],&mut a,&mut b);cases+=1;
            }
        }
    }}
    // Large accepted/rejected inputs and explicit preallocated output capacity transitions.
    for n in [15,16,17,4095,4096,4097] {for mode in 0..6 {
        let mut v=Vec::with_capacity(4*n);let mut t=Vec::with_capacity(n);
        for i in 0..n {let (q,tint)=quad(i,match mode{0=>true,1=>false,2=>i<n*3/4,3=>i>=n/4,4=>i%3==0,_=>i%13>3},mode+n);v.extend(q);t.push(tint);}
        for cap in [0,1,n-1,n,n+4,n*4]{
            let mut out=Vec::with_capacity(cap);out.resize(cap.min(2),[u32::MAX;6]);
            decoded+=check(&v,&t,&mut a,&mut out);cases+=1;
        }
    }}
    println!("exact layout outputs={cases}, present quad round-trips={decoded}; rejected output kept capacity");
}
