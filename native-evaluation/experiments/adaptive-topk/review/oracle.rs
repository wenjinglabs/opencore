// Independent exact multiset oracle. Run with both absolute paths supplied at compilation.
mod ring { include!(env!("RING_RS")); }
mod batch { include!(env!("BATCH_RS")); }
use std::collections::BTreeMap;
type K=(i64,i32,i32,[u64;4]);
fn oracle(rows:&[K],k:usize)->Vec<K> {
 let mut m=BTreeMap::new();
 for &row in rows{*m.entry(row).or_insert(0usize)+=1;}
 m.into_iter().flat_map(|(row,n)|std::iter::repeat(row).take(n)).take(k).collect()
}
fn key(i:i64)->K{(i,i as i32,(i+1)as i32,[i as u64,17,2,3])}
fn check(rows:&[K],k:usize,carry:usize,label:&str)->(usize,usize){
 let want=oracle(rows,k);
 let mut scratch=Vec::with_capacity(carry);
 // Nonempty stale scratch must never reenter output.
 if carry>0 {scratch.push((i64::MIN,0,0,[0;4]));}
 let mut a=ring::Adaptive::with_scratch(k,scratch);
 let mut d=batch::BatchTopK::new(k);
 for &v in rows {a.push(v); d.push(v);}
 let a=a.finish(); assert_eq!(a,want,"ring {label} k={k}");
 assert!(a.capacity()>=carry,"ring silently shrank inherited highwater");
 assert_eq!(d.finish(),want,"batch {label} k={k}");
 assert_eq!(d.finish(),want,"batch 2nd finish {label} k={k}");
 let mem=d.scratch_bytes(); d.clear();
 assert_eq!(d.scratch_bytes(),mem,"batch silently shrank highwater");
 let entry=key(3); d.push(entry); assert_eq!(d.finish(),if k==0 {&[][..]} else {std::slice::from_ref(&entry)},"batch reuse");
 (a.capacity()*std::mem::size_of::<K>(),mem)
}
fn main(){
 let alpha=[(3,-2,-3,[0,0,0,1]),(3,-2,-3,[0,0,0,0]),(3,-1,-3,[0,0,0,0])];
 let mut checks=0usize;
 for n in 0..=8 {
  for enc in 0..3usize.pow(n) {
   let mut e=enc; let s=(0..n).map(|_|{let v=alpha[e%3];e/=3;v}).collect::<Vec<_>>();
   for k in [0,1,2,3,5,8,usize::MAX/2+1,usize::MAX]{check(&s,k,0,"exhaustive"); checks+=1;}
  }
 }
 // Every ring cursor at first break: above/below/equal to historic cutoff, one
 // exact tie, then new minima and maxima. light distance equal too; mesh mask
 // differs in last u64, and x and z carry signed boundaries.
 for k in [1usize,2,3,7,16,17,31,32,33,63,64,65,127] {
  for run in 1..=3*k+1 {
   let prefix=(0..run).rev().map(|i|{let mut p=(7,i32::MIN,i32::MAX,[0;4]);p.3[3]=i as u64;p}).collect::<Vec<_>>();
   for at in [0,1,k.saturating_sub(1),k,k+1,run,run+1] {
    let mut v=prefix.clone();
    let mut change=*v.last().unwrap(); change.3[3]=at as u64;
    v.extend([change,change,(7,i32::MIN,i32::MAX,[0;4]),key(i64::MIN),key(i64::MAX-1),*prefix.first().unwrap()]);
    for j in 0..2*k {v.push(key(((j*13+k)%37)as i64-20));}
    check(&v,k,0,"ring wraps/late break");checks+=1;
   }
  }
 }
 let v=(0..16384).rev().map(key).collect::<Vec<_>>();
 let cap0=check(&v,64,0,"fresh descending");
 let cap1=check(&v,64,32768,"carried descending");checks+=2;
 // from descending into inversion into descending again, after one prior
 // complete bounds/flush. No prepass/order hint; same keys for all candidates.
 let mut quasi=v.clone();quasi.swap(0,1);
 let cap2=check(&quasi,64,0,"single first swap");checks+=1;
 println!("verified {checks} exact multiset/capacity cases; full mesh key {} B; (ring,batch) bytes fresh {:?}, carried {:?} [batch always fresh at input], early swap {:?}",std::mem::size_of::<K>(),cap0,cap1,cap2);
}
