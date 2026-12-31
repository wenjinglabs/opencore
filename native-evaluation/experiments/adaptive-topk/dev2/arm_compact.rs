#![allow(dead_code)]
mod batch {include!("batch.rs");}
mod lanes {include!("compact.rs");}
type Key=(i64,i32,i32,u32);
#[inline(never)] pub fn select_two(input:&[Key],room:usize)->Vec<Key>{
    let mut x=batch::BatchTopK::new(room);
    for &k in input{x.push(k)}
    x.finish().to_vec()
}
#[inline(never)] pub fn select_lanes(input:&[Key],room:usize)->Vec<Key>{
    let mut x=lanes::BatchTopK::new(room);
    for &k in input{x.push(k)}
    x.finish().to_vec()
}
