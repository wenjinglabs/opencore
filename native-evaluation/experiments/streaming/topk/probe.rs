#[path="bounded.rs"] mod bounded;
use std::{hint::black_box,mem::size_of};
type Light=(i64,i32,i32);
type Mesh=(i64,i32,i32,[u64;4]);

fn rng(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
#[derive(Clone,Copy)]
enum Order{Random,Near,Far,Ties,Duplicate}
impl Order{fn name(self)->&'static str{match self{Self::Random=>"random",Self::Near=>"near_first",Self::Far=>"far_first",Self::Ties=>"equal_distance",Self::Duplicate=>"duplicates"}}}
trait Row:Copy+Ord+std::fmt::Debug{
 fn make(x:i32,z:i32,dist:i64,s:&mut u64)->Self;
 fn digest(self)->u64;
}
impl Row for Light{
 fn make(x:i32,z:i32,d:i64,_:&mut u64)->Self{(d,x,z)}
 fn digest(self)->u64{(self.0 as u64).rotate_left(10)^(self.1 as u64).rotate_left(36)^self.2 as u64}
}
impl Row for Mesh{
 fn make(x:i32,z:i32,d:i64,s:&mut u64)->Self{(d,x,z,[rng(s),rng(s),rng(s),rng(s)])}
 fn digest(self)->u64{(self.0,self.1,self.2).digest()^self.3.iter().fold(11u64,|d,x|d.rotate_left(4)^x)}
}
fn rows<T:Row>(n:usize,o:Order,seed:u64)->Vec<T>{
 let mut s=seed|1;
 let mut v=Vec::with_capacity(n);
 for i in 0..n{
   if matches!(o,Order::Duplicate)&&i>0&&i%3!=0{v.push(v[rng(&mut s) as usize%i]);continue}
   let x=(rng(&mut s)%1001) as i32-500; let z=(rng(&mut s)%1001) as i32-500;
   let d=if matches!(o,Order::Ties){0}else{i64::from(x)*i64::from(x)+i64::from(z)*i64::from(z)};
   v.push(T::make(x,z,d,&mut s));
 }
 if matches!(o,Order::Near){v.sort_unstable()}else if matches!(o,Order::Far){v.sort_unstable_by(|x,y|y.cmp(x))}
 v
}
#[inline(never)]
fn collect<T:Row>(input:&[T],k:usize,tmp:&mut Vec<T>){
 tmp.clear();
 #[cfg(candidate)]{
 let mut cutoff=None;
 for &v in input{bounded::push_nearest(tmp,k,&mut cutoff,v)}
 }
 #[cfg(not(candidate))]{let _=k;for &v in input{tmp.push(v)}}
 bounded::nearest_first(tmp,k);
}
fn functional<T:Row>()->(usize,u64){
 let mut count=0;let mut d=1u64;let mut tmp=Vec::new();
 for seed in [1,27,382,5199]{for n in [0,1,2,15,16,17,31,32,33,63,64,65,127,511,1024]{
 for order in [Order::Random,Order::Near,Order::Far,Order::Ties,Order::Duplicate]{
  let v=rows::<T>(n,order,seed);let mut want=v.clone();want.sort_unstable();
  for k in [0,1,2,3,8,15,16,17,31,32,33,63,64,127,255,n,n+1,usize::MAX]{
     collect(&v,k,&mut tmp);assert_eq!(tmp,&want[..n.min(k)]);
     for elem in &tmp{d=d.rotate_left(1)^elem.digest()}
     count+=1;
  }
 }}}
 (count,d)
}
#[cfg(target_os="linux")]
fn now()->u64{
 #[repr(C)] struct Ts{sec:i64,nsec:i64}
 unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
 let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);
 t.sec as u64*1_000_000_000+t.nsec as u64
}
#[cfg(not(target_os="linux"))] fn now()->u64{0}
fn case<T:Row>(name:&str,n:usize,k:usize,o:Order,rep:usize,carry:usize){
 let v=rows::<T>(n,o,789866);let mut expect=v.clone();expect.sort_unstable();expect.truncate(k);
 let mut tmp=Vec::with_capacity(carry);
 for _ in 0..3{collect(black_box(v.as_slice()),k,&mut tmp);assert_eq!(tmp,expect);}
 let cap=tmp.capacity();let start=now();
 for _ in 0..rep{collect(black_box(v.as_slice()),black_box(k),&mut tmp);black_box(tmp.as_slice());}
 let t=now()-start;
 let d=tmp.iter().fold(1u64,|a,x|a.rotate_left(1)^x.digest());assert_eq!(tmp,expect);
 println!("{name}_{}, {n},{k},{rep},{t},{cap},{},{d:016x}",o.name(),cap*size_of::<T>());
}
fn main(){
 if std::env::args().nth(1).as_deref()==Some("qa"){
  println!("light={:?} mesh={:?}",functional::<Light>(),functional::<Mesh>());return
 }
 case::<Light>("light",16384,8,Order::Random,90,0);
 case::<Mesh>("mesh",16384,32,Order::Random,60,0);
 case::<Mesh>("mesh",16384,32,Order::Near,60,0);
 case::<Mesh>("mesh",16384,32,Order::Far,60,0);
 case::<Mesh>("mesh",16384,512,Order::Random,40,0);
 case::<Mesh>("mesh",512,512,Order::Random,360,0);
 case::<Mesh>("mesh",256,32,Order::Random,600,0);
 case::<Mesh>("mesh",64,64,Order::Random,3000,0);
 case::<Mesh>("carried",16384,32,Order::Random,60,32768);
 case::<Mesh>("zero",16384,0,Order::Random,50,0);
}
