// SPDX-License-Identifier: Apache-2.0
//! Existing packed vertex emission vs direct 8B quad descriptor emission.
#[path="../voxel-opt/native/world.rs"] mod world;
#[path="../voxel-opt/native/mesh.rs"] mod baseline;
#[path="quad_mesh.rs"] mod candidate;
use world::{World,WIDTH,HEIGHT,DEPTH};
use std::{hint::black_box,time::Instant,ffi::c_long};
#[repr(C)] struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(clock:i32,ts:*mut Ts)->i32;}
fn now()->u64{
    let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);
    assert!(t.sec>=0&&(0..1_000_000_000).contains(&t.ns));
    t.sec as u64*1_000_000_000+t.ns as u64
}
trait Build {
    type V;
    fn mesh(w:&World,chunk:usize,out:&mut Vec<Self::V>);
    const VERTICES:usize;
    fn hash(v:&Self::V,h:&mut u64);
}
struct A;struct B;
impl Build for A{
    type V=baseline::PackedVertex;
    fn mesh(w:&World,c:usize,out:&mut Vec<Self::V>){baseline::build_chunk(w,c,out)}
    const VERTICES:usize=1;
    fn hash(v:&Self::V,h:&mut u64){for b in v.data{*h=(*h^u64::from(b)).wrapping_mul(0x100000001b3)}}
}
impl Build for B{
    type V=candidate::Quad;
    fn mesh(w:&World,c:usize,out:&mut Vec<Self::V>){candidate::build_chunk(w,c,out)}
    const VERTICES:usize=6;
    fn hash(v:&Self::V,h:&mut u64){for vertex in v.expand().unwrap(){for b in vertex{*h=(*h^u64::from(b)).wrapping_mul(0x100000001b3)}}}
}
struct Run<T:Build>{world:World,chunks:[Vec<T::V>;4],seen:[Option<u64>;4]}
impl<T:Build> Run<T>{
    fn new(bytes:&[u8])->Self{
        let mut r=Self{world:World::load(bytes).unwrap(),chunks:std::array::from_fn(|_|Vec::new()),seen:[None;4]};
        r.build(true);r
    }
    fn build(&mut self,full:bool)->usize{
        let mut rebuilt=0;
        for c in 0..4{
            let rev=self.world.chunk_revision(c);
            if full||self.seen[c]!=rev {
                T::mesh(black_box(&self.world),c,black_box(&mut self.chunks[c]));
                self.seen[c]=rev;rebuilt+=1;
            }
        }
        black_box(&self.chunks);rebuilt
    }
    fn edit(&mut self,p:[i32;3])->usize{
        let [x,y,z]=p;let old=self.world.get(x,y,z);
        assert!(self.world.set(x,y,z,if old==0{1}else{0}));
        self.build(false)
    }
    fn state(&self)->(usize,usize,usize,u64){
        let mut digest=0xcbf29ce484222325u64;let mut vertices=0;let mut cap=0;let mut live=0;
        for c in &self.chunks{
            for b in ((c.len()*T::VERTICES) as u64).to_le_bytes(){digest=(digest^u64::from(b)).wrapping_mul(0x100000001b3)}
            for v in c{T::hash(v,&mut digest)}
            vertices+=c.len()*T::VERTICES;
            live+=c.len()*std::mem::size_of::<T::V>();
            cap+=c.capacity()*std::mem::size_of::<T::V>();
        }
        (vertices,live,cap,digest)
    }
}
fn same(a:&Run<A>,b:&Run<B>){
    assert_eq!(a.world.save(),b.world.save());
    for (x,y) in a.chunks.iter().zip(&b.chunks){
        assert_eq!(x.len(),y.len()*6);
        for (vertices,quad) in x.chunks_exact(6).zip(y){
            assert_eq!(vertices.iter().map(|v|v.data).collect::<Vec<_>>(),quad.expand().unwrap(),"ordered geometry mismatch");
        }
    }
    assert_eq!(a.state().3,b.state().3);
}
fn rnd(s:&mut u64)->u32{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;(*s>>16) as u32}
fn filled(mut w:World,f:impl FnMut(i32,i32,i32)->u8)->World{
    let mut f=f;
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w.set(x,y,z,f(x,y,z));}}}
    w
}
fn fixture(case:&str,seed:u32)->Vec<u8>{
    let w=World::new(seed);let mut state=0x43465431455fu64^u64::from(seed);
    match case {
        "terrain"|"interior_edit"|"seam_edit"=>w,
        "empty"=>filled(w,|_,_,_|0),
        "solid"=>filled(w,|_,_,_|3),
        "sparse"=>filled(w,|_,_,_|{let r=rnd(&mut state);if r%37==0{1+(r/37%6)as u8}else{0}}),
        "noisy"=>filled(w,|_,_,_|(rnd(&mut state)%7)as u8),
        "checkerboard"=>filled(w,|x,y,z|if (x+y+z)%2==0{1}else{0}),
        _=>panic!("unknown fixture")
    }.save()
}
fn edits(case:&str,reps:usize)->Vec<[i32;3]>{
    let mut state=0xa59ca8d1fc3du64;
    (0..reps).map(|_|{
        let r=rnd(&mut state);let y=(r%12+2)as i32;
        if case=="seam_edit"{
            if r&2==0{[15+((r>>2)&1)as i32,y,((r>>8)%32)as i32]}
            else{[((r>>8)%32)as i32,y,15+((r>>2)&1)as i32]}
        }else{
            let pr=|b:u32|1+(b%14)as i32+16*((b>>6)&1)as i32;
            [pr(r>>4),y,pr(r>>18)]
        }
    }).collect()
}
struct Sample{cpu:u64,wall:u128,rebuilds:usize}
struct Measured{samples:Vec<Sample>,vertices:usize,live:usize,cap:usize,digest:u64}
fn measure<T:Build>(bytes:&[u8],trace:&[[i32;3]],full:bool,reps:usize)->Measured{
    let mut r=Run::<T>::new(bytes);
    let mut samples=Vec::with_capacity(reps);
    for i in 0..reps{
        let wall=Instant::now();let cpu=now();
        let rebuilt=if full{r.build(true)}else{r.edit(trace[i])};
        let cpu=now()-cpu;let wall=wall.elapsed().as_nanos();assert!(cpu>0&&wall>0);
        samples.push(Sample{cpu,wall,rebuilds:rebuilt});
    }
    let(vertices,live,cap,digest)=r.state();
    Measured{samples,vertices,live,cap,digest}
}
const CASES:[&str;8]=["terrain","empty","solid","sparse","noisy","checkerboard","interior_edit","seam_edit"];
fn main(){
    let a:Vec<_>=std::env::args().collect();
    let pairs:usize=a.get(1).map(|s|s.parse().unwrap()).unwrap_or(24);
    let reps:usize=a.get(2).map(|s|s.parse().unwrap()).unwrap_or(64);
    assert!(pairs%2==0 && pairs>=2 && reps>0);
    // Independent existing unit-face oracle is run separately. Here prove exact
    // baseline vertex bytes and sequence, not merely equality of covered faces.
    for &case in &CASES{
        for seed in 0..8{
            let bytes=fixture(case,seed);let mut a=Run::<A>::new(&bytes);let mut b=Run::<B>::new(&bytes);same(&a,&b);
            if case.ends_with("_edit"){
                for p in edits(case,reps){assert_eq!(a.edit(p),b.edit(p));same(&a,&b);}
            }
        }
    }
    eprintln!("exact paired vertex ordering + save-byte oracle passed: {} seeds/scenarios, both edit traces",8*CASES.len());
    println!("case,pair,order,variant,iter,cpu_ns,wall_ns,rebuilds,final_vertices,final_live_bytes,final_capacity_bytes,final_digest");
    for &case in &CASES{
        let bytes=fixture(case,0x45a9_77c1);
        let trace=edits(case,reps);let full=!case.ends_with("_edit");
        let warm_a=measure::<A>(&bytes,&trace,full,reps.min(8));let warm_b=measure::<B>(&bytes,&trace,full,reps.min(8));
        assert_eq!(warm_a.digest,warm_b.digest);
        let mut expected=None;
        for pair in 0..pairs{
            let (aa,bb,order)=if pair%2==0{
                (measure::<A>(&bytes,&trace,full,reps),measure::<B>(&bytes,&trace,full,reps),"AB")
            }else{
                let bb=measure::<B>(&bytes,&trace,full,reps);(measure::<A>(&bytes,&trace,full,reps),bb,"BA")
            };
            assert_eq!((aa.vertices,aa.digest),(bb.vertices,bb.digest));
            assert_eq!(aa.live,bb.live*3);
            assert_eq!(aa.samples.iter().map(|s|s.rebuilds).collect::<Vec<_>>(),bb.samples.iter().map(|s|s.rebuilds).collect::<Vec<_>>());
            assert_eq!(*expected.get_or_insert(aa.digest),aa.digest);
            for (variant,m) in [("A",aa),("B",bb)]{
                for (i,s) in m.samples.iter().enumerate(){
                    println!("{case},{pair},{order},{variant},{i},{},{},{},{},{},{},{:016x}",s.cpu,s.wall,s.rebuilds,m.vertices,m.live,m.cap,m.digest);
                }
            }
        }
    }
}
