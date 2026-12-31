// SPDX-License-Identifier: Apache-2.0
#[path="light.rs"]mod light;
use light::{Block,Grid,Lighting,Edit,WorkStats};
fn rnd(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
fn i(p:[usize;3],s:[usize;3])->usize{p[0]+s[0]*(p[2]+s[2]*p[1])}
fn pos(n:usize,s:[usize;3])->[usize;3]{[n%s[0],n/(s[0]*s[2]),n/s[0]%s[2]]}
// Independent synchronous relaxation (Bellman-style max-minus-one).
// No queue or incremental region; after 14 propagation rounds no further
// positive values can arrive from a source level 15.
fn oracle(s:[usize;3],blocks:&[Block])->Vec<u8>{
 let mut a=blocks.iter().map(|b|if *b==Block::Glowstone{15}else{0}).collect::<Vec<u8>>();
 let mut b=a.clone();
 let [w,h,d]=s;let stride=w*d;
 for _ in 0..15{
    let mut changed=false;
    for y in 0..h{for z in 0..d{for x in 0..w{
        let k=x+w*z+stride*y;
        let val=match blocks[k]{
          Block::Glowstone=>15,Block::Stone=>0,Block::Air=>{
            let mut mx=0;
            if x>0 {mx=mx.max(a[k-1]);}if x+1<w{mx=mx.max(a[k+1]);}
            if y>0 {mx=mx.max(a[k-stride]);}if y+1<h{mx=mx.max(a[k+stride]);}
            if z>0 {mx=mx.max(a[k-w]);}if z+1<d{mx=mx.max(a[k+w]);}
            mx.saturating_sub(1)
          }
        };
        b[k]=val;changed|=a[k]!=val;
    }}}
    std::mem::swap(&mut a,&mut b);
    if !changed{break}
 }
 a
}
fn compare(l:&Lighting,s:[usize;3],blocks:&[Block])->usize{
 assert_eq!(l.blocks(),blocks);
 let expected=oracle(s,blocks);assert_eq!(l.values(),expected);
 for (j,&v) in expected.iter().enumerate(){assert_eq!(l.value(pos(j,s)),Some(v));}
 for bad in [[usize::MAX,0,0],[0,s[1],0],[s[0],0,0],[0,0,s[2]]]{assert_eq!(l.value(bad),None)}
 expected.len()
}
fn mutate(l:&mut Lighting,s:[usize;3],blocks:&mut [Block],changes:&[Edit])->usize{
 let before=l.values().to_vec();let old_blocks=blocks.to_vec();let cap=l.queued_bitset_bytes();let stats=l.edit_adaptive(changes).unwrap();
 match stats.path {light::UpdatePath::Dirty=>{assert!(stats.stats.cells_reset<=blocks.len()/8);assert!(l.queued_bitset_bytes()>0)},light::UpdatePath::Full=>{assert_eq!(stats.stats.cells_reset,blocks.len());assert_eq!(l.queued_bitset_bytes(),cap)},light::UpdatePath::Noop=>{assert_eq!(l.queued_bitset_bytes(),cap)}};let stats=stats.stats;
 for e in changes{blocks[i(e.pos,s)]=e.block;}
 assert!(stats.cells_reset<=blocks.len()&&stats.queue_peak<=stats.cells_reset&&stats.pops==stats.pushes);
 if changes.is_empty()||changes.iter().all(|e|old_blocks[i(e.pos,s)]==e.block){
   assert_eq!(stats,WorkStats::default());assert_eq!(before,l.values());
 }
 // If no net mutation, conservative work allowed (duplicate order).
 let changed_positions=blocks.iter().zip(old_blocks).enumerate().filter_map(|(j,(a,b))|(a!=&b).then_some(pos(j,s))).collect::<Vec<_>>();
 // Values outside influence of every actual changed cell unchanged.
 for (j,(&a,&b)) in before.iter().zip(l.values()).enumerate(){
    if a!=b{let p=pos(j,s);assert!(changed_positions.iter().any(|c|(0..3).map(|k|p[k].abs_diff(c[k])).sum::<usize>()<=14));}
 }
 compare(l,s,blocks)
}
fn main() {
 let mut r=0x5b12978ac381u64;let mut cells=0;let mut batches=0;let mut invalid=0;
 for s in [[1,1,1],[1,1,128],[128,1,1],[1,128,1],[2,31,4],[18,19,20],[32,3,33],[40,35,37],[128,2,128]]{
    let grid=Grid::new(s).unwrap();
    let mut blocks=vec![Block::Air;grid.len()];
    for b in &mut blocks{*b=match rnd(&mut r)%100{0..=3=>Block::Glowstone,4..=39=>Block::Stone,_=>Block::Air};}
    let mut l=Lighting::new(grid,blocks.clone()).unwrap();assert_eq!(l.queued_bitset_bytes(),0);cells+=compare(&l,s,&blocks);
    for j in 0..140{
        // Frequent duplicates, both transient changes and exact noops.
        let n=(rnd(&mut r)%7+1)as usize;let mut edits=Vec::new();
        for _ in 0..n.min(grid.len()){
            let p=if j%5==0{[0;3]}else if j%7==0{s.map(|x|x-1)}else{pos(rnd(&mut r)as usize%grid.len(),s)};
            let block=[Block::Air,Block::Stone,Block::Glowstone][rnd(&mut r)as usize%3];edits.push(Edit{pos:p,block});
        }
        cells+=mutate(&mut l,s,&mut blocks,&edits);batches+=1;
        let before=l.values().to_vec();let orig=l.blocks().to_vec();
        let bad=[Edit{pos:[0;3],block:Block::Glowstone},Edit{pos:[0,s[1],0],block:Block::Stone}];
        assert!(l.edit_adaptive(&bad).is_err());assert_eq!(l.blocks(),orig);assert_eq!(l.values(),before);invalid+=1;
        if j%13==0{let duplicate=vec![Edit{pos:[0;3],block:Block::Air};grid.len()+1];assert!(l.edit_adaptive(&duplicate).is_err());assert_eq!(l.values(),before);invalid+=1;}
    }
 }
 // Walls and preserved outside-margin emitter: source removal, occlusion,
 // wall portal and reseed across narrow bbox boundary.
 let s=[128,33,128];let g=Grid::new(s).unwrap();let mut blocks=vec![Block::Air;g.len()];
 for p in [[7,15,17],[38,15,17],[52,15,17]]{blocks[i(p,s)]=Block::Glowstone;}
 let mut l=Lighting::new(g,blocks.clone()).unwrap();cells+=compare(&l,s,&blocks);
 let wall=(0..33).flat_map(|y|(0..128).map(move|z|Edit{pos:[22,y,z],block:Block::Stone})).collect::<Vec<_>>();
 cells+=mutate(&mut l,s,&mut blocks,&wall);batches+=1;
 for e in [[Edit{pos:[7,15,17],block:Block::Air}], [Edit{pos:[22,15,17],block:Block::Air}],[Edit{pos:[38,15,17],block:Block::Stone}],[Edit{pos:[22,15,17],block:Block::Glowstone}],[Edit{pos:[52,15,17],block:Block::Air}]]{
   cells+=mutate(&mut l,s,&mut blocks,&e);batches+=1;
 }
 for s in [[0,1,1],[129,1,1],[usize::MAX,1,1],[1,1,0]]{assert!(Grid::new(s).is_err());}
 println!("PASS independent adaptive synchronous block-light oracle {batches} mutation batches, {cells} exact cells, {invalid} invalid batches atomic, all changed values within Manhattan14");
}
