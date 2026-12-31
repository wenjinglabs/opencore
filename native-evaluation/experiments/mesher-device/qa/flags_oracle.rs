// Independent sparse flag-cache boundaries; no timing or engine claims.
fn flags_need(n:usize)->usize{ n - (4*n-n.next_multiple_of(4)-1)/4 }
fn flags_matrix(){
 let mut counters=[0usize;5];let mut raw=Vec::new();let mut reusable=Vec::new();
 for n in [4097_usize,8192,16384,16385,32767,32768,32769,43017] {
   let head=n.next_multiple_of(4);
   // Include short tints which make profitability impossible even before staging,
   // and threshold-exact cases for the successful-prefix cache.
   for m in unique([n,n-1,4096,4097,32767,32768,32769].map(|m|m.min(n))) {
     let need=flags_need(n);
     for successes in unique([0,1,need.saturating_sub(1),need,need+1,m].map(|k|k.min(m))) {
       for mode in 0..4 {
         let mut positions:Vec<_>=(0..m).collect();
         match mode {
            0=>{},
            1=>positions.reverse(),
            2=>positions.sort_unstable_by_key(|&i|((i%193)*73%193,i/193)),
            _=>positions.sort_unstable_by_key(|&i|{
               // Prioritize bit indices around 31,32/191,192 and 32767/8 whenever present.
               // Explicit cached-slot ordinal boundary also covered by long dense successes.
               let edge=i==32767||i==32768||[0,1,30,31,32,33,190,191].contains(&(i%192));
               (!edge, i)
            })
         }
         let mut ok=vec![false;n];for &i in &positions[..successes]{ok[i]=true;}
         let mut v=Vec::with_capacity(n*4+3);let mut t=Vec::with_capacity(m);
         for (i,&encodable) in ok.iter().enumerate(){
             let(q,tint)=quad(i,!encodable,9+mode);v.extend(q);if i<m{t.push(tint);}
         }
         if mode==3{v.extend(quad(9,false,0).0[..3].iter().copied());}
         let expect=separate_oracle(&v,&t);
         // Fresh / one below header / exact header: exercise the bitset and unchanged
         // direct and warmed paths over repeated rejection/admission on the same OS thread.
         for cap in [0,head-1,head]{
             let mut out=Vec::with_capacity(cap);
             out.resize(cap.min(2),[u32::MAX;6]);
             let (d,r,e)=tail_check(&v,&t,&mut out,&mut raw,&expect);
             counters[0]+=1;counters[1]+=d;counters[2]+=r;counters[3]+=e;
             counters[4]=counters[4].max(candidate::scratch());
             assert!(candidate::scratch()<=4096);
         }
         let(d,r,e)=tail_check(&v,&t,&mut reusable,&mut raw,&expect);
         counters[0]+=1;counters[1]+=d;counters[2]+=r;counters[3]+=e;
         counters[4]=counters[4].max(candidate::scratch());
         assert!(candidate::scratch()<=4096);
       }
     }
   }
 }
 println!("flags oracle layouts={}, decoded={}, rejected={}, fresh exact-fit={}, max TLS records={}",counters[0],counters[1],counters[2],counters[3],counters[4]);
}
