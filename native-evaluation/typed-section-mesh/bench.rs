// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code,unused_imports)]
#[path="../section-world/world.rs"]mod world;
mod mesh;mod oracle;
use world::*;use mesh::*;
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1000000000+t.ns as u64}
fn id(x:u8)->StateId{StateId::from_byte(x).unwrap()}
enum Face{Missing,Uniform(u8),Dense}
struct Fixture{cells:[StateId;4096],uniform:Option<u8>,neighbors:[[StateId;4096];6],faces:[Face;6]}
impl Fixture{
    fn n(&self)->Neighborhood<'_>{
        Neighborhood{origin:[-16,96,-32],center:match self.uniform{Some(x)=>SectionView::Uniform(id(x)),None=>SectionView::Dense(&self.cells)},
            neighbors:std::array::from_fn(|i|match self.faces[i]{Face::Missing=>None,Face::Uniform(x)=>Some(SectionView::Uniform(id(x))),Face::Dense=>Some(SectionView::Dense(&self.neighbors[i]))})}
    }
}
fn fixture(name:&str)->Fixture{
    let mut f=Fixture{cells:[id(0);4096],uniform:None,neighbors:[[id(0);4096];6],faces:std::array::from_fn(|_|Face::Missing)};
    match name{
        "uniform_known_air"=>{f.uniform=Some(3);f.faces=std::array::from_fn(|_|Face::Uniform(0));}
        "uniform_unknown"=>f.uniform=Some(10),
        "uniform_mixed_seam"=>{
            f.uniform=Some(9);f.faces=std::array::from_fn(|i|if i%3==0{Face::Dense}else if i%3==1{Face::Uniform(0)}else{Face::Missing});
            for i in 0..6{for j in 0..4096{f.neighbors[i][j]=if (j+i)%5==0{id(3)}else{id(2)};}}
        }
        "terrain"=>{
            f.faces=[Face::Dense,Face::Uniform(4),Face::Missing,Face::Uniform(3),Face::Dense,Face::Missing];
            for y in 0..16{for z in 0..16{for x in 0..16{
                let at=x+16*z+256*y;
                let height=5+((x/3+z/4)%7);
                f.cells[at]=if y<height{if y<height-2{id(3)}else{id(4)}}else{id(0)};
                for (i,k) in f.neighbors.iter_mut().enumerate(){k[at]=if y<4+((x/3+z/4+i)%6){id(3)}else{id(0)}}
            }}}
        }
        "sparse3_synthetic"=>{
            for i in 0..8{f.cells[5+i+16*4+256*7]=id(3);}
            f.cells[13+16*5+256*7]=id(4);
        }
        "checkerboard"=>{
            f.faces=std::array::from_fn(|_|Face::Uniform(0));
            for(i,v)in f.cells.iter_mut().enumerate(){if ((i%16)+(i/256)+(i/16)%16)%2==0{*v=id(6);}}
        }
        "multi_material"=>{
            let states=[3,4,5,6,9,10,11];f.faces=std::array::from_fn(|_|Face::Uniform(0));
            for(i,v)in f.cells.iter_mut().enumerate(){if i/256==8{*v=id(states[(i%16+(i/16)%16*3)%7]);}}
        }
        _=>unreachable!()
    }
    f
}
struct M{ns:u64,wall:u128,capacity:usize}
#[inline(never)]fn timed(n:&Neighborhood<'_>,greedy:bool,reference:&Mesh,reps:usize)->M{
    let mut out=Mesh::default();
    // Warm initial allocation outside timing; repeated frame-style rebuilds,
    // identical fixed typed view. Compare final exact quads/masks to reference.
    build(n,&mut out,greedy).unwrap();
    let t=cpu();let wall=Instant::now();
    for _ in 0..reps{build(black_box(n),&mut out,greedy).unwrap();black_box(&out.quads);black_box(&out.deferred);}
    let ns=cpu()-t;let wall=wall.elapsed().as_nanos();
    assert_eq!(&out,reference);
    M{ns,wall,capacity:out.backing_bytes()}
}
fn main(){
    println!("fixture,round,order,reps,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,unit_faces,deferred_faces,a_quads,b_quads,a_logical_quad_bytes,b_logical_quad_bytes,a_backing_with_masks,b_backing_with_masks");
    for name in ["uniform_known_air","uniform_unknown","uniform_mixed_seam","terrain","sparse3_synthetic","checkerboard","multi_material"]{
        let f=fixture(name);let n=f.n();let mut a=Mesh::default();let mut b=Mesh::default();
        build(&n,&mut a,false).unwrap();build(&n,&mut b,true).unwrap();
        let expected=oracle::expected(&n);assert_eq!(oracle::actual(&a),expected);assert_eq!(oracle::actual(&b),expected);
        let reps=match name{"uniform_known_air"|"uniform_unknown"=>4096,"uniform_mixed_seam"=>512,_=>64};
        for i in 0..18{
            let(x,y)=if i%2==0{(timed(&n,false,&a,reps),timed(&n,true,&b,reps))}
                else{let y=timed(&n,true,&b,reps);let x=timed(&n,false,&a,reps);(x,y)};
            println!("{name},{i},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                if i%2==0{"AB"}else{"BA"},reps,x.ns,y.ns,x.wall,y.wall,expected.0.len(),expected.1.len(),
                a.quads.len(),b.quads.len(),a.quads.len()*8,b.quads.len()*8,x.capacity,y.capacity);
        }
    }
}
