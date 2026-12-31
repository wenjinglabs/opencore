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
    let q = a::make(ends,g,s,[0.;7]);let r=b::make(ends,g,s,[0.;7]);let z=c::make(ends,g,s,[0.;7]);let qd=d::make(ends,g,s,[0.;7]);
    let want=spec(ends,g,s,mask,p);
    let(mut t,mut u,mut v,mut w)=(Trace::default(),Trace::default(),Trace::default(),Trace::default());
    a::trace(&q,mask,p,|i,n|t.push(i,n));b::trace(&r,mask,p,|i,n|u.push(i,n));c::trace(&z,mask,p,|i,n|v.push(i,n));d::trace(&qd,mask,p,|i,n|w.push(i,n));
    assert_eq!(want,t,"old g={g} s={s} m={mask} p={p} {ends:?}");
    assert_eq!(want,u,"inline g={g} s={s} m={mask} p={p} {ends:?}");
    assert_eq!(want,v,"bitset g={g} s={s} m={mask} p={p} {ends:?}");assert_eq!(want,w,"adaptive g={g} s={s} m={mask} p={p} {ends:?}");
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
    for g in [false,true] {for s in [false,true] {let a=a::make(ends,g,s,planes);let b=b::make(ends,g,s,planes);let c=c::make(ends,g,s,planes);let d=d::make(ends,g,s,planes);
      for p in 0..3 {for all in [false,true] {
        let expected=spec(ends,g,s,if all {127} else {mask},p);let(mut t,mut u,mut v,mut w)=(Trace::default(),Trace::default(),Trace::default(),Trace::default());
        if all {a::every(&a,p,|i,n| t.push(i,n));b::every(&b,p,|i,n| u.push(i,n));c::every(&c,p,|i,n| v.push(i,n));d::every(&d,p,|i,n| w.push(i,n));}
        else {a::visible(&a,eye,low,p,|i,n|t.push(i,n));b::visible(&b,eye,low,p,|i,n|u.push(i,n));c::visible(&c,eye,low,p,|i,n|v.push(i,n));d::visible(&d,eye,low,p,|i,n|w.push(i,n));}
        assert_eq!(expected,t);assert_eq!(expected,u);assert_eq!(expected,v);assert_eq!(expected,w);geometric+=1;
      }} }}
  }
  println!("oracle,mask_triples,{count},view_and_every_triples,{geometric}");
}

