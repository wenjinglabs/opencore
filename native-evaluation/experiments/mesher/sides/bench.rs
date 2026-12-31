// Harness only. No assets, full renderer dependencies, or GPU calls.
use std::hint::black_box;
type Ends = [u32; 14];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Trace { pairs: [(u32,u32);14], len: usize }
impl Trace { fn push(&mut self, start: u32, count: u32) { assert!(count>0);self.pairs[self.len]=(start,count);self.len+=1; } }
// Independent specification: select each nonempty material slot, coalescing consecutive *indices*.
fn spec(ends: Ends, grouped: bool, split: bool, mask:u8, part:u8) -> Trace {
    let mut out = Trace::default(); let mut start=0;
    for (n,end) in ends.into_iter().enumerate() {
        let (bucket,mat) = if grouped {(n%7, n/7+1)} else {(n/2,n%2+1)};
        if start!=end && mask&(1<<bucket)!=0 && (!split || part==0 || usize::from(part)==mat) {
            if out.len>0 && {let (s,c)=out.pairs[out.len-1];s+c==start} {out.pairs[out.len-1].1+=end-start;}
            else {out.push(start,end-start);}
        }
        start=end;
    } out
}
fn check(ends:Ends,g:bool,s:bool,mask:u8,p:u8) {
    let q = a::make(ends,g,s,[0.;7]);let r=b::make(ends,g,s,[0.;7]);
    let want=spec(ends,g,s,mask,p);
    let(mut t,mut u)=(Trace::default(),Trace::default());
    a::trace(&q,mask,p,|i,n| t.push(i,n));b::trace(&r,mask,p,|i,n| u.push(i,n));
    assert_eq!(want,t,"old g={g} s={s} m={mask} p={p} {ends:?}");assert_eq!(want,u,"new g={g} s={s} m={mask} p={p} {ends:?}");
}
fn rng(x:&mut u64) -> u32 {*x ^= *x<<13;*x^=*x>>7;*x ^= *x<<17;(*x>>16) as u32}
fn prefix(mut sizes: Ends) -> Ends {let mut total=0; for s in &mut sizes {total+=*s;*s=total;} sizes}
fn geometric_mask(eye:[f32;3],low:f32,planes:[f32;7])->u8 {let d=1./16.;
    let seen=[eye[0]>planes[0]-d,eye[2]>planes[1]-d,true,eye[1]>planes[3]-d,eye[2]<planes[4]+d,eye[0]<planes[5]+d,low<planes[6]+d];
    seen.into_iter().enumerate().fold(0,|m,(i,b)|m|((b as u8)<<i))
}
fn oracle(){
  let mut seed=0x57312dd227u64;let mut count=0u64;
  // Every occupancy pattern, exhaustive view masks on target path; other modes sampled and randomized.
  for occupancy in 0u32..1<<14 {
    let ends=prefix(std::array::from_fn(|n| ((occupancy>>n)&1)*(1+n as u32)));
    for mask in 0..128 {check(ends,false,true,mask,0);count+=1;}
    for g in [false,true] {for s in [false,true] {for p in 0..3 {check(ends,g,s,rng(&mut seed) as u8,p);count+=1;}}}
  }
  // Empty set and all possible single large slot indices up to u32::MAX.
  for n in 0..14 {let ends=std::array::from_fn(|i|if i>=n {u32::MAX} else {0});
    for g in [false,true] {for s in [false,true] {for p in 0..3 {for mask in 0..128 {check(ends,g,s,mask,p);count+=1;}}}}}
  let edges=[0.,-0.,-1./16.,1./16.,f32::from_bits(0x3d7fffff),f32::from_bits(0x3d800001),f32::NAN,f32::INFINITY,f32::NEG_INFINITY,1e8,-1e8];
  let mut geometric=0;
  for _ in 0..4096 {
    let ends = prefix(std::array::from_fn(|_|rng(&mut seed)%4));
    let mut coord=||edges[rng(&mut seed) as usize%edges.len()];
    let eye=std::array::from_fn(|_|coord()); let low=coord();let planes=std::array::from_fn(|i| if i%2==0 {coord()} else {0.});
    let mask=geometric_mask(eye,low,planes);
    for g in [false,true] {for s in [false,true] {let a=a::make(ends,g,s,planes);let b=b::make(ends,g,s,planes);
      for p in 0..3 {for all in [false,true] {
        let expected=spec(ends,g,s,if all {127} else {mask},p);let(mut t,mut u)=(Trace::default(),Trace::default());
        if all {a::every(&a,p,|i,n| t.push(i,n));b::every(&b,p,|i,n| u.push(i,n));}
        else {a::visible(&a,eye,low,p,|i,n|t.push(i,n));b::visible(&b,eye,low,p,|i,n|u.push(i,n));}
        assert_eq!(expected,t);assert_eq!(expected,u);geometric+=1;
      }} }}
  }
  println!("oracle,mask_triples,{count},view_and_every_triples,{geometric}");
}

