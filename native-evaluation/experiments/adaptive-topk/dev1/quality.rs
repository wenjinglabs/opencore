// Exceptional transition-heavy inputs, plus all ternary sequences up to length 10.
#[cfg(not(feature="reentry"))] mod adaptive { include!("adaptive.rs"); }
#[cfg(feature="reentry")] mod adaptive { include!("adaptive_reentry.rs"); }
use adaptive::Adaptive;
fn case<T:Ord+Copy+std::fmt::Debug>(v:&[T],k:usize)->Vec<T>{
    let mut s=Adaptive::new(k);for &x in v{s.push(x);} let got=s.finish();
    let mut expect=v.to_vec();expect.sort();expect.truncate(k);assert_eq!(got,expect);
    got
}
fn main() {
    let mut ncases=0;
    for n in 0..=10u32{for mut x in 0..3u32.pow(n){let v:Vec<_>=(0..n).map(|_|{let y=x%3;x/=3;y}).collect();
        for k in 0..=n as usize+1{case(&v,k);ncases+=1;} }}
    let mut switches=0;
    for k in [0usize,1,2,3,7,15,16,17,31,32,33,63,64,65,usize::MAX]{
        for i in 0..260 {
            let mut v:Vec<_>=(0..768i32).map(|x|(-x,((x/7)%4)as u32)).collect();
            v.swap(i,i+1);
            let mut rng=i as u64+1;for j in (i+2..v.len()-1).step_by(59){rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;
                if rng%2==0{v[j]=v[(rng as usize)%j];}}
            case(&v,k);switches+=1;
        }
    }
    println!("PASS {ncases} exhaustive ternary vector/room cases + {switches} patterned run/transition/room cases");
}
