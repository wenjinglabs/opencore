#[path="../native/world.rs"] mod world;
#[path="../native/game.rs"] mod game;
use world::{World, WIDTH,HEIGHT,DEPTH};
use game::Game;
fn rng(x:&mut u64)->u64{*x^=*x<<13;*x^=*x>>7;*x^=*x<<17;*x}
fn control(x:&mut u64)->f32{(rng(x)%20001)as f32/10000.0-1.0}
fn main(){
    let mut state=0x2ddfab53u64;
    let mut steps=0;
    let r=0.29f32;
    for seed in 0..40 {
        let mut g=Game::new(seed);
        for _ in 0..2500{
            let dt=(rng(&mut state)%110)as f32/1000.0;
            let (s,f,x,y)=(control(&mut state),control(&mut state),control(&mut state),control(&mut state));
            let actions=match rng(&mut state)%12 {0=>1,1=>2,2=>4,_=>0};
            g.step(dt,s,f,x*0.2,y*0.15,actions);
            let p=g.position;
            assert!(p.iter().all(|x|x.is_finite()));
            assert!(p[0]>=r&&p[0]<=WIDTH as f32-r&&p[2]>=r&&p[2]<=DEPTH as f32-r);
            assert!(p[1]>=0.0&&p[1]<=HEIGHT as f32+4.0);
            let lo=[(p[0]-r+0.0002).floor() as i32,(p[1]+0.0002).floor()as i32,(p[2]-r+0.0002).floor()as i32];
            let hi=[(p[0]+r-0.0002).floor()as i32,(p[1]+1.78-0.0002).floor()as i32,(p[2]+r-0.0002).floor()as i32];
            for i in lo[0]..=hi[0]{for j in lo[1]..=hi[1]{for k in lo[2]..=hi[2]{
                assert_eq!(g.world.get(i,j,k),0,"position {p:?} cell {i},{j},{k}");
            }}}
            if steps%5==0 {assert!(g.view_projection(0.67).iter().all(|n|n.is_finite()));}
            if steps%257==0 {
                let bytes=g.world.save();
                let w=World::load(&bytes).ok().unwrap();
                g.replace_world(w);
                assert_eq!(bytes,g.world.save());
            }
            steps+=1;
        }
    }
    let mut g=Game::new(0);let mut w=World::new(0);
    for x in 0..WIDTH {for y in 0..HEIGHT{for z in 0..DEPTH { w.set(x,y,z,1); }}}
    let bytes=w.save();g.replace_world(World::load(&bytes).ok().unwrap());
    assert!(g.position[1]>= HEIGHT as f32);
    for _ in 0..60 {g.step(0.016,0.0,1.0,0.0,0.0,0);}
    assert!((g.position[1]-HEIGHT as f32).abs()<0.002);
    assert_eq!(bytes,g.world.save());
    println!("{steps} mixed-control steps with collision oracle, 389 reloads, all-solid world load: PASS");
}
