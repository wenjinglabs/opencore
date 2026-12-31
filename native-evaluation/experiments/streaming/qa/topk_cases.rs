mod bounded;
use bounded::{push_nearest,nearest_first};
fn rand(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn main(){
 let mut stream=Vec::new();let mut checked=0usize;let mut items=0usize;
 for n in [0usize,1,2,3,30,31,32,33,63,64,65,127,128,129,511,1024,4095,10001]{
 for k in [0usize,1,2,3,15,16,17,31,32,33,63,64,127,n,n+1,usize::MAX]{
 for trace in 0..=7u64{let mut rng=(5+n as u64).wrapping_mul(191);
 let mut oracle=Vec::new();stream.clear();let mut cutoff=None;
 for i in 0..n{let r=rand(&mut rng);let v=match trace{
 0=>(i as i32,0,0,0u64),
 1=>((n-i)as i32,0,0,0),
 2=>(0,0,0,0),
 3=>(1,(r%3)as i32,0,r%13),
 4=>(if i%2==0{0}else{2},0,(i%23)as i32, r),
 5=>((r%7)as i32,(r%17)as i32,(r%43)as i32,r%133),
 6=>((n.saturating_sub(i/13))as i32,(r%3)as i32,0,r%13),
 _=>((r%11)as i32,(r%611)as i32,(r%61)as i32,r)};
 oracle.push(v);push_nearest(&mut stream,k,&mut cutoff,v);
 if k!=usize::MAX{assert!(stream.len()<k.saturating_mul(2).max(32));}
 }
 nearest_first(&mut stream,k);oracle.sort_unstable();oracle.truncate(k);assert_eq!(stream,oracle);
 checked+=1; items+=n;
 }}}
 println!("topk selection: {} cases {} tuple insertions; final exact sorted output/length bound OK",checked,items);
}
