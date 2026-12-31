#![allow(dead_code)]
#[path="../dev62/upstream/crates/horizon-core/src/storage.rs"] mod storage;
mod old_inspect; mod new_inspect;
fn parity(v:&[u32]) { let a=old_inspect::review_ids(v); let b=new_inspect::review_ids(v); assert_eq!(a,b); for (val,id) in v.iter().zip(&b.1){assert_eq!(*val,b.0[*id as usize]);}}
fn main(){
 let mut cases=0;
 for n in [0,1,16,17,18,64,4096,65534,65535,65536,65537]{
    for offset in [0u32,1,40000,65520,65536,u32::MAX-8]{
        let v:Vec<_>=(0..n as u32).map(|i| offset.wrapping_add(i)).collect(); parity(&v);cases+=1;
    }
 }
 for span in (18u32..5018).step_by(17){
    let n=4096; let offset=(65536-span)*(span%3)/2;
    let v:Vec<_>=(0..n).map(|i|offset+(i*623)%span).collect(); parity(&v); cases+=1;
 }
 for i in [0,1,16,17,4095] { let mut v:Vec<_>=(0..4096).map(|x|65500+x%35).collect(); v[i]=65536;parity(&v);cases+=1; }
 let mut v:Vec<_>=(0..65535).collect();v.reverse();parity(&v);cases+=1;
 println!("dense_internal_ids_paired_cases={cases} covers_guard,exact_sentinel,maxvalue,shifting_spans,early_and_late_fallback");
}
