use base::paletted::{PalettedContainer as B, Strategy as BS};
use trial::paletted::{PalettedContainer as T, Strategy as TS};

fn check(b:&B,t:&T,v:&[u32]){
 let bw=b.to_wire(); let tw=t.to_wire();
 // Exact leading width, palette in order, and word sequence; hence byte-identical
 // for any fixed serializer writing these fields. Also check incoming source of truth.
 assert_eq!(bw,tw);
 let bp=b.pack();let tp=t.pack();
 assert_eq!(bp.bits,tp.bits);assert_eq!(bp.palette,tp.palette);assert_eq!(bp.data,tp.data);
 for (i,&x) in v.iter().enumerate(){assert_eq!(b.get(i),x);assert_eq!(t.get(i),x);}
 let b2=B::from_wire(b.strategy(),bw.0,bw.1,bw.2.to_vec()).unwrap();
 let t2=T::from_wire(t.strategy(),tw.0,tw.1,tw.2.to_vec()).unwrap();assert_eq!(b2.to_wire(),t2.to_wire());
 let b3=B::from_packed(b.strategy(),bp.palette,bp.data.as_deref()).unwrap();
 let t3=T::from_packed(t.strategy(),tp.palette,tp.data.as_deref()).unwrap();assert_eq!(b3.to_wire(),t3.to_wire());
 for (i,&x) in v.iter().enumerate(){assert_eq!(b2.get(i),x);assert_eq!(t2.get(i),x);assert_eq!(b3.get(i),x);assert_eq!(t3.get(i),x);}
}

fn main(){
 let mut case_count=0u32;
 for biomes in [false,true]{let (s,q)=if biomes{(BS::biomes(7),TS::biomes(7))}else{(BS::blocks(16),TS::blocks(16))};
 let n=s.entries();let max=if biomes{127u32}else{65535u32};
 for scenario in 0..12{
   let mut v:Vec<u32>=(0..n).map(|i|match scenario{
    0=>0,1=>max,2=>if i==0 {3} else {2},3=>if i==n-1 {3} else {2},4=>(i%2) as u32,5=>(i%16) as u32,
    6=>(i%17) as u32,7=>max-(i%32) as u32,8=>(i as u32*37179+8443)%(max+1),9=>(i/16%4) as u32,
    10=>(i%9) as u32,_=>if i==n/2{0}else{1}
    }).collect();
   let mut b=B::from_values(s,&v);let mut t=T::from_values(q,&v);check(&b,&t,&v);
   for (i,x) in [(0,9),(n-1,4),(n/2,8),(n/2,8)]{let old=std::mem::replace(&mut v[i],x);assert_eq!(b.set(i,x),old);assert_eq!(t.set(i,x),old);}
   check(&b,&t,&v);case_count+=1;
 }
 }

 // Same OS thread: up/down changes to palette base, width and shape need to
 // leave no stale IDs. The first-occurrence order is independently checked.
 for turn in 0..20 {
   let n=4096; let case=turn%10; let v:Vec<u32>=(0..n).map(|i|{
    let j=(i * 271 + 29)%4096;
    match case {
       0=>61231+(j%32) as u32, 1=>(j%17) as u32, 2=>61100+j as u32,
       3=>if j<16{j as u32}else{0xff00_0000+(j%17) as u32},
       4=>u32::MAX-(j%31) as u32,5=>(j as u32).wrapping_mul(41389321),
       6=>if i==0{u32::MAX}else{8},7=>if i==n-1{u32::MAX}else{8},
       8=>u32::MAX-4095+j as u32,_=>0xffff_u32.wrapping_sub((j%24) as u32)
    }
   }).collect();
   let b=B::from_values(BS::blocks(32),&v);let t=T::from_values(TS::blocks(32),&v);
   check(&b,&t,&v);let bp=b.pack();let tp=t.pack();let mut seen=std::collections::HashSet::new();
   let ordered:Vec<_>=v.iter().copied().filter(|&v|seen.insert(v)).collect();
   assert_eq!(bp.palette,ordered);assert_eq!(tp.palette,ordered);case_count+=1;
 }

 for bio in [false, true] {
   let (s,q)=if bio{(BS::biomes(7),TS::biomes(7))}else{(BS::blocks(16),TS::blocks(16))};
   let n=s.entries();
   for k in [1,2,3,15,16,17,n/2,n-2,n-1] {
     let v:Vec<_>=(0..n).map(|i|if i<k{37}else{(i%31) as u32}).collect();
     check(&B::from_values(s,&v),&T::from_values(q,&v),&v);case_count+=1;
   }
 }
 println!("baseline/candidate matched {case_count} scenarios (24 before/after edits, 20 sequential on same worker, 18 first-difference positions): all cells, wire representation, disk representation and decoding");
}
