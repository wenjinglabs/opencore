// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use owner::{Key,Format,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame};
use mesh::MAX_SECTION_VERTICES;
use fixtures::{registry,inputs,refs};
use world::Vertex;
use std::{ffi::c_long,time::Instant,hint::black_box};
include!("shape.rs");
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn hash(v:&[Vertex])->u64{
    let mut h=0xcbf29ce484222325u64;for v in v{for f in v.position.iter().chain(&v.color){h^=u64::from(f.to_bits());h=h.wrapping_mul(0x100000001b3)}}h
}
type Game<'a>=Session<'a,true>;
const N:usize=12;
#[inline(never)]fn sample(s:&Game<'_>,p:&mesh::Palette,c:&candidate::Palette,keys:&[Key],fast:bool)->(u64,u128,usize,u64){
    let mut out=Vec::new();
    for &k in keys{
        if fast{candidate::build(s,c,k,&mut out,MAX_SECTION_VERTICES).unwrap();}else{mesh::build(s,p,k,&mut out,MAX_SECTION_VERTICES).unwrap();}
    }
    let t=cpu();let w=Instant::now();
    for _ in 0..N{for &k in keys{
        if fast{black_box(candidate::build(s,c,k,&mut out,MAX_SECTION_VERTICES).unwrap());}else{black_box(mesh::build(s,p,k,&mut out,MAX_SECTION_VERTICES).unwrap());}
        black_box(&out);
    }}
    let wall=w.elapsed().as_nanos();let cpu=cpu()-t;
    let capacity=out.capacity();let hash=hash(&out);(cpu,wall,capacity,hash)
}
fn main(){
    let reg=registry();let a=mesh::Palette::new(&reg).unwrap();let b=candidate::Palette::new(&reg).unwrap();
    let frame=Frame::new(Key{x:-2,z:3},1,0).unwrap();let anchor=frame.anchor();let keys=fixtures::incoming_keys(None,frame,1);
    println!("case,pair,order,builds,vertices,dense_samples,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,a_capacity,b_capacity,digest");
    for case in ["terrain","empty","solid","unsupported","checker","sparse","dense","aggregate","adversarial","clustered"]{
        let source=inputs(&reg,None,frame,1,Format::Mcc1,|x,y,z|if x==anchor[0]+8&&z==anchor[2]+8&&(1..=2).contains(&y){0}else{shape(case,391,x,y,z)});
        let s=Game::load(&reg,frame,OwnerLimits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES},Format::Mcc1,&refs(&source),[8.5,1.01,8.5]).unwrap();
        let mut sample_count=0;let mut vertices=0;let mut va=Vec::new();let mut vb=Vec::new();let mut digest=0;
        for &k in &keys{
            sample_count+=usize::from(candidate::sample_dense(s.view(k).unwrap().cells,&b));
            let(_,sa)=mesh::build(&s,&a,k,&mut va,MAX_SECTION_VERTICES).unwrap();
            let(_,sb)=candidate::build(&s,&b,k,&mut vb,MAX_SECTION_VERTICES).unwrap();
            reference::exact(&va,&vb);assert_eq!(va.capacity(),vb.capacity());
            assert_eq!((sa.known_faces,sa.deferred_faces,sa.unsupported_cells),(sb.known_faces,sb.deferred_faces,sb.unsupported_cells));
            vertices+=va.len();digest=hash(&va);
        }
        let _=sample(&s,&a,&b,&keys,false);let _=sample(&s,&a,&b,&keys,true);
        for i in 0..16{
            let (x,y,order)=if i%2==0{(sample(&s,&a,&b,&keys,false),sample(&s,&a,&b,&keys,true),"AB")}else{let y=sample(&s,&a,&b,&keys,true);(sample(&s,&a,&b,&keys,false),y,"BA")};
            assert_eq!((x.2,x.3),(y.2,y.3));assert_eq!(x.3,digest);
            println!("{case},{i},{order},{},{vertices},{sample_count},{},{},{},{},{},{},{:016x}",N*keys.len(),x.0,y.0,x.1,y.1,x.2,y.2,digest);
        }
    }
}
