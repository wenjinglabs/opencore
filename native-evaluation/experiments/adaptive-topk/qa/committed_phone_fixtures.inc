// Verbatim from native-evaluation/phone-bench/native/src/lib.rs at 9305a854
fn step(s:&mut u64)->u64 { *s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s }
type Key=(i64,i32,i32,u32);
fn keys(n:usize,seed:u64,desc:bool)->Vec<Key>{
    let mut rng=seed;
    let mut v:Vec<_>=(0..n as i32).map(|i|{
        let (x,z)=(i%128-64,i/128-64);(i64::from(x*x+z*z),x,z,1u32 << ((i as u32)%24))
    }).collect();
    if desc{v.sort_unstable_by(|a,b|b.cmp(a))}else{for i in (1..v.len()).rev(){let j=(step(&mut rng) % (i as u64+1))as usize;v.swap(i,j);}}
    v
}
pub(super) fn fixture(desc:bool)->Vec<Key>{keys(8192,0x346a_91c3,desc)}
