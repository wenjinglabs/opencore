// SPDX-License-Identifier: Apache-2.0
//! Independent eight-corner CPU oracle + synthetic visibility decision cost.
#[path="../voxel-opt/native/world.rs"] mod world;
#[path="../voxel-opt/native/game.rs"] mod game;
#[path="../voxel-opt/native/mesh.rs"] mod mesh;
mod frustum;
use frustum::{Aabb,Frustum,chunk_bounds};
use std::{hint::black_box,time::Instant,ffi::c_long};
const ID:[f32;16]=[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.];
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,ts:*mut Ts)->i32;}
fn cpu()->u64 {let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn corners(b:&Aabb)->[[f32;4];8]{
    std::array::from_fn(|i|[if i&1==0{b.min[0]}else{b.max[0]},if i&2==0{b.min[1]}else{b.max[1]},if i&4==0{b.min[2]}else{b.max[2]},1.])
}
fn ref64(m:&[f32;16],p:[f32;4])->[f64;4]{
    std::array::from_fn(|r|(0..4).map(|c|f64::from(m[c*4+r])*f64::from(p[c])).sum())
}
fn ref32(m:&[f32;16],p:[f32;4])->[f64;4]{
    std::array::from_fn(|r|f64::from((0..4).map(|c|m[c*4+r]*p[c]).sum::<f32>()))
}
// Stress approximation: deliberately truncate float32 mantissa low 7 bits
// (retain 16 fraction bits) on all matrix/coordinate/product/add stages.
// This isn't a model of a particular GPU or proof of actual hardware rounding.
fn trunc16(x:f32)->f32{f32::from_bits(x.to_bits()&!0x7f)}
fn ref_low_precision(m:&[f32;16],p:[f32;4])->[f64;4]{
    std::array::from_fn(|r|{
        let mut sum=0.;
        for c in 0..4{sum=trunc16(sum+trunc16(trunc16(m[c*4+r])*trunc16(p[c])));}
        f64::from(sum)
    })
}
fn all_outside_same_plane(corners:[[f64;4];8])->bool {
    (0..3).any(|axis|[-1.,1.].into_iter().any(|sign|{
        corners.iter().all(|p|p.iter().all(|x|x.is_finite())&&p[3]+sign*p[axis]<0.)
    }))
}
fn verify(m:&[f32;16],b:Aabb)->bool{
    let visible=Frustum::from_matrix(m).visible(&b);
    let valid=m.iter().all(|v|v.is_finite())&&(0..3).all(|i|b.min[i].is_finite()&&b.max[i].is_finite()&&b.min[i]<=b.max[i]);
    if !valid{assert!(visible);return false}
    if !visible{
        let c=corners(&b);
        assert!(all_outside_same_plane(c.map(|p|ref64(m,p))),"f64 false reject {m:?} {b:?}");
        assert!(all_outside_same_plane(c.map(|p|ref32(m,p))),"f32 false reject {m:?} {b:?}");
        assert!(all_outside_same_plane(c.map(|p|ref_low_precision(m,p))),"truncated precision false reject {m:?} {b:?}");
    }
    !visible
}
fn rnd(s:&mut u64)->u32{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;(*s>>16)as u32}
fn random(s:&mut u64)->f32{(rnd(s)%200_001)as f32/100_000.-1.}
fn route()->Vec<[f32;16]>{
    // Deterministic camera path in current finite world, not weighted gameplay telemetry.
    let mut g=game::Game::new(0x45a9_77c1);let mut v=Vec::new();
    for (x,y,z) in [(4.5,9.,4.5),(12.5,8.,12.5),(16.5,7.01,16.5),(24.5,9.,24.5)]{
        g.position=[x,y,z];
        for k in 0..32{
            g.yaw=k as f32*std::f32::consts::TAU/32.;
            g.pitch=[-0.5,0.,0.5,0.15][k%4];
            v.push(g.view_projection(16./9.));
        }
    }
    v
}
fn oracle(){
    let b=Aabb{min:[-1.,-1.,-1.],max:[1.,1.,1.]};
    assert!(verify(&ID,b)==false);
    // Exact homogeneous plane and tiny near-equal separation are retained.
    for axis in 0..3{for sign in [-1.,1.] {
        let mut p=[0.;3];p[axis]=sign;
        assert!(Frustum::from_matrix(&ID).visible(&Aabb{min:p,max:p}));
        p[axis]=sign*(1.+f32::EPSILON);
        assert!(Frustum::from_matrix(&ID).visible(&Aabb{min:p,max:p}));
        p[axis]=sign*1.1;assert!(verify(&ID,Aabb{min:p,max:p}));
    }}
    let (mut nan,mut inf)=(ID,ID);nan[7]=f32::NAN;inf[1]=f32::INFINITY;
    assert!(!verify(&nan,b));assert!(!verify(&inf,b));
    assert!(Frustum::from_matrix(&ID).visible(&chunk_bounds(4)));
    assert!(!verify(&ID,Aabb{min:[f32::NAN,0.,0.],max:[1.,1.,1.]}));
    assert!(!verify(&ID,Aabb{min:[2.,0.,0.],max:[1.,1.,1.]}));
    let huge=ID.map(|v|v*f32::MAX);
    assert!(!verify(&huge,Aabb{min:[2.;3],max:[3.;3]}));
    // Explicit cancellation/0*overflow risk: huge input is rejected for culling
    // eligibility even if the mathematical dot-product scale is small.
    let huge_zero=[f32::MAX,0.,0.,0.,0.,0.,0.,0.,0.,0.,0.,0.,2.,0.,0.,1.];
    assert!(Frustum::from_matrix(&huge_zero).visible(&Aabb{min:[0.;3],max:[0.;3]}));
    let huge_bounds=Aabb{min:[0.,f32::MAX,0.],max:[0.,f32::MAX,0.]};
    let unrelated=[0.,0.,0.,0.,0.,0.,0.,0.,0.,0.,0.,0.,2.,0.,0.,1.];
    assert!(Frustum::from_matrix(&unrelated).visible(&huge_bounds));
    let mut neg_w=ID;neg_w[15]=-1.;
    verify(&neg_w,b);
    let mut seed=0x4d56a702feb91234u64;let mut rejected=0usize;let mut tested=0usize;
    let route=route();
    for m in &route{
        for i in 0..4{rejected+=usize::from(verify(m,chunk_bounds(i)));tested+=1;}
    }
    for i in 0..200_000{
        let m=if i%2==0 {
            let scale=[1e-20,1e-9,1.,1e4,1e9,1e12,1e18,1e30][(i/2)%8];
            std::array::from_fn(|_|random(&mut seed)*scale)
        }else{route[(rnd(&mut seed)as usize)%route.len()]};
        let scale=if i%31==0{1e12}else{128.};
        let lo=std::array::from_fn(|_|random(&mut seed)*scale);
        let hi=lo.map(|v|v+(random(&mut seed).abs()*16.));
        let b=Aabb{min:lo,max:hi};
        rejected+=usize::from(verify(&m,b));tested+=1;
    }
    eprintln!("corner_oracle,{tested},{rejected},zero_false_rejects; three arithmetic variants");
}
struct Count{bounds:Aabb,vertices:usize}
fn fixtures(n:usize)->Vec<Count>{
    if n==4{
        let w=world::World::new(0x45a9_77c1);let mut mesh_data=Vec::new();
        return (0..4).map(|i|{
            mesh::build_chunk(&w,i,&mut mesh_data);
            Count{bounds:chunk_bounds(i),vertices:mesh_data.len()}
        }).collect();
    }
    // Synthetic larger grids, NOT extra meshes/world chunks loaded or rendered.
    let side=(n as f64).sqrt()as i32;assert_eq!(side*side,n as i32);
    (0..n).map(|i|{
        let x=(i as i32%side-side/2)*16+16;let z=(i as i32/side-side/2)*16+16;
        Count{bounds:Aabb{min:[x as f32,0.,z as f32],max:[(x+16)as f32,24.,(z+16)as f32]},
            vertices:6*(200+(i*73)%400)}
    }).collect()
}
fn count<const CULL:bool>(m:&[f32;16],boxes:&[Count])->(usize,usize){
    let mut draws=0;let mut vertices=0;
    let f=if CULL{Some(Frustum::from_matrix(black_box(m)))}else{black_box(m);None};
    for v in black_box(boxes){
        if v.vertices>0&&f.as_ref().is_none_or(|f|f.visible(&v.bounds)){draws+=1;vertices+=v.vertices;}
    }
    black_box((draws,vertices))
}
fn measure<const CULL:bool>(route:&[[f32;16]],boxes:&[Count],reps:usize)->(u64,u128,usize,usize){
    let wall=Instant::now();let cpu_start=cpu();let mut draws=0;let mut vertices=0;
    for _ in 0..reps{for m in route{
        let (d,v)=count::<CULL>(m,boxes);draws+=d;vertices+=v;
    }}
    (cpu()-cpu_start,wall.elapsed().as_nanos(),draws,vertices)
}
fn main(){
    oracle();let route=route();
    println!("chunks,pair,order,frames,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,a_draws,b_draws,a_vertices,b_vertices");
    for n in [4,64,256,1024]{
        let boxes=fixtures(n);let reps=if n==4{128}else{8};
        measure::<false>(&route,&boxes,1);measure::<true>(&route,&boxes,1);
        for pair in 0..24{
            let(a,b,order)=if pair%2==0{
                (measure::<false>(&route,&boxes,reps),measure::<true>(&route,&boxes,reps),"AB")
            }else{let b=measure::<true>(&route,&boxes,reps);(measure::<false>(&route,&boxes,reps),b,"BA")};
            assert!(b.2<=a.2&&b.3<=a.3);
            println!("{n},{pair},{order},{},{},{},{},{},{},{},{},{}",route.len()*reps,a.0,b.0,a.1,b.1,a.2,b.2,a.3,b.3);
        }
    }
}
