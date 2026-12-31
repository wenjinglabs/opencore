mod m { include!("batch.rs"); }
mod l { include!("compact.rs"); }
fn main(){
 let mut count=0;
 for r in [0,1,2,3,4,7,8,9,15,16,17,31,32,33,63,64,65,120,usize::MAX/2,usize::MAX]{
  let mut a=m::BatchTopK::new(r); let mut b=l::BatchTopK::new(r);
  for n in [0,1,2,3,4,7,8,9,15,16,17,31,32,33,63,64,65,120,127,128,190,256,512]{
   for seed in 1..=43u64 { let mut v=Vec::new();let mut s=seed; a.clear();b.clear();
    for i in 0..n {s^=s<<13;s^=s>>7;s^=s<<17;
     let x=match seed%8 {
      0=>(0,1,2,3), 1=>(i,1,1,0), 2=>(n-i,1,1,0), 3=>(n-i+(i%10),i%3,8,0),
      4=>((i/7)%2,(n-i)%9,i%4,3), 5=>((i/4)%3,1,(s%6)as i32,2),
      6=>((i/17)%2,(s%17)as i32,(s%2)as i32,1), _=>((s%9)as i32,(s%17)as i32,(s%6)as i32,(s%7)as i32) };
     v.push(x);a.push(x);b.push(x);
     if (i+1)%67==0 { let mut q=v.clone(); q.sort_unstable();q.truncate(r);assert_eq!(a.finish(),q);assert_eq!(b.finish(),q); }
    }
    v.sort_unstable();v.truncate(r);assert_eq!(a.finish(),v);assert_eq!(b.finish(),v);
    count+=1;
   }
  }
 }
 println!("both-implementations: {count} vector/room/seed traces incl. repeat finish + resume; all PASS");
}
