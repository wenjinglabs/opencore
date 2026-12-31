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
fn basic(){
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

fn separate_oracle(v:&[TerrainVertex],t:&[u32])->Vec<[u32;6]>{
   let n=v.len()/4;let h=n.next_multiple_of(4);let m=n.min(t.len());
   let rs:Vec<_>=v.as_chunks::<4>().0[..m].iter().zip(t).map(|(q,&t)|baseline::pack_quad(q,t)).collect();
   let packed=rs.iter().flatten().count();
   if h+4*(n-packed)>=4*n{return Vec::new();}
   let mut result=vec![[0;6];h];
   for (i,r) in rs.into_iter().enumerate(){match r{
     Some(w)=>result[i]=w,
     None=>{result[i]=[(result.len()-i)as u32,0,0,0,0,baseline::FULL];result.extend(v[i*4..i*4+4].iter().map(words));}
   }}
   result
}
fn extended(){
 let mut cases=0; let mut roundtrips=0; let mut rejects=0;
 let(mut a,mut b)=(Vec::new(),Vec::new());
 let mut rng=0x51e8bf5e9fa34ed_u64;
 let mut rand=||{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;rng as usize};
 // Exact strict threshold (remaining spill at m) where cheap prefix-admission tends to misclassify.
 for n in [0_usize,1,2,3,4,5,7,8,9,15,16,17,31,32,33,63,64,65,127,128,129,255,256,257,1023,1024,1025,4095,4096,4097]{
   let h=n.next_multiple_of(4);
   let maxfull=(4*n).saturating_sub(h+1)/4;
   for missing in [0,1,3,n/4,maxfull.saturating_sub(1),maxfull,maxfull+1,n].map(|m|m.min(n)){
      let m=n-missing;
      let around=maxfull.saturating_sub(missing);
      for spills in [0,1,3,around.saturating_sub(1),around,around.saturating_add(1),m].map(|v|v.min(m)){
        for pattern in 0..4 {
          let mut order:Vec<_>=(0..m).collect();
          match pattern {
             0=>{},
             1=>order.reverse(),
             2=>{order.sort_unstable_by_key(|&i|(i%4,i/4));},
             _=>{for i in (1..m).rev(){let j=rand()%(i+1);order.swap(i,j);}}
          }
          let mut bad=vec![false;n];
          for &i in &order[..spills]{bad[i]=true;}
          let seed=rand()%65536;
          let mut v=Vec::new();let mut tints=Vec::new();
          for (i,&isbad) in bad.iter().enumerate() {let(q,t)=quad(i,isbad,seed);v.extend(q);if i<m{tints.push(t);}}
          if pattern==3&&missing==0{tints.extend([0xc0ffee,0xa000ff]);}
          if pattern%2!=0 {v.extend(quad(123,false,17).0[..pattern].iter().copied());}
          let expect=separate_oracle(&v,&tints);
          for cap in [0,1,h.saturating_sub(1),h,h+1,expect.len().saturating_sub(1),expect.len(),expect.len()+1,h+4*spills+4]{
             // New empty, undersized just-before-header, exact-fit and prior spilled allocation.
             let mut fresh=Vec::with_capacity(cap);fresh.resize(cap.min(7),[0xfa1afe1;6]);
             roundtrips+=check(&v,&tints,&mut a,&mut fresh);
             assert_eq!(fresh,expect);cases+=1;rejects+=usize::from(expect.is_empty());
          }
          // Hierarchical scene transitions: immediately shrink/grow output on previous scratch.
          roundtrips+=check(&v,&tints,&mut a,&mut b);assert_eq!(b,expect);cases+=1;
          rejects+=usize::from(expect.is_empty());
        }
      }
   }
 }
 println!("threshold/caller-capacity variations={cases}; decoded={roundtrips}; rejected={rejects}");
}
fn prefix(){
 let(mut a,mut b)=(Vec::new(),Vec::new());let mut cases=0;let mut rd=0;let mut rejected=0;
 for n in [8192usize,8193,16379,16383,16384,16385,20001]{
   let h=n.next_multiple_of(4);let maxfull=(4*n-h-1)/4;let need=n-maxfull;
   for end in [4095usize,4096,4097,4098,need,need+4096,n].map(|k|k.max(need).min(n)){
     for m in [end,n,n-1,need.saturating_sub(1),need].map(|k|k.min(n)){
       for successful in [need.saturating_sub(1),need,need+1]{
         let sucessful=successful.min(end);
         let mut v=Vec::with_capacity(n*4);let mut t=Vec::with_capacity(m);
         for i in 0..n{let(q,tint)=quad(i,i<end-sucessful||i>=end,29);v.extend(q);if i<m{t.push(tint);}}
         let expect=separate_oracle(&v,&t);
         for cap in [0,h-1,h,h+1]{
           let mut fresh=Vec::with_capacity(cap);
           rd+=check(&v,&t,&mut a,&mut fresh);assert_eq!(fresh,expect);cases+=1;rejected+=usize::from(expect.is_empty());
         }
         rd+=check(&v,&t,&mut a,&mut b);assert_eq!(b,expect);cases+=1;rejected+=usize::from(expect.is_empty());
       }
     }
   }
 }
 println!("long prefix admission/reject+capacity transitions={cases}, exact round-trips={rd}, rejected={rejected}");
}
fn main(){
 if std::env::args().any(|v|v=="basic") {basic();}
 else if std::env::args().any(|v|v=="prefix") {prefix();#[cfg(bounded)] allocation();}
 else if std::env::args().any(|v|v=="tail-batch") {tail_batch();}
 else if std::env::args().any(|v|v=="flags") {flags_matrix();}
 else if std::env::args().any(|v|v=="tail-smoke") {smoke_tail();}
 else {extended();
 #[cfg(bounded)] allocation();}
}