#[repr(C)] struct Timespec {sec:i64,ns:i64}
unsafe extern "C" {fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn now()->u64 {let mut t=Timespec{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.ns as u64}
struct Sample<S>{mesh:S, eye:[f32;3], low:f32, p:u8}
fn fixtures(name:&str)->(Vec<Sample<a::Sides>>,Vec<Sample<b::Sides>>){
    let(mut aa,mut bb)=(Vec::new(),Vec::new());let mut seed=0xfacebedad06u64;
    for j in 0..1024 {
        let sizes=std::array::from_fn(|i|{let n=rng(&mut seed)%16+1;match name {
            "empty"=>0,"sparse" if (i+j)%5!=0=>0,"opaque_only" if i%2==1=>0,
            "unsorted" if i!=4=>0,_=>n}});
        let ends=prefix(sizes);let group=name.starts_with("grouped");let split=name!="unsorted";
        let p=match name {"grouped_part"|"ungrouped_part"|"unsorted"=>1+(j%2) as u8,_=>0};
        let planes=std::array::from_fn(|_|(rng(&mut seed)%17) as f32);
        let mut v=||((rng(&mut seed)%121) as i32-48) as f32/2.;
        let eye=[v(),v(),v()];let low=eye[1]-v().abs();
        aa.push(Sample{mesh:a::make(ends,group,split,planes),eye,low,p});
        bb.push(Sample{mesh:b::make(ends,group,split,planes),eye,low,p});
    }(aa,bb)
}
macro_rules! timed {($name:ident,$module:ident)=>{
    #[inline(never)] fn $name(x:&[Sample<$module::Sides>], cycles:usize)->(u64,u64){
        let start=now();let mut sum=0u64;
        for _ in 0..cycles {for v in black_box(x) {
            $module::visible(&v.mesh,v.eye,v.low,v.p,|i,n|{
                sum=sum.wrapping_mul(0x100000001b3) ^ ((i as u64)<<32 | n as u64);
            });
        }}black_box(sum);(now()-start,sum)
    }
}}
timed!(time_a,a);timed!(time_b,b);
fn bench(){
    let mut args=std::env::args().skip(2);
    let cycles:usize=args.next().map(|s|s.parse().unwrap()).unwrap_or(128);
    let pairs:usize=args.next().map(|s|s.parse().unwrap()).unwrap_or(24);
    assert!(cycles>0 && pairs>0);
    println!("case,pair,order,mesh_queries,a_thread_ns,b_thread_ns,trace_checksum");
    for c in ["dense","opaque_only","sparse","unsorted","empty","ungrouped_part","grouped_all","grouped_part"] {
        let (aa,bb)=fixtures(c);assert_eq!(time_a(&aa,3).1,time_b(&bb,3).1);
        for pair in 0..pairs {let ((at,ax),(bt,bx))=if pair%2==0 {(time_a(&aa,cycles),time_b(&bb,cycles))}
            else {let b=time_b(&bb,cycles);let a=time_a(&aa,cycles);(a,b)};
            assert_eq!(ax,bx);println!("{c},{pair},{},{},{at},{bt},{ax:016x}",if pair%2==0{"AB"}else{"BA"},aa.len()*cycles);}
    }
}
fn main(){match std::env::args().nth(1).as_deref(){Some("bench")=>bench(),Some("oracle")=>oracle(),_=>panic!("choose oracle or bench")}}
