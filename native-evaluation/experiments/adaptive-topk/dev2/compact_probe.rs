// Run under rustc --edition=2024 -C opt-level=3. Use the pinned repo A/B snippets.
#![allow(dead_code)]
mod adaptive { include!("compact.rs"); }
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
#[repr(C)] struct Ts {sec:i64,nsec:i64}
unsafe extern "C" {fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn now()->u64 {let mut t=Ts{sec:0,nsec:0}; assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.nsec as u64}
#[inline(never)]
fn time<const IMPL:u8>(input:&[K],room:usize,reps:usize,expect:&[K],fresh:bool)->(u64,usize) {
    let mut v=Vec::new();
    let mut c=adaptive::BatchTopK::new(room);
    let t=now();
    for _ in 0..reps{
        if fresh {v=Vec::new(); c=adaptive::BatchTopK::new(room)}
        if IMPL==2 {
            c.clear();
            for &row in black_box(input) {c.push(row);}
            black_box(c.finish());
        }else{
            v.clear();
            let mut cutoff=None;
            for &row in black_box(input){
                if IMPL==0{v.push(row)}else{b::push_nearest(&mut v,room,&mut cutoff,row);}
            }
            if IMPL==0{a::nearest_first(&mut v,room)}else{b::nearest_first(&mut v,room)}
        }
        if IMPL!=2 {black_box(v.as_slice());}
    }
    let ns=now()-t; if IMPL==2 {assert_eq!(c.finish(),expect); (ns,c.scratch_bytes())} else {assert_eq!(v,expect); (ns,v.capacity()*size_of::<K>())}
}
fn main() {
    println!("case,round,order,a_ns,b_ns,c_ns,a_scratch_bytes,b_scratch_bytes,c_scratch_bytes");
    let n=8192; let k=64; let reps=24; let fresh=std::env::args().nth(1).as_deref()==Some("fresh");
    for name in ["shuffled","descending","ascending","all_equal","row_major","late_break","early_break_desc","descending_runs","mostly_desc_noise","alternating_runs","tiered_reverse","staircase_cross"] {
        let v=workload(name,n);let mut expected=v.clone();expected.sort_unstable();expected.truncate(k);
        let run=|i|match i{
            0=>time::<0>(&v,k,reps,&expected,fresh),
            1=>time::<1>(&v,k,reps,&expected,fresh),
            2=>time::<2>(&v,k,reps,&expected,fresh),
            _=>unreachable!(),
        };
        for i in 0..3 {run(i);}
        let permutations=[[0,1,2],[1,2,0],[2,0,1],[2,1,0],[1,0,2],[0,2,1]];
        for r in 0..18{
            let order=permutations[r%6];let mut xs=[(0,0);3];
            for i in order {xs[i]=run(i);}
            println!("{name},{r},{}{}{},{} ,{},{},{},{},{}",(b'A'+order[0] as u8)as char,(b'A'+order[1] as u8)as char,(b'A'+order[2] as u8)as char,xs[0].0,xs[1].0,xs[2].0,xs[0].1,xs[1].1,xs[2].1);
        }
    }
}
