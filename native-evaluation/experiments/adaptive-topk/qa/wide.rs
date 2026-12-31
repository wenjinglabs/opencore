// Beyond coordinate-unique phone fixtures: force full four-word mesh mask tie breakers to affect cutoff.
mod a{include!(env!("BASE"));} mod b{include!(env!("V1"));}mod cand{include!(env!("VARIANT"));}
include!(env!("ADAPTER"));
fn step(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn main(){let mut s:u64=73493313;let mut tests=0;
 for seed in 0..64{let n=64+seed*17; let mut v=Vec::new();
 for _ in 0..n{let t=step(&mut s);let q=t%73; let p=t%5; let x=(0i64,0i32,0i32,[q%3,q%5,if p==0{0}else{q%17},if p==0{u64::MAX}else{q%59}]);
 v.push(x);if t%3==0{v.push(x)}}
 if seed%3!=0{v.sort_unstable_by(|a,b|b.cmp(a)); if seed%3==1{let n=v.len();v.swap(0,2);v.swap(n-3,n-2);}}
 for k in [0,1,3,16,31,32,33,63,64,65,v.len(),usize::MAX]{
 let mut expected=v.clone();expected.sort();expected.truncate(k);
 let mut aa=v.clone();a::nearest_first(&mut aa,k);assert_eq!(aa,expected);
 let mut bb=Vec::new();let mut cutoff=None;for &x in &v{b::push_nearest(&mut bb,k,&mut cutoff,x)}b::nearest_first(&mut bb,k);assert_eq!(bb,expected);
 collect_into(Vec::new(),&v,k,&mut |got,bytes|{assert_eq!(got,expected);assert!(bytes<=capacity_bound(k,v.len(),0)*48);});tests+=1;
 }
 }println!("PASS {tests} wide 48B tuple tie-heavy oracle cases, coordinates constant, all four mask words determine rank");}
