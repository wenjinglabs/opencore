#[path="../native/world.rs"] mod world;
#[path="../native/game.rs"] mod game;
use world::{World,WIDTH as W,HEIGHT as H,DEPTH as D};
use game::Game;
const RAD:f32=0.29;
const BODY:f32=1.78;
const EYE:f32=1.62;
fn flat()->World{let mut w=World::new(37);for y in 0..H{for z in 0..D{for x in 0..W{w.set(x,y,z,if y==0{1}else{0});}}}w}
fn fresh()->Game{let mut g=Game::new(38);g.replace_world(flat());g.pitch=0.;g}
fn stationary(g:&mut Game,dt:f32,action:u32){g.step(dt,0.,0.,0.,0.,action);}
fn separate(g:&Game){
 let p=g.position;
 assert!(p.iter().all(|x|x.is_finite()));assert!(g.yaw.is_finite()&&g.pitch.is_finite());
 assert!(p[0]>=RAD-0.0002&&p[0]<=W as f32-RAD+0.0002&&p[2]>=RAD-0.0002&&p[2]<=D as f32-RAD+0.0002&&p[1]>=-0.0002&&p[1]<=H as f32+4.+0.0002,"bounds {:?}",p);
 let low=[p[0]-RAD,p[1],p[2]-RAD];let high=[p[0]+RAD,p[1]+BODY,p[2]+RAD];
 // Independent interval intersection, no calls to controller collision helper.
 // The controller documents a 1e-4 contact tolerance; allow only 2e-4 numerical overlap.
 for y in (low[1].floor() as i32-1)..=(high[1].ceil() as i32+1){
  for x in (low[0].floor() as i32-1)..=(high[0].ceil() as i32+1){
   for z in (low[2].floor() as i32-1)..=(high[2].ceil() as i32+1){
    if g.world.get(x,y,z)==0{continue;}
    let c=[x as f32,y as f32,z as f32];
    let overlap=std::array::from_fn::<_,3,_>(|i|high[i].min(c[i]+1.)-low[i].max(c[i]));
    assert!(overlap.iter().any(|n|*n<=0.0002),"player overlaps block ({x},{y},{z}), position={p:?}, overlap={overlap:?}");
   }
  }
 }
 assert!(g.view_projection(1.6).iter().all(|x|x.is_finite()));
}
fn run(g:&mut Game,frames:usize,strafe:f32,forward:f32){for _ in 0..frames{g.step(0.1,strafe,forward,0.,0.,0);separate(g);}}
#[test]fn movement_normalization_clamp_bounds_and_corner_slide(){
 let mut g=fresh();let p=g.position;
 g.step(f32::MAX,1.,1.,0.,0.,0);
 let horiz=((g.position[0]-p[0]).powi(2)+(g.position[2]-p[2]).powi(2)).sqrt();
 assert!((horiz-0.45).abs()<0.0001,"clamped diagonal movement {horiz}");separate(&g);
 g.yaw=0.;let p=g.position;g.step(0.1,0.,1.,0.,0.,0);assert!(g.position[2]<p[2]-0.449&& (g.position[0]-p[0]).abs()<1e-6);
 let mut g=fresh();for y in 1..7{for x in 12..24{g.world.set(x,y,15,3);}}
 run(&mut g,30,0.,1.);assert!((g.position[2]-16.29).abs()<0.002);
 let z=g.position[2];let x=g.position[0];run(&mut g,4,1.,1.);assert!((g.position[2]-z).abs()<0.002&&g.position[0]>x+0.9);
 run(&mut g,160,1.,1.);separate(&g);assert!(g.position[0]>31.70);assert!(g.position[2]<0.30);
}
#[test]fn jump_lands_and_ceiling_blocks(){
 let mut g=fresh();for _ in 0..8{stationary(&mut g,0.1,0);}
 let floor=g.position[1];assert!((floor-1.).abs()<0.002);
 let mut peak=floor;stationary(&mut g,0.1,4);let mut descended=false;
 for _ in 0..40{let old=g.position[1];stationary(&mut g,0.1,0);separate(&g);peak=peak.max(g.position[1]);descended|=g.position[1]<old-0.01;}
 assert!(peak>floor+0.7&&peak<floor+1.3&&descended);assert!((g.position[1]-floor).abs()<0.002);
 for x in 15..18{for z in 15..18{g.world.set(x,3,z,2);}}
 stationary(&mut g,0.1,4);separate(&g);assert!(g.position[1]<=3.-BODY+0.001);
 for _ in 0..10{stationary(&mut g,0.1,0);separate(&g);}
 assert!((g.position[1]-floor).abs()<0.002);
}
#[test]fn ray_actions_axis_reach_precedence_place_overlap(){
 let mut g=fresh();let eye=[g.position[0],g.position[1]+EYE,g.position[2]];
 let p=eye.map(|x|x.floor() as i32);
 let (x,y,z)=(p[0],p[1],p[2]);let rev=g.world.revision();
 // Six voxel steps are beyond the fixed five-block reach from the middle of a cell.
 g.world.set(x,y,z-6,3);let rev2=g.world.revision();stationary(&mut g,0.,1);
 assert_eq!(g.world.get(x,y,z-6),3);assert_eq!(g.world.revision(),rev2);
 g.world.set(x,y,z-3,3);stationary(&mut g,0.,2);
 assert_eq!(g.world.get(x,y,z-2),1);assert_eq!(g.world.get(x,y,z-3),3);
 stationary(&mut g,0.,3);assert_eq!(g.world.get(x,y,z-2),0);assert_eq!(g.world.get(x,y,z-3),3);
 stationary(&mut g,0.,1);assert_eq!(g.world.get(x,y,z-3),0);
 g.world.set(x,y,z-1,3);let before=g.world.revision();stationary(&mut g,0.,2);
 assert_eq!(g.world.get(x,y,z),0);assert_eq!(g.world.revision(),before,"must not place inside player's body");
 stationary(&mut g,0.,1);assert_eq!(g.world.get(x,y,z-1),0);
 g.yaw=std::f32::consts::FRAC_PI_2;g.world.set(x+3,y,z,2);stationary(&mut g,0.,2);assert_eq!(g.world.get(x+2,y,z),1);
 stationary(&mut g,0.,1);assert_eq!(g.world.get(x+2,y,z),0);assert!(g.world.revision()>rev);separate(&g);
}
fn transform(m:[f32;16],v:[f32;4])->[f32;4]{std::array::from_fn(|r|m[r]*v[0]+m[4+r]*v[1]+m[8+r]*v[2]+m[12+r]*v[3])}
#[test]fn camera_projection_for_known_forward_and_invalid_aspects(){
 let mut g=fresh();
 for (yaw,pitch) in [(0.,0.),(1.2,-0.6),(2.0,1.4),(-1.,-1.4)]{
  g.yaw=yaw;g.pitch=pitch;
  let (sy,cy)=yaw.sin_cos();let (sp,cp)=pitch.sin_cos();let f=[sy*cp,sp,-cy*cp];
  let right=[cy,0.,sy];let e=[g.position[0],g.position[1]+EYE,g.position[2]];
  let point=|dist:f32,offset:f32|[e[0]+f[0]*dist+right[0]*offset,e[1]+f[1]*dist,e[2]+f[2]*dist+right[2]*offset,1.];
  for aspect in [0.1,1.,1.6,10.,0.,-1.,f32::NAN,f32::INFINITY]{
   let m=g.view_projection(aspect);assert!(m.iter().all(|x|x.is_finite()));
   let center=transform(m,point(2.,0.));assert!((center[3]-2.).abs()<0.0001);assert!(center[0].abs()<0.0002&&center[1].abs()<0.0002);
   let right_pt=transform(m,point(2.,1.));assert!(right_pt[0]>0.);
   let left_pt=transform(m,point(2.,-1.));assert!(left_pt[0]<0.);
   assert!(transform(m,point(-1.,0.))[3]<0.);
  }
 }
}
fn next(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
#[test]fn randomized_inputs_contact_and_no_nan(){
 let mut seed=0xf01d_4321u64;
 for world_seed in [0,5,77]{
  let mut g=Game::new(world_seed);
  for i in 0..1500{
   let rand=|s:&mut u64|((next(s)%4001)as f32-2000.)/1000.;
   let d=match i%53{0=>f32::NAN,1=>f32::INFINITY,2=>-99.,3=>f32::MAX,_=>((next(&mut seed)%220)as f32)/1000.};
   let s=if i%101==0{f32::INFINITY}else{rand(&mut seed)};let f=rand(&mut seed);
   let yaw=if i%103==0{f32::NAN}else{rand(&mut seed)*0.5};
   let pitch=if i%107==0{f32::NEG_INFINITY}else{rand(&mut seed)*0.5};
   let action=if i%97==0{4}else{0};
   g.step(d,s,f,yaw,pitch,action);separate(&g);
  }
 }
}

#[test]fn load_world_replaces_state_and_spawns_on_top(){
 let mut g=fresh();g.yaw=2.0;g.pitch=-1.;stationary(&mut g,0.1,4);
 let mut next=flat();for y in 1..H{next.set(W/2,y,D/2,6);}
 let bytes=next.save();let loaded=World::load(&bytes).unwrap();g.replace_world(loaded);
 assert_eq!(g.world.save(),bytes);assert!((g.position[1]-H as f32-0.01).abs()<0.0001);
 assert_eq!(g.yaw,0.);assert!((g.pitch+0.24).abs()<0.0001);separate(&g);
 for _ in 0..20{stationary(&mut g,0.1,0);separate(&g);}
 assert!((g.position[1]-H as f32).abs()<0.002);
}
