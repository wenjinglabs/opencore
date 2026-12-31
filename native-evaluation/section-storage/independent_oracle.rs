// SPDX-License-Identifier: Apache-2.0
#[path="storage.rs"]
mod storage;
use storage::{Section,Mode,StateId,CELLS};
fn rnd(s:&mut u64)->u64 { *s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn id(i:usize)->u32 { (i as u32).wrapping_mul(0x9e3779b9) }
fn compare(s:&Section,d:&[StateId;CELLS])->u64 {
    let mut out=[0;CELLS];s.copy_into(&mut out);
    assert_eq!(&out,d);
    for (i,&v) in d.iter().enumerate() {
        assert_eq!(s.get(i),Some(v));
        assert_eq!(s.get_xyz(i%16,i/256,(i/16)%16),Some(v));
    }
    for i in [16,usize::MAX]{
        assert_eq!(s.get_xyz(i,0,0),None);
        assert_eq!(s.get_xyz(0,i,0),None);
        assert_eq!(s.get_xyz(0,0,i),None);
    }
    assert_eq!(s.get(CELLS),None);
    assert!(s.promotion_peak_bytes()>=s.resident_bytes());
    CELLS as u64*3
}
fn main(){
    let mut checks=0;
    // In every width and palette slot, include the ≥7/8 sparse decode
    // shortcut at, just above, and just below boundary, with shuffled words.
    let mut r=0x54aa17a987884321;
    for n in [2usize,3,4,5,16,17,64] {
        for major in 0..n {
            for rare in [511,512,513] {
                // first n cells establish nonzero dominant slot position,
                // rest use positions shuffled to touch all packed lanes.
                let mut d=[id(major);CELLS];
                for (i,v) in d.iter_mut().take(n).enumerate(){*v=id(i);}
                let mut positions:Vec<usize>=(n..CELLS).collect();
                for i in (1..positions.len()).rev(){let j=rnd(&mut r) as usize%(i+1);positions.swap(i,j);}
                let alternatives:Vec<u32>=(0..n).filter(|&x|x!=major).map(id).collect();
                for (i,&position) in positions.iter().take(rare-(n-1)).enumerate(){d[position]=alternatives[i%alternatives.len()];}
                let mut s=Section::from_cells(&d);
                let bits=match n{2=>1,3..=4=>2,5..=16=>4,_=>8};
                assert_eq!(s.mode(),Mode::Packed(bits));
                checks+=compare(&s,&d);
                // create extinct entries and revive using existing/dead slot.
                for at in 0..n{
                    let value=id(at);
                    if value==id(major){continue}
                    for (i,v) in d.iter_mut().enumerate(){if *v==value{assert!(s.set(i,id(major)));*v=id(major)}}
                    checks+=compare(&s,&d);
                    let idx=rnd(&mut r) as usize%CELLS;
                    assert!(s.set(idx,value));d[idx]=value;
                    checks+=compare(&s,&d);
                }
                assert!(s.pin_hot_dense());assert_eq!(s.mode(),Mode::Dense);
                checks+=compare(&s,&d);
                assert!(s.dense_cells_mut().is_some());
                {
                    let a=s.dense_cells_mut().unwrap();
                    for i in 0..2048{let j=rnd(&mut r) as usize%CELLS;let v=if i%3==0{u32::MAX}else{id(i%2)};a[j]=v;d[j]=v;}
                    // all states opaque full width, invalid batch indices not
                    // part of slice API; normal safe slice only.
                    assert_eq!(a.get_mut(CELLS),None);
                }
                checks+=compare(&s,&d);
                let prev=s.resident_bytes();let tr=s.transitions();
                let uniq=d.iter().copied().collect::<std::collections::BTreeSet<_>>().len();
                assert_eq!(s.compact_when_cold(),uniq<=16);
                if uniq<=16{assert!(s.resident_bytes()*4<=prev*3);assert_eq!(s.transitions(),tr+1)}
                else{assert_eq!(s.transitions(),tr)}
                checks+=compare(&s,&d);
            }
        }
    }
    // Real churn with no explicit pin; hot dense batch checked separately.
    for n in [1usize,2,4,5,16,17,64,65,4096]{
      let mut d=[0;CELLS];for (i,v) in d.iter_mut().enumerate(){*v=id(i%n)}
      let mut s=Section::from_cells(&d);
      for step in 0..50000{
          let i=rnd(&mut r) as usize%CELLS;
          let value=if step%7==0{u32::MAX}else{id(rnd(&mut r)as usize%n)};
          let expected=d[i]!=value;
          let prev=s.transitions();let cap=s.resident_bytes();
          assert_eq!(s.set(i,value),expected);d[i]=value;
          if !expected {assert_eq!(prev,s.transitions());assert_eq!(cap,s.resident_bytes());}
          assert!(!s.set(usize::MAX,value));assert!(!s.set(CELLS,value));
          if step%97==0{checks+=compare(&s,&d);}
          if step%331==0 {let _=s.compact_when_cold();}
      }
      checks+=compare(&s,&d);
    }
    // 17 live remains dense even though allocating packed would save; cold
    // threshold 16 and 25% capacity condition, then exact cold reconstruction.
    let mut d=[0u32;CELLS];
    for i in 0..17 {d[i]=id(i);}
    let mut s=Section::from_cells(&d);
    assert!(s.pin_hot_dense()); assert!(!s.compact_when_cold());
    assert!(s.set(16,0));d[16]=0;
    assert!(s.compact_when_cold());assert_eq!(s.mode(),Mode::Packed(4));
    assert!(!s.compact_when_cold());checks+=compare(&s,&d);
    println!("PASS independent storage oracle; {checks} exact copy/index/xyz cell checks");
}
