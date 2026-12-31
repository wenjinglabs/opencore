use super::*;
const POL:[AdaptivePolicy;2]=[AdaptivePolicy::Conservative,AdaptivePolicy::Aggressive];
fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>29)}
fn own_neigh(w:usize,h:usize,d:usize,i:usize)->Vec<usize>{let x=i%w;let y=i/(w*d);let z=i/w%d;let mut v=vec![];for(dx,dy,dz)in[(-1,0,0),(1,0,0),(0,-1,0),(0,1,0),(0,0,-1),(0,0,1)]{let a=x as isize+dx;let b=y as isize+dy;let c=z as isize+dz;if a>=0&&b>=0&&c>=0&&a<w as isize&&b<h as isize&&c<d as isize{v.push((b as usize*d+c as usize)*w+a as usize)}}v}
fn oracle(w:usize,h:usize,d:usize,cells:&[u8])->(Vec<u8>,std::collections::BTreeSet<usize>,usize){let mut out=cells.to_vec();let mut changed=0;let mut dirty=std::collections::BTreeSet::new();for(i,&old)in cells.iter().enumerate(){if !(1..=7).contains(&old){continue}let neigh=own_neigh(w,h,d,i);let best=neigh.iter().map(|&j|match cells[j]{8=>1,1..=6=>cells[j]+1,_=>7}).min().unwrap_or(7);out[i]=best;if best!=old{changed+=1;for j in neigh{if (1..=7).contains(&cells[j]){dirty.insert(j);}}}}(out,dirty,changed)}
fn validate(a:&AdaptiveWorld,expect:&std::collections::BTreeSet<usize>){assert_eq!(a.next.count,0);assert_eq!(a.next.top,0);assert!(a.scratch.iter().all(|&v|v==0));if a.all_pending(){assert_eq!(a.pending(),a.cells().len());assert_eq!(a.current.count,0);assert_eq!(a.current.top,0)}else{assert_eq!(a.pending(),expect.len());assert_eq!(a.current.indices().collect::<Vec<_>>(),expect.iter().copied().collect::<Vec<_>>())}}
#[test]fn all_sentinel_initial_and_exact_dense_thresholds(){
 let n=usize::MAX;assert_eq!(AdaptivePolicy::Conservative.thresholds(n).dense_scan,n-n/4);assert_eq!(AdaptivePolicy::Aggressive.thresholds(n).dense_scan,n.div_ceil(2));
 let s=Shape::new(16,4,16).unwrap();let n=s.len();for p in POL{let mut a=AdaptiveWorld::new(s,&vec![1;n],0,p).unwrap();let th=a.thresholds();assert_eq!(a.pending(),n);assert!(a.all_pending());assert_eq!(a.current.count,0);
  for i in 0..6{let r=a.step().unwrap();assert!(r.used_dense&&r.input_all&&r.next_all);assert_eq!(r.stats.changed,n);assert_eq!(a.cells(),vec![i+2;n]);assert_eq!(a.current.count,0)}let r=a.step().unwrap();assert!(r.used_dense&&r.input_all&&!r.next_all);assert_eq!(r.stats.changed,0);assert_eq!(a.pending(),0);assert_eq!(a.step().unwrap().stats.visited,0);
  // Conservative extra pending cells are safe. Directly construct exact
  // threshold-1/threshold pending masks to isolate density gate behavior.
  for i in 0..th.dense_scan-1{a.current.mark(i)}let r=a.step().unwrap();assert!(!r.used_dense);assert_eq!(r.stats.changed,0);assert_eq!(r.stats.visited,th.dense_scan-1);
  for i in 0..th.dense_scan{a.current.mark(i)}let r=a.step().unwrap();assert!(r.used_dense&&!r.input_all);assert_eq!(r.stats.visited,n);assert_eq!(r.stats.changed,0);
 }
}
#[test]fn exact_actual_changed_edit_thresholds_noop_and_atomic_refusal(){
 let s=Shape::new(16,4,16).unwrap();for p in POL{let mut a=AdaptiveWorld::new(s,&vec![7;s.len()],0,p).unwrap();a.step().unwrap();let t=a.thresholds().bulk_edit;
  let edits:Vec<_>=(0..t-1).map(|i|Edit{index:i,expected:7,value:1}).collect();assert_eq!(a.edit(&edits),Ok(t-1));assert!(!a.all_pending());assert!(a.pending()>0);let state=a.cells().to_vec();let pending=a.pending();
  let no:Vec<_>=(0..s.len()).map(|i|Edit{index:i,expected:state[i],value:state[i]}).collect();assert_eq!(a.edit(&no),Ok(0));assert_eq!(a.pending(),pending);assert!(!a.all_pending());assert_eq!(a.cells(),state);
  let edits:Vec<_>=(t..2*t).map(|i|Edit{index:i,expected:7,value:1}).collect();assert_eq!(a.edit(&edits),Ok(t));assert!(a.all_pending());assert_eq!(a.current.count,0);let state=a.cells().to_vec();let tick=a.tick();let p=a.pending();
  for (ed,err)in [
   (vec![Edit{index:0,expected:state[0],value:8},Edit{index:0,expected:state[0],value:0}],Error::Order),
   (vec![Edit{index:0,expected:state[0],value:8},Edit{index:1,expected:state[1]^1,value:0}],Error::Current),
   (vec![Edit{index:0,expected:state[0],value:8},Edit{index:1,expected:state[1],value:11}],Error::State),
   (vec![Edit{index:0,expected:state[0],value:8},Edit{index:s.len(),expected:7,value:0}],Error::Bounds),
  ]{assert_eq!(a.edit(&ed),Err(err));assert_eq!(a.cells(),state);assert_eq!(a.pending(),p);assert_eq!(a.tick(),tick);assert!(a.all_pending())}
  let (_,next,changed)=oracle(16,4,16,&state);let r=a.step().unwrap();assert_eq!(r.stats.changed,changed);validate(&a,&next);
 }
}
#[test]fn repeated_bulk_to_sparse_exact_oracle_and_pending(){
 for(w,h,d,steps)in [(9,1,1,140),(16,4,16,400),(17,5,19,180),(64,64,64,12)]{let shape=Shape::new(w,h,d).unwrap();let n=shape.len();let mut rngs=0x5bda1u64^n as u64;let mut raw:Vec<_>=(0..n).map(|_|(rng(&mut rngs)%11)as u8).collect();let mut a=[AdaptiveWorld::new(shape,&raw,0,POL[0]).unwrap(),AdaptiveWorld::new(shape,&raw,0,POL[1]).unwrap()];let mut f=World::<true>::new(shape,&raw,0).unwrap();let mut s=World::<false>::new(shape,&raw,0).unwrap();let backing=f.backing();
  for t in 0..steps{let mut es=vec![];let count=match t%9{0=>n,1=>n/2,2=>n/4,3=>n/8,_=>7.min(n)};for _ in 0..count{let i=(rng(&mut rngs)as usize)%n;es.push(Edit{index:i,expected:raw[i],value:(rng(&mut rngs)%11)as u8})}es.sort_unstable_by_key(|e|e.index);es.dedup_by_key(|e|e.index);
    let count=es.iter().filter(|e|e.expected!=e.value).count();assert_eq!(s.edit(&es),Ok(count));assert_eq!(f.edit(&es),Ok(count));for a in &mut a{assert_eq!(a.edit(&es),Ok(count))}for e in &es{raw[e.index]=e.value}
    let(next,dirty,changed)=oracle(w,h,d,&raw);assert_eq!(s.step().unwrap().changed,changed);assert_eq!(f.step().unwrap().changed,changed);assert_eq!(s.cells(),next);assert_eq!(f.cells(),next);
    for a in &mut a{let x=a.step().unwrap();assert_eq!(x.stats.changed,changed);assert_eq!(x.stats.tick,t as u64+1);assert_eq!(a.cells(),next);assert_eq!(a.backing(),backing);validate(a,&dirty)}raw=next;
  }
 }
}
#[test]fn sentinel_overflow_and_line_parity(){
 for p in POL{let shape=Shape::new(9,1,1).unwrap();let mut raw=[7;9];raw[0]=AIR;raw[8]=UNKNOWN;let mut a=AdaptiveWorld::new(shape,&raw,u64::MAX,p).unwrap();assert_eq!(a.step(),Err(Error::TickOverflow));assert!(a.all_pending());assert_eq!(a.cells(),raw);let mut a=AdaptiveWorld::new(shape,&raw,0,p).unwrap();let mut f=World::<true>::new(shape,&raw,0).unwrap();a.step().unwrap();f.step().unwrap();for (x,y) in [(AIR,LOG),(LOG,AIR)]{let e=[Edit{index:0,expected:x,value:y}];assert_eq!(a.edit(&e),f.edit(&e));for _ in 0..20{assert_eq!(a.step().unwrap().stats.changed,f.step().unwrap().changed);assert_eq!(a.cells(),f.cells())}}assert!(!a.all_pending());assert_eq!(a.pending(),0)}
}
