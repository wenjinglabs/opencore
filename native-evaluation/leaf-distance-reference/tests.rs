use super::*;
fn naive(w:usize,h:usize,d:usize,raw:&[u8])->Vec<u8>{
 // Independent coordinate-loop recurrence; never uses Shape::neighbors.
 let mut next=raw.to_vec();let at=|x,y,z|(y*d+z)*w+x;
 for y in 0..h{for z in 0..d{for x in 0..w{let i=at(x,y,z);if !(1..=7).contains(&raw[i]){continue}let mut best=7;
    for(dx,dy,dz)in [(-1,0,0),(1,0,0),(0,-1,0),(0,1,0),(0,0,-1),(0,0,1)]{let (a,b,c)=(x as isize+dx,y as isize+dy,z as isize+dz);
     if a<0||b<0||c<0||a>=w as isize||b>=h as isize||c>=d as isize{continue}let v=raw[at(a as usize,b as usize,c as usize)];let z=match v{8=>1,1..=6=>v+1,_=>7};best=best.min(z);}
    next[i]=best;
 }}}next
}
fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>31)}
fn check_dirty(d:&Dirty,n:usize){let v:Vec<_>=d.indices().collect();assert!(v.windows(2).all(|x|x[0]<x[1]));assert_eq!(v.len(),d.count);assert!(v.iter().all(|&i|i<n));for (j,&w)in d.words.iter().enumerate(){assert_eq!(w!=0,d.summary[j/64]&(1u64<<(j%64))!=0)}for (j,&s)in d.summary.iter().enumerate(){assert_eq!(s!=0,d.top&(1u64<<j)!=0)}}
#[test]fn hierarchical_dirty_every_boundary_and_duplicate(){
 for n in [1,2,63,64,65,4095,4096,4097,MAX_CELLS]{let mut d=Dirty::new(n).unwrap();let mut h=61;let mut expect=std::collections::BTreeSet::new();for i in 0..n.min(8192){let j=if i%3==0{i}else{(rng(&mut h)as usize)%n};assert!(j<n);for _ in 0..3{d.mark(j)}expect.insert(j);}check_dirty(&d,n);assert_eq!(d.indices().collect::<Vec<_>>(),expect.iter().copied().collect::<Vec<_>>());d.clear();assert_eq!(d.indices().next(),None);assert!(d.words.iter().all(|&x|x==0));assert_eq!(d.top,0);d.mark(n-1);d.mark(n-1);assert_eq!(d.indices().collect::<Vec<_>>(),vec![n-1]);d.clear();}
}
#[test]fn exact_line_add_remove_alternating_wave(){
 let shape=Shape::new(9,1,1).unwrap();let mut raw=[7;9];raw[0]=AIR;raw[8]=UNKNOWN;let mut a=World::<false>::new(shape,&raw,0).unwrap();let mut b=World::<true>::new(shape,&raw,0).unwrap();a.step().unwrap();b.step().unwrap();assert_eq!(b.pending(),0);
 let e=[Edit{index:0,expected:AIR,value:LOG}];a.edit(&e).unwrap();b.edit(&e).unwrap();assert_eq!(b.pending(),1);
 for j in 1..=9{let x=a.step().unwrap();let y=b.step().unwrap();assert_eq!(x.changed,y.changed);let exp:Vec<_>=(1..=7).map(|d|if d<=j{d as u8}else{7}).collect();assert_eq!(&a.cells()[1..8],exp);assert_eq!(a.cells(),b.cells())}
 let e=[Edit{index:0,expected:LOG,value:AIR}];a.edit(&e).unwrap();b.edit(&e).unwrap();let exp=[[3,2,3,4,5,6,7],[3,4,3,4,5,6,7],[5,4,5,4,5,6,7],[5,6,5,6,5,6,7],[7,6,7,6,7,6,7],[7,7,7,7,7,7,7]];
 for j in 0..19{let x=a.step().unwrap();let y=b.step().unwrap();assert_eq!(x.changed,y.changed);assert_eq!(&a.cells()[1..8],&exp[j.min(5)]);assert_eq!(a.cells(),b.cells());assert_eq!(b.cells()[8],UNKNOWN)}assert_eq!(b.pending(),0);let t=b.tick();assert_eq!(b.step().unwrap().visited,0);assert_eq!(b.tick(),t+1);
}
#[test]fn edits_bounds_noop_duplicate_and_overflow_atomic(){
 assert_eq!(Shape::new(0,1,1),Err(Error::Bounds));assert_eq!(Shape::new(65,1,1),Err(Error::Bounds));let shape=Shape::new(3,2,2).unwrap();assert_eq!(shape.index(usize::MAX,0,0),None);
 let raw=[7,8,7,9,7,10,7,0,7,7,7,7];let mut a=World::<true>::new(shape,&raw,u64::MAX-1).unwrap();let mut b=World::<false>::new(shape,&raw,u64::MAX-1).unwrap();
 let p=a.pending();for (es,e) in [(vec![Edit{index:0,expected:7,value:8},Edit{index:0,expected:7,value:0}],Error::Order),(vec![Edit{index:0,expected:7,value:8},Edit{index:12,expected:7,value:0}],Error::Bounds),(vec![Edit{index:0,expected:7,value:8},Edit{index:1,expected:7,value:0}],Error::Current),(vec![Edit{index:0,expected:7,value:8},Edit{index:1,expected:8,value:11}],Error::State)]{assert_eq!(a.edit(&es),Err(e));assert_eq!(b.edit(&es),Err(e));assert_eq!(a.cells(),raw);assert_eq!(b.cells(),raw);assert_eq!(a.pending(),p)}
 let no=[Edit{index:0,expected:7,value:7}];assert_eq!(a.edit(&no),Ok(0));assert_eq!(a.pending(),p);assert_eq!(b.edit(&no),Ok(0));let expect=naive(3,2,2,&raw);a.step().unwrap();b.step().unwrap();assert_eq!(a.cells(),expect);assert_eq!(b.cells(),expect);
 let p=a.pending();assert_eq!(a.step(),Err(Error::TickOverflow));assert_eq!(b.step(),Err(Error::TickOverflow));assert_eq!(a.cells(),expect);assert_eq!(b.cells(),expect);assert_eq!(a.pending(),p);assert_eq!(a.tick(),u64::MAX);
}
#[test]fn randomized_full_grid_oracle_all_cells_every_tick(){
 for(w,h,d,steps)in [(1,1,1,1000),(1,7,9,1000),(17,5,18,500),(32,16,33,120),(64,64,64,12)]{
   let shape=Shape::new(w,h,d).unwrap();let n=shape.len();let mut hsh=0x91522114u64^n as u64;let mut raw:Vec<_>=(0..n).map(|_|(rng(&mut hsh)%11)as u8).collect();let mut a=World::<false>::new(shape,&raw,11).unwrap();let mut b=World::<true>::new(shape,&raw,11).unwrap();let ab=a.backing();let bb=b.backing();
   for t in 0..steps{let mut es=vec![];for _ in 0..(if t%7==0{n.min(64)}else{n.min(7)}){let i=(rng(&mut hsh)as usize)%n;let v=(rng(&mut hsh)%11)as u8;es.push(Edit{index:i,expected:raw[i],value:v})}es.sort_unstable_by_key(|e|e.index);es.dedup_by_key(|e|e.index);
    assert_eq!(a.edit(&es),b.edit(&es));for e in &es{raw[e.index]=e.value;}assert_eq!(a.cells(),raw);assert_eq!(b.cells(),raw);
    let next=naive(w,h,d,&raw);let changes=raw.iter().zip(&next).filter(|(x,y)|x!=y).count();let x=a.step().unwrap();let y=b.step().unwrap();assert_eq!(x.changed,changes);assert_eq!(y.changed,changes);assert_eq!(x.tick,y.tick);assert_eq!(x.tick,12+t as u64);assert!(y.evaluated<=y.visited&&y.visited<=n);assert_eq!(a.cells(),next);assert_eq!(b.cells(),next);assert_eq!(a.backing(),ab);assert_eq!(b.backing(),bb);
    check_dirty(&b.dirty.as_ref().unwrap().0,n);assert_eq!(b.dirty.as_ref().unwrap().1.count,0);assert!(b.scratch.iter().all(|&v|v==0));raw=next;
   }
 }
}
#[test]fn no_row_wrap_no_diagonal_and_barrier_distinction(){
 let shape=Shape::new(2,2,2).unwrap();let mut raw=[7;8];let log=shape.index(1,0,0).unwrap();raw[log]=LOG;raw[shape.index(0,0,1).unwrap()]=UNKNOWN;raw[shape.index(1,1,0).unwrap()]=BARRIER;let mut b=World::<true>::new(shape,&raw,0).unwrap();let next=naive(2,2,2,&raw);b.step().unwrap();assert_eq!(b.cells(),next);assert_eq!(b.cells()[shape.index(0,1,0).unwrap()],7);assert_eq!(b.cells()[shape.index(0,0,1).unwrap()],UNKNOWN);assert_eq!(b.cells()[shape.index(1,1,0).unwrap()],BARRIER);
}
