// Run under rustc --edition=2024 -C opt-level=3. Use the pinned repo A/B snippets.
#![allow(dead_code)]
mod adaptive { include!("batch.rs"); }
mod a { include!("../../../phone-bench/native/src/bounded_a.inc.rs"); }
mod b { include!("../../../phone-bench/native/src/bounded_b.inc.rs"); }
use std::hint::black_box;
type K=(i64,i32,i32,u32);
fn step(s:&mut u64)->u64 { *s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s }
fn keys(n:usize)->Vec<K>{
    (0..n as i32).map(|i|{let(x,z)=(i%128-64,i/128-64); (i64::from(x*x+z*z),x,z,1u32<<(i as u32%24))}).collect()
}
fn shuffle(v:&mut [K],seed:u64) {let mut rng=seed; for i in (1..v.len()).rev(){let j=(step(&mut rng)%(i as u64+1))as usize;v.swap(i,j);}}
fn workload(name:&str,n:usize)->Vec<K>{
    let mut v=keys(n);
    match name{
        "shuffled"=>shuffle(&mut v,0x346a_91c3),
        "descending"=>v.sort_unstable_by(|a,b|b.cmp(a)),
        "ascending"=>v.sort_unstable(),
        "all_equal"=>v.fill((5,-4,7,1)),
        "row_major"=>{},
        "late_break"=>{v.sort_unstable_by(|a,b|b.cmp(a)); if n>=17 {shuffle(&mut v[n*3/4..],0x346a_91c3);}},
        "early_break_desc"=>{v.sort_unstable_by(|a,b|b.cmp(a));if n>=4 {v.swap(1,2);}},
        "descending_runs"=>{shuffle(&mut v,0x346a_91c3);for block in v.chunks_mut(128){block.sort_unstable_by(|a,b|b.cmp(a));}},
        "mostly_desc_noise"=>{v.sort_unstable_by(|a,b|b.cmp(a));for i in (128..n-1).step_by(128){v.swap(i,i+1);}},
        "alternating_runs"=>{v.sort_unstable_by(|a,b|b.cmp(a));for (i,b) in v.chunks_mut(32).enumerate(){if i%2==0{b.reverse();}}},
        "tiered_reverse"=>{v.sort_unstable_by(|a,b|b.cmp(a));for (i,b) in v.chunks_mut(64).enumerate(){shuffle(b,0x341814+i as u64)}},
        "staircase_cross"=>{v.sort_unstable_by(|a,b|b.cmp(a));for b in v.chunks_mut(128){b.rotate_left(47)}},
        _=>unreachable!()
    }
    v
}
mod lanes {include!("lanes.rs");}
mod compact {include!("compact.rs");}
use std::cell::Cell;
thread_local! {static NS:Cell<u64>=const {Cell::new(0)};}
#[derive(Clone, Copy, Debug, Eq, PartialEq)] struct Count(K);
impl PartialOrd for Count {fn partial_cmp(&self,o:&Self)->Option<std::cmp::Ordering>{Some(self.cmp(o))}}
impl Ord for Count {fn cmp(&self,o:&Self)->std::cmp::Ordering{NS.with(|n|n.set(n.get()+1));self.0.cmp(&o.0)}}
fn take()->u64{ NS.with(|n|n.replace(0)) }
fn main(){println!("case,a,b,two_vec,lanes,compact");
for name in ["shuffled","descending","ascending","all_equal","row_major","late_break","early_break_desc","descending_runs","mostly_desc_noise","alternating_runs","tiered_reverse","staircase_cross"]{
 let v:Vec<Count>=workload(name,8192).into_iter().map(Count).collect();let k=64;let mut a=v.clone();take();a::nearest_first(&mut a,k);let an=take();
 let mut b=Vec::new();let mut hi=None;for &x in &v{b::push_nearest(&mut b,k,&mut hi,x)}b::nearest_first(&mut b,k);let bn=take();assert_eq!(a,b);
 let mut c=adaptive::BatchTopK::new(k);for &x in &v{c.push(x)}assert_eq!(a,c.finish());let cn=take();
 let mut c=lanes::BatchTopK::new(k);for &x in &v{c.push(x)}assert_eq!(a,c.finish());let dn=take();
 let mut c=compact::BatchTopK::new(k);for &x in &v{c.push(x)}assert_eq!(a,c.finish());let en=take();
 println!("{name},{an},{bn},{cn},{dn},{en}");
}}
