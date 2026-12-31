// SPDX-License-Identifier: Apache-2.0
//! Independent synthetic section workloads, calibrated only to anonymous
//! aggregate cardinality and dominant-count histograms (not actual cells).
pub const CELLS:usize=4096;
pub const SECTIONS:usize=216;
pub const INITIAL_CARDINALITY:&[(usize,usize)]=&[(1,135),(5,2),(6,4),(7,6),(8,13),(9,4),(10,9),(11,6),(12,5),(13,5),(14,2),(15,1),(16,2),(17,4),(18,1),(19,1),(20,5),(21,4),(22,3),(23,1),(25,1),(27,1),(35,1)];
pub const RESTART_CARDINALITY:&[(usize,usize)]=&[(1,135),(5,2),(6,4),(7,6),(8,13),(9,4),(10,9),(11,6),(12,5),(13,5),(14,2),(15,1),(16,2),(17,4),(18,1),(19,1),(20,4),(21,4),(22,4),(23,1),(27,2),(35,1)];
pub const RESTART_DOMINANCE:&[(usize,usize,usize)]=&[(0,1023,0),(1024,2047,9),(2048,3071,36),(3072,3583,22),(3584,4095,14),(4096,4096,135)];
// No actual region/chunk coordinates, seed, state names, or correlation
// are used. These IDs are synthetic local indices, not a Registry ID.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Shape{InitialBalanced,RestartDominant}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Layout{Shuffled,RunGrouped}
pub struct Fixture{pub cells:Box<[u16;CELLS]>,pub cardinality:usize,pub dominant_count:usize}
fn next(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn shuffle<T>(s:&mut u64,a:&mut[T]){for i in (1..a.len()).rev(){let j=(next(s)%((i+1)as u64))as usize;a.swap(i,j);}}
fn counts(n:usize,dominant:usize)->Vec<usize>{
    assert!(n>0&&n<=CELLS&&dominant<=CELLS-n+1&&dominant>=CELLS.div_ceil(n));
    if n==1{return vec![CELLS]}
    let remaining=CELLS-dominant;let q=remaining/(n-1);let extra=remaining%(n-1);
    assert!(q>=1&&q+usize::from(extra>0)<=dominant);
    let mut c=vec![dominant];for i in 0..n-1{c.push(q+usize::from(i<extra));}c
}
pub fn generate(shape:Shape,layout:Layout,seed:u64)->Vec<Fixture>{
    let mut s=seed|1;
    let hist=match shape{Shape::InitialBalanced=>INITIAL_CARDINALITY,Shape::RestartDominant=>RESTART_CARDINALITY};
    let mut sizes=Vec::new();for &(n,c) in hist{sizes.extend(std::iter::repeat_n(n,c))}
    let mut bins=Vec::new();for &(lo,hi,n) in RESTART_DOMINANCE{if hi!=CELLS{bins.extend(std::iter::repeat_n((lo,hi),n))}}
    // Independent shuffle of the nonuniform dominance histogram; the
    // measured data do not establish the joint cardinality/dominance
    // distribution, so we deliberately fabricate no correlation claim.
    shuffle(&mut s,&mut bins);shuffle(&mut s,&mut sizes);
    let mut j=0;let mut result=Vec::with_capacity(SECTIONS);
    for n in sizes{
        let dom=if n==1{CELLS}else if shape==Shape::InitialBalanced{CELLS.div_ceil(n)}
        else{let (lo,hi)=bins[j];j+=1;
            let min=lo.max(CELLS.div_ceil(n));let max=hi.min(CELLS-n+1);
            assert!(min<=max);
            min+(next(&mut s)%(max-min+1)as u64)as usize
        };
        let mut cells=Box::new([0u16;CELLS]);let mut offset=0;
        let mut labels:Vec<_>=(0..n as u16).collect();shuffle(&mut s,&mut labels);
        for (label,count)in labels.into_iter().zip(counts(n,dom)){
            cells[offset..offset+count].fill(label);offset+=count;
        }
        assert_eq!(offset,CELLS);
        // Independent spatial RNG stream consumed for BOTH layouts,
        // so a layout experiment preserves every section's value multiset.
        let mut spatial=next(&mut s)|1;
        if layout==Layout::Shuffled{shuffle(&mut spatial,&mut cells[..]);}
        result.push(Fixture{cells,cardinality:n,dominant_count:dom});
    }
    assert_eq!(result.len(),SECTIONS);if shape==Shape::RestartDominant{assert_eq!(j,bins.len())}
    result
}
#[cfg(test)]mod tests{
    use super::*;
    use std::collections::BTreeMap;
    #[test]fn exact_marginals_and_deterministic(){
        for shape in [Shape::InitialBalanced,Shape::RestartDominant]{
          for layout in [Layout::Shuffled,Layout::RunGrouped]{
            for seed in [0,1,44,0x12345678,u64::MAX]{
              let a=generate(shape,layout,seed);let b=generate(shape,layout,seed);
              let mut hist=BTreeMap::new();let mut dom=[0usize;6];
              for (a,b)in a.iter().zip(&b){
                assert_eq!(a.cells,b.cells);
                let mut count=BTreeMap::new();for &x in a.cells.iter(){*count.entry(x).or_insert(0usize)+=1}
                assert_eq!(count.len(),a.cardinality);assert_eq!(*count.values().max().unwrap(),a.dominant_count);
                *hist.entry(a.cardinality).or_insert(0)+=1;
                let bin=RESTART_DOMINANCE.iter().position(|&(lo,hi,_)|(lo..=hi).contains(&a.dominant_count)).unwrap();
                dom[bin]+=1;
              }
              let expected=match shape{Shape::InitialBalanced=>INITIAL_CARDINALITY,Shape::RestartDominant=>RESTART_CARDINALITY};
              assert_eq!(hist,expected.iter().copied().collect());
              if shape==Shape::RestartDominant{assert_eq!(dom,std::array::from_fn::<_,6,_>(|i|RESTART_DOMINANCE[i].2));}
            }
          }
        }
    }
    #[test]fn different_layout_same_hist(){
        let a=generate(Shape::RestartDominant,Layout::Shuffled,1);let b=generate(Shape::RestartDominant,Layout::RunGrouped,1);
        // Both synthetic layouts have identical per-section multisets;
        // no claim either reflects actual spatial correlations.
        assert_eq!(a.iter().filter(|x|x.cardinality==1).count(),135);
        assert_eq!(b.iter().filter(|x|x.cardinality==1).count(),135);
        assert!(a.iter().zip(&b).any(|(a,b)|a.cells!=b.cells));
        for (a,b) in a.iter().zip(&b){
            assert_eq!(a.cardinality,b.cardinality);assert_eq!(a.dominant_count,b.dominant_count);
            let(mut aa,mut bb)=(a.cells.clone(),b.cells.clone());aa.sort_unstable();bb.sort_unstable();assert_eq!(aa,bb);
        }
    }
}
