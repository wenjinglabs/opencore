// SPDX-License-Identifier: Apache-2.0
#[path="../voxel-opt/native/world.rs"]mod world;
mod baseline;
mod candidate;
mod routes;
use world::World;
use routes::{Control,Fixture};
use std::{hint::black_box,time::Instant,ffi::c_long};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,ts:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
trait Engine{
    fn new(f:&Fixture)->Self;
    fn step(&mut self,c:Control);
    fn state(&self)->[u32;6];
    fn world(&self)->&World;
}
macro_rules! engine{
    ($m:ident)=>{
        impl Engine for $m::Game{
            fn new(f:&Fixture)->Self{
                let mut g=$m::Game::new(1);g.replace_world(World::load(&f.save).unwrap());
                if let Some((p,yaw,pitch))=f.pose{g.position=p;g.yaw=yaw;g.pitch=pitch}g
            }
            #[inline] fn step(&mut self,c:Control){self.step(c.dt,c.s,c.f,c.x,c.y,c.action)}
            fn state(&self)->[u32;6]{self.probe_state()}
            fn world(&self)->&World{&self.world}
        }
    }
}
engine!(baseline);engine!(candidate);
fn compare(a:&baseline::Game,b:&candidate::Game,full:bool){
    assert_eq!(a.probe_state(),b.probe_state(),"player float bits differ");
    assert_eq!(a.world.revision(),b.world.revision());
    for i in 0..4{assert_eq!(a.world.chunk_revision(i),b.world.chunk_revision(i))}
    // Compare all block bytes whenever an edit occurs (CRC is checked separately).
    if full{assert_eq!(a.world.mesh_blocks(),b.world.mesh_blocks(),"world cells differ");}
}
fn oracle_route(case:&str,f:&Fixture,trace:&[Control]){
    let mut a=<baseline::Game as Engine>::new(f);let mut b=<candidate::Game as Engine>::new(f);
    let mut rev=a.world.revision();
    for (i,&c) in trace.iter().enumerate(){
        Engine::step(&mut a,c);Engine::step(&mut b,c);
        compare(&a,&b,rev!=a.world.revision());
        rev=a.world.revision();
        if i%1000==0{
            assert_eq!(a.world.save(),b.world.save(),"save bytes {case}/{i}");
            // View-projection bitwise across representative checkpoints.
            assert_eq!(a.view_projection(16./9.).map(f32::to_bits),b.view_projection(16./9.).map(f32::to_bits));
        }
    }
    assert_eq!(a.world.save(),b.world.save());compare(&a,&b,true);
    eprintln!("route_oracle,{case},{},edits={},state={:?}",trace.len(),a.world.revision().wrapping_sub(1),a.probe_state());
}
fn rnd(s:&mut u64)->u32{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;(*s>>16)as u32}
fn direct_oracle(){
    let f=routes::fixture("wall_jump");
    let mut a=<baseline::Game as Engine>::new(&f);let mut b=<candidate::Game as Engine>::new(&f);
    let mut seed=0x8ef4ec78dca4u64;
    let edges=[0.,0.0001,0.29,0.2899,0.2901,0.9999,1.,1.0001,1.2899,1.29,10.71,10.7101,11.,15.9999,16.,16.0001,21.29,31.71,31.7101,32.,23.9999,24.,28.,28.0001,-0.01];
    let amounts=[-0.2,-0.075,-0.01,-0.0001,0.,0.0001,0.01,0.075,0.2,0.5,-0.5,1.,-1.,4.,-4.];
    for i in 0..120_000{
        let axis=(rnd(&mut seed)%3)as usize;
        let p=std::array::from_fn(|_|if i%3==0{edges[rnd(&mut seed)as usize%edges.len()]}else{(rnd(&mut seed)%340000)as f32/10000.-1.});
        a.position=p;b.position=p;
        let amount=amounts[rnd(&mut seed)as usize%amounts.len()];
        assert_eq!(baseline::probe_collides(&a.world,p),candidate::probe_collides(&b.world,p));
        assert_eq!(a.probe_move_axis(axis,amount),b.probe_move_axis(axis,amount),"axis result {axis}/{amount}/{p:?}");
        compare(&a,&b,false);
        if i%3==0{
            let dir=std::array::from_fn(|_|match rnd(&mut seed)%5{0=>0.,1=>1.,2=>-1.,3=>0.5,_=>-0.5});
            assert_eq!(baseline::probe_ray(&a.world,p,dir,5.),candidate::probe_ray(&b.world,p,dir,5.),"ray tie/order");
        }
    }
    // Nonfinite user controls are sanitized by unchanged step logic.
    for d in [f32::NAN,f32::INFINITY,f32::NEG_INFINITY,-1.,0.,f32::MAX]{
        a.position=[16.5,1.01,16.5];b.position=a.position;
        a.step(d,d,d,d,d,7);b.step(d,d,d,d,d,7); compare(&a,&b,true);
    }
    eprintln!("direct_oracle,120000 collision/move cases,40000 exact ray cases,nonfinite controls,zero mismatch");
}
const WINDOW:usize=100;
struct Measured{samples:Vec<(u64,u128)>,state:[u32;6],save:Vec<u8>,revisions:[u64;5]}
fn measure<T:Engine>(f:&Fixture,trace:&[Control])->Measured{
    let mut g=T::new(f);
    let mut samples=Vec::with_capacity(trace.len()/WINDOW+1);
    for window in trace.chunks(WINDOW){
        let wall=Instant::now();let start=cpu();
        for &c in black_box(window){g.step(c);}
        black_box(&g);let elapsed=cpu()-start;let wall=wall.elapsed().as_nanos();
        assert!(elapsed>0&&wall>0);samples.push((elapsed,wall));
    }
    let mut revisions=[0;5];revisions[0]=g.world().revision();
    for i in 0..4{revisions[i+1]=g.world().chunk_revision(i).unwrap()}
    Measured{samples,state:g.state(),save:g.world().save(),revisions}
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let pairs=args.get(1).map(|s|s.parse::<usize>().unwrap()).unwrap_or(12);
    let steps=args.get(2).map(|s|s.parse::<usize>().unwrap()).unwrap_or(100000);
    assert!(pairs>0&&pairs%2==0&&steps>0&&steps%WINDOW==0);
    direct_oracle();
    let fixtures:Vec<_>=routes::CASES.iter().map(|case|(*case,routes::fixture(case),routes::route(case,steps))).collect();
    for (case,f,t) in &fixtures{oracle_route(case,f,t)}
    if args.iter().any(|a|a=="--oracle-only"){return}
    println!("case,pair,order,variant,window,steps,cpu_ns,wall_ns,revision,pose_bits");
    for (case,f,trace) in &fixtures{
        // Warm functions off clock; measured run uses a freshly reset fixture.
        let cap=trace.len().min(1000);
        measure::<baseline::Game>(f,&trace[..cap]);measure::<candidate::Game>(f,&trace[..cap]);
        for pair in 0..pairs{
            let (a,b,order)=if pair%2==0{
                (measure::<baseline::Game>(f,trace),measure::<candidate::Game>(f,trace),"AB")
            }else{let b=measure::<candidate::Game>(f,trace);(measure::<baseline::Game>(f,trace),b,"BA")};
            assert_eq!(a.state,b.state);assert_eq!(a.save,b.save);assert_eq!(a.revisions,b.revisions);
            for (variant,m) in [("A",a),("B",b)]{
                let pose=m.state.iter().map(|v|format!("{v:08x}")).collect::<Vec<_>>().join(":");
                for (i,(cpu,wall)) in m.samples.into_iter().enumerate(){println!("{case},{pair},{order},{variant},{i},{WINDOW},{cpu},{wall},{},{pose}",m.revisions[0]);}
            }
        }
    }
}
