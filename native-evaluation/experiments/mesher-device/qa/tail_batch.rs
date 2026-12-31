// Focus on exact output reserve for large admitted prefix, and 256-record staged boundaries.
// Counting allocations and requested live bytes are handled by an independent reviewer.
fn tail_fixture(n:usize,m:usize,spills:usize,order:usize,seed:usize)->(Vec<TerrainVertex>,Vec<u32>){
 let mut v=Vec::with_capacity(n*4+3);let mut t=Vec::with_capacity(m+3);
 let mut perm:Vec<_>=(0..m).collect();
 match order {
   0=>perm.reverse(), // last packed record is the first rejected, or most spills in suffix.
   1=>{}, // all rejection at prefix
   2=>perm.sort_unstable_by_key(|&i|((i+1)%256,i)), // spill at every chunk boundary first
   _=>perm.sort_unstable_by_key(|&i|(((i%257)*19+i/257)%257,i)),
 }
 let mut bad=vec![false;n];
 for &i in &perm[..spills.min(m)]{bad[i]=true;}
 for i in 0..n{let(q,tint)=quad(i,bad[i],seed);v.extend(q);if i<m{t.push(tint);}}
 // No alignment surprise at final vertex triple and no tints missing from actual m.
 if order==3 {v.extend(quad(n,false,11).0[..3].iter().copied());if m==n{t.extend([0xc0ffee;3]);}}
 (v,t)
}
fn tail_check(v:&[TerrainVertex],t:&[u32],out:&mut Vec<[u32;6]>,baseline_out:&mut Vec<[u32;6]>,expect:&[[u32;6]])->(usize,usize,usize) {
 let n=v.len()/4;let m=n.min(t.len());
 let cap=out.capacity();
 let rd=check(v,t,baseline_out,out);
 assert_eq!(out,expect);
 if expect.is_empty() || cap>=expect.len() {
    assert_eq!(out.capacity(),cap,"capacity grew unnecessarily n={n}, m={m}");
 }
 let exact=usize::from(!expect.is_empty()&&cap==0&&m>4096);
 if exact!=0 {
   assert_eq!(out.capacity(),expect.len(),"exceptional prefix exact-reserve overallocated n={n},m={m},cap={cap}");
 }
 (rd,usize::from(expect.is_empty()),exact)
}
fn unique(xs:impl IntoIterator<Item=usize>)->Vec<usize>{
  let mut v:Vec<_>=xs.into_iter().collect();v.sort_unstable();v.dedup();v
}
fn tail_batch(){
 let mut counts=[0usize;4];
 let(mut a,mut reuse)=(Vec::new(),Vec::new());
 for n in [253_usize,254,255,256,257,258,511,512,513,4094,4095,4096,4097,4098,8191,8192,8193,16383,16384,16385]{
   let h=n.next_multiple_of(4);
   let maxfull=(4*n-h-1)/4;
   for m in unique([n,n-1,255,256,257,4095,4096,4097].map(|m|m.min(n))) {
     let effective=maxfull.saturating_sub(n-m);
     // Late rejection after a bulk stage writes an entire rejected chunk; strict thresholds
     // remain identical including short tints and staged output reused from earlier sizes.
     for spills in unique([0,1,255,256,257,effective,effective+1,m].map(|s|s.min(m))){
       for order in 0..4{
         // Distinct color/light/state fixture; independent byte oracle uses exact input.
         let (v,t)=tail_fixture(n,m,spills,order,19);
         let expected=separate_oracle(&v,&t);
         for cap in [0,h-1,h,h+1]{
            let mut b=Vec::with_capacity(cap);
            b.resize(cap.min(11),[0xabcdef01;6]);
            let (r,rej,exact)=tail_check(&v,&t,&mut b,&mut a,&expected);
            counts[0]+=1;counts[1]+=r;counts[2]+=rej;counts[3]+=exact;
         }
         let(r,rej,exact)=tail_check(&v,&t,&mut reuse,&mut a,&expected);
         counts[0]+=1;counts[1]+=r;counts[2]+=rej;counts[3]+=exact;
       }
     }
   }
 }
 // Long gradual-resize trajectory with reused Vecs, interleaved all-spill failures,
 // small→large→small changes, final partial tint, zero vs one spill.
 let mut mixed=0;
 for window in [2048..=2304,8192..=8448,16384..=16640] {
   let (mut a,mut reuse)=(Vec::new(),Vec::new());
   for n in window {
      let (v,t)=tail_fixture(n,n,n/3,0,29);
      let expect=separate_oracle(&v,&t);
      let (r,rej,e)=tail_check(&v,&t,&mut reuse,&mut a,&expect);counts[0]+=1;counts[1]+=r;counts[2]+=rej;counts[3]+=e;mixed+=1;
      let (v,t)=tail_fixture(n,n-1,n,1,59);
      let expect=separate_oracle(&v,&t);
      let(r,rej,e)=tail_check(&v,&t,&mut reuse,&mut a,&expect);assert_eq!(rej,1);
      counts[0]+=1;counts[1]+=r;counts[2]+=rej;counts[3]+=e;mixed+=1;
   }
 }
 println!("tail/batch/growth layouts={}, exact quad round-trips={}, rejected={}, exceptional exact-fit={}; gradual mixed grow/reject transitions={mixed}",counts[0],counts[1],counts[2],counts[3]);
}

fn smoke_tail(){
 let mut a=Vec::new();let mut totals=[0usize;4];
 for n in [255usize,256,257,4095,4096,4097,8192,16384] {
   let h=n.next_multiple_of(4);let maxfull=(4*n-h-1)/4;
   for m in [n,n-1,4095.min(n),4097.min(n)] {
     let max=maxfull.saturating_sub(n-m);
     for spill in [0,1,max,max+1]{
       let(v,t)=tail_fixture(n,m,spill,0,59);
       let expect=separate_oracle(&v,&t);
       for cap in [0,h-1,h,4*n]{
         let mut out=Vec::with_capacity(cap);
         let(r,rej,ex)=tail_check(&v,&t,&mut out,&mut a,&expect);
         totals[0]+=1;totals[1]+=r;totals[2]+=rej;totals[3]+=ex;
       }
     }
   }
 }
 println!("frozen smoke tail/layout boundaries={}, decoded={}, rejects={}, exact-fit={}",totals[0],totals[1],totals[2],totals[3]);
}