#[repr(C)] struct Timespec {sec:i64,ns:i64}
unsafe extern "C" {fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn now()->u64 {let mut t=Timespec{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.ns as u64}
struct Sample<S>{mesh:S, eye:[f32;3], low:f32, p:u8, every:bool}
// All percentages are invented stress profiles, not measured telemetry.
// Kinds: dense, opaque-only, sparse, unsorted, empty, ungrouped part,
// grouped all, grouped part. Every-mode queries still use the chosen kind.
struct Profile { name: &'static str, weights: [usize;8], every:usize, coherent:bool }
const PROFILES:[Profile;15]=[
    Profile{name:"single_pass_only",weights:[50,35,15,0,0,0,0,0],every:0,coherent:false},
    Profile{name:"mostly_single_pass",weights:[35,30,10,5,5,5,5,5],every:10,coherent:false},
    Profile{name:"mixed_uniform",weights:[13,13,13,13,12,12,12,12],every:15,coherent:false},
    Profile{name:"grouped_material_heavy",weights:[5,5,5,5,5,15,20,40],every:10,coherent:false},
    Profile{name:"sparse_empty_heavy",weights:[5,5,30,20,30,5,2,3],every:25,coherent:false},
    Profile{name:"coherent_mixed",weights:[20,20,15,10,5,10,10,10],every:20,coherent:true},
    Profile{name:"every_heavy",weights:[20,15,10,10,5,10,15,15],every:90,coherent:false},
    Profile{name:"dense_only",weights:[100,0,0,0,0,0,0,0],every:0,coherent:false},
    Profile{name:"opaque_only",weights:[0,100,0,0,0,0,0,0],every:0,coherent:false},
    Profile{name:"sparse_only",weights:[0,0,100,0,0,0,0,0],every:0,coherent:false},
    Profile{name:"unsorted_only",weights:[0,0,0,100,0,0,0,0],every:0,coherent:false},
    Profile{name:"empty_only",weights:[0,0,0,0,100,0,0,0],every:0,coherent:false},
    Profile{name:"ungrouped_part_only",weights:[0,0,0,0,0,100,0,0],every:0,coherent:false},
    Profile{name:"grouped_all_only",weights:[0,0,0,0,0,0,100,0],every:0,coherent:false},
    Profile{name:"grouped_part_only",weights:[0,0,0,0,0,0,0,100],every:0,coherent:false},
];
const RECORDS:usize=2000;
type Fixtures=(Vec<Sample<a::Sides>>,Vec<Sample<b::Sides>>,Vec<Sample<c::Sides>>,Vec<Sample<d::Sides>>,u64,u64);
fn fixture(p:&Profile)->Fixtures {
    assert_eq!(p.weights.iter().sum::<usize>(),100);
    let mut classes=Vec::with_capacity(RECORDS);
    for (kind,&w) in p.weights.iter().enumerate(){classes.extend(std::iter::repeat_n(kind,w*RECORDS/100));}
    assert_eq!(classes.len(),RECORDS);
    let mut seed=0xfacebedad06u64;
    // Random order changes data and branch patterns; coherent keeps batch mode runs.
    if !p.coherent { for i in (1..classes.len()).rev(){let j=rng(&mut seed) as usize%(i+1);classes.swap(i,j);} }
    let mut every_mode:Vec<bool>=(0..RECORDS).map(|i|i<p.every*RECORDS/100).collect();
    if p.coherent {every_mode.rotate_left(RECORDS/3);} else {
        for i in (1..every_mode.len()).rev(){let j=rng(&mut seed) as usize%(i+1);every_mode.swap(i,j);}
    }
    let(mut aa,mut bb,mut cc,mut dd)=(Vec::with_capacity(RECORDS),Vec::with_capacity(RECORDS),Vec::with_capacity(RECORDS),Vec::with_capacity(RECORDS));
    let (mut digest,mut calls)=(0u64,0u64);
    for (j,kind) in classes.into_iter().enumerate(){
        let sizes=std::array::from_fn(|i|{let n=rng(&mut seed)%16+1;match kind {
            4=>0, 2 if (i+j)%5!=0=>0, 1 if i%2==1=>0, 3 if i!=4=>0,_=>n}});
        let ends=prefix(sizes);
        let grouped=kind>=6;let split=kind!=3;
        let part=match kind {3|5|7=>1+(j%2)as u8,_=>0};
        let planes=std::array::from_fn(|_|(rng(&mut seed)%17)as f32);
        let mut v=||((rng(&mut seed)%121)as i32-48) as f32/2.;
        let eye=if p.coherent {let k=(j/64)as f32;[-24.+k,31.-k*0.25,45.-k*1.5]}else{[v(),v(),v()]};
        let low=if p.coherent {eye[1]-8.}else{eye[1]-v().abs()};
        let every=every_mode[j];
        let mesh_a=a::make(ends,grouped,split,planes);
        let mesh_b=b::make(ends,grouped,split,planes);
        let mesh_c=c::make(ends,grouped,split,planes);let mesh_d=d::make(ends,grouped,split,planes);
        let want=spec(ends,grouped,split,if every{127}else{geometric_mask(eye,low,planes)},part);
        let(mut t,mut u,mut z,mut w)=(Trace::default(),Trace::default(),Trace::default(),Trace::default());
        if every{
            a::every(&mesh_a,part,|i,n|t.push(i,n));b::every(&mesh_b,part,|i,n|u.push(i,n));c::every(&mesh_c,part,|i,n|z.push(i,n));d::every(&mesh_d,part,|i,n|w.push(i,n));
        }else{
            a::visible(&mesh_a,eye,low,part,|i,n|t.push(i,n));b::visible(&mesh_b,eye,low,part,|i,n|u.push(i,n));c::visible(&mesh_c,eye,low,part,|i,n|z.push(i,n));d::visible(&mesh_d,eye,low,part,|i,n|w.push(i,n));
        }
        for x in [t,u,z,w]{assert_eq!(want,x);}
        for &(i,n) in &want.pairs[..want.len]{digest=digest.wrapping_mul(0x100000001b3)^((i as u64)<<32|n as u64);calls+=1;}
        aa.push(Sample{mesh:mesh_a,eye,low,p:part,every});
        bb.push(Sample{mesh:mesh_b,eye,low,p:part,every});
        cc.push(Sample{mesh:mesh_c,eye,low,p:part,every});
        dd.push(Sample{mesh:mesh_d,eye,low,p:part,every});
    }(aa,bb,cc,dd,digest,calls)
}
macro_rules! timed {($name:ident,$module:ident)=>{
    #[inline(never)] fn $name(x:&[Sample<$module::Sides>], cycles:usize)->(u64,u64){
        let start=now();let mut sum=0u64;
        for _ in 0..cycles {for v in black_box(x) {
            let draw=|i,n|{sum=sum.wrapping_mul(0x100000001b3)^((i as u64)<<32|n as u64);};
            if v.every {$module::every(&v.mesh,v.p,draw);}else{$module::visible(&v.mesh,v.eye,v.low,v.p,draw);}
        }}black_box(sum);(now()-start,sum)
    }
}}
timed!(time_a,a);timed!(time_b,b);timed!(time_c,c);timed!(time_d,d);
fn bench() {
    let mut args=std::env::args().skip(2);
    let cycles:usize=args.next().map(|s|s.parse().unwrap()).unwrap_or(128);
    let triples:usize=args.next().map(|s|s.parse().unwrap()).unwrap_or(24);
    assert!(cycles>0&&triples>0&&triples%24==0);
    let orders=[[0,1,2,3],[0,1,3,2],[0,2,1,3],[0,2,3,1],[0,3,1,2],[0,3,2,1],[1,0,2,3],[1,0,3,2],[1,2,0,3],[1,2,3,0],[1,3,0,2],[1,3,2,0],[2,0,1,3],[2,0,3,1],[2,1,0,3],[2,1,3,0],[2,3,0,1],[2,3,1,0],[3,0,1,2],[3,0,2,1],[3,1,0,2],[3,1,2,0],[3,2,0,1],[3,2,1,0]];
    println!("case,round,order,queries,a_thread_ns,b_thread_ns,c_thread_ns,d_thread_ns,trace_checksum,callbacks_per_cycle,fixture_checksum");
    // Each order appears once in each 24-round block; the order itself is shuffled.
    for p in PROFILES {
        let (a,b,c,d,fixture_checksum,calls)=fixture(&p);
        assert_eq!(time_a(&a,1).1,fixture_checksum);assert_eq!(time_b(&b,1).1,fixture_checksum);assert_eq!(time_c(&c,1).1,fixture_checksum);assert_eq!(time_d(&d,1).1,fixture_checksum);
        let mut seed=0x5135732012u64;
        let mut schedule=orders;
        for round in 0..triples {
            if round%24==0 {for i in (1..24).rev(){let j=(rng(&mut seed) as usize)%(i+1);schedule.swap(i,j);}}
            let ord=schedule[round%24];
            let mut result=[(0,0);4];
            for i in ord {
                result[i]=match i{0=>time_a(&a,cycles),1=>time_b(&b,cycles),2=>time_c(&c,cycles),_=>time_d(&d,cycles)};
            }
            assert_eq!(result[0].1,result[1].1);assert_eq!(result[0].1,result[2].1);assert_eq!(result[0].1,result[3].1);
            let name:String=ord.into_iter().map(|i|b"ABCD"[i] as char).collect();
            println!("{},{round},{name},{},{},{},{},{},{:016x},{calls},{fixture_checksum:016x}",p.name,RECORDS*cycles,result[0].0,result[1].0,result[2].0,result[3].0,result[0].1);
        }
    }
}
fn main(){match std::env::args().nth(1).as_deref(){
    Some("bench")=>bench(),Some("oracle")=>{oracle();for p in PROFILES{fixture(&p);}println!("mixed fixture quadruple checks,{}",PROFILES.len()*RECORDS);},_=>panic!("choose oracle or bench")}}
