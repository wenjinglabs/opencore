// Additional branch-specific tests run through original release_all / give_all.
// A partial release of 64 takes the sorted merge path; 63 takes incremental give.
fn run_extra(){
 for each in [63,64,65,96,127]{
   let mut w=World::new(2,false); // exactly 256 grain-sized allocations
   for id in 1..=256{w.alloc(id,GRAIN-1);}
   w.end();
   let released:Vec<_>=(0..each).rev().map(|i|w.h.remove(&(2*i+1)).unwrap()).collect();
   w.a.release_all(released);w.end();
   for _ in 0..16{assert!(w.a.alloc_existing(3*GRAIN).is_none());}
   // Bridge free islands from both sides. give(2) must raise the learned bound.
   for id in [2,4,6,8]{w.free(id);}
   w.alloc(9001,9*GRAIN-1);assert_eq!(w.h[&9001].0,0);assert_eq!(w.h[&9001].1,0);
   w.end();
   // Force cached misses again, then do a second partial release.
   for _ in 0..4{assert!(w.a.alloc_existing(32*GRAIN).is_none());}
   let more:Vec<_>=w.h.keys().copied().filter(|id| *id>10&&*id<=250).take(66).collect();
   let released:Vec<_>=more.into_iter().map(|id|w.h.remove(&id).unwrap()).collect();
   w.a.release_all(released);w.end();
   for k in 0..16{w.alloc(10000+k,(1+k as u64%4)*GRAIN);}
   w.end();w.report(&format!("partial_give_{each}"));
 }
 // Independent external bitmap and first-fit oracle exercise cached misses,
 // successful splits, frees, mixed bounded and unbounded requests.
 for seed in 1..=6{
   let cap=512;let mut r=seed;let mut f=FreeList::new(cap);let mut cells=vec![0;cap as usize];
   let mut live:Vec<(u64,u64)>=vec![];let mut success=0u64;let mut total=0u64;
   for i in 0..8192{
     let x=random(&mut r);let asked=match x%13{0=>u64::MAX,1=>cap+1,2=>1,_=>1+(random(&mut r)%48)as u64};
     let target=if asked<=cap{cells.windows(asked as usize).position(|v|v.iter().all(|a|*a==0)).map(|s|s as u64)}else{None};
     let actual=f.take(asked);assert_eq!(actual,target);if let Some(s)=actual{
       for c in &mut cells[s as usize..(s+asked)as usize]{assert_eq!(*c,0);*c=1;}live.push((s,asked));success+=1;
     }
     if !live.is_empty()&&x%5<3{
        let idx=random(&mut r)as usize%live.len();let(s,l)=live.swap_remove(idx);
        cells[s as usize..(s+l)as usize].fill(0);f.give(s,l);
     }
     let mut seen=cells.clone();for(&s,&l) in &f.0{
        assert!(l>0&&s+l<=cap);for c in &mut seen[s as usize..(s+l)as usize]{assert_eq!(*c,0);*c=2;}
     }assert!(!seen.contains(&0));total=total.rotate_left(5)^(i as u64 ^actual.unwrap_or(u64::MAX));
   }
   let mut w=World::new(2,false);w.digest=total;w.events=success;w.report(&format!("bitmap_fuzz_{seed}"));
 }
}
