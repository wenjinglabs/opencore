#[inline(never)] fn route(x:u64)->u64 { if x&1==0 { x.wrapping_mul(3) } else { x.wrapping_mul(7) } }
fn main(){let n=std::env::args().nth(1).unwrap_or("1000".into()).parse::<u64>().unwrap();let mut v=0u64;for i in 0..n {v=v.wrapping_add(route(std::hint::black_box(i)));}println!("{v}");}
