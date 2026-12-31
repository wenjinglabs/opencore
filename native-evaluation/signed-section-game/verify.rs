// SPDX-License-Identifier: Apache-2.0
#[path="../section-payload-owner/owner.rs"]mod owner;
#[path="../voxel-opt/native/world.rs"]pub mod world;
mod controller;mod section_play;mod fixtures;
mod baseline{include!(env!("SIGNED_GAME_BASELINE"));pub fn vertical(g:&Game)->f32{g.vertical}}
use owner::{Key,Limits,Format,HOT_BYTES,codec::MAX_BYTES,residency::{MAX_COORD,Error as PlannerError}};
use section_play::{Session,Frame,Access,MoveMode,Error,ORIGINAL,CellCache16};
use world::{World,WIDTH,HEIGHT,DEPTH};
use fixtures::{registry,inputs,refs,shape_flat};
fn limits(radius:u8,teleport:bool)->Limits{
    let area=(2*usize::from(radius)+1).pow(2);let n=if teleport{2*area}else{area};
    Limits{max_owned_payloads:n+1,max_owned_payload_bytes:n*HOT_BYTES+MAX_BYTES}
}
fn same_pose(a:([f32;3],f32,f32,f32),b:([f32;3],f32,f32,f32)){
    assert_eq!(a.0.map(f32::to_bits),b.0.map(f32::to_bits));assert_eq!(a.1.to_bits(),b.1.to_bits());
    assert_eq!(a.2.to_bits(),b.2.to_bits());assert_eq!(a.3.to_bits(),b.3.to_bits());
}
fn far_precision(){
    let f=Frame::new(Key{x:-1,z:-1},1,-2).unwrap();
    assert_eq!(f.anchor(),[-16,-32,-16]);
    assert_eq!(f.locate([15,2,15]),Some((Key{x:-1,z:-1},15+16*15+256*2)));
    assert_eq!(f.locate([16,2,16]),Some((Key{x:0,z:0},256*2)));
    assert_eq!(f.locate([-1,0,-1]),Some((Key{x:-2,z:-2},15+16*15)));
    assert!(f.locate([-17,0,0]).is_none());assert!(f.locate([0,16,0]).is_none());
    let near=Frame::new(Key{x:0,z:-1},1,-2).unwrap();
    let p=[15.5,1.01,8.5];let rebase=f.rebase(p,near).unwrap();
    assert_eq!(rebase[0],-0.5);assert_eq!(f.global(p),near.global(rebase));
    assert_eq!(f.rebase([f32::from_bits(1),1.,8.],near),Err(Error::Precision),"tiny lost fraction fails closed");
    assert!(Frame::new(Key{x:MAX_COORD,z:0},1,0).is_err());
    assert!(Frame::new(Key{x:0,z:0},1,MAX_COORD+1).is_err());
    let far=Frame::new(Key{x:MAX_COORD-1,z:-MAX_COORD+1},1,MAX_COORD).unwrap();
    assert_eq!(far.locate([16,15,-1]),Some((Key{x:MAX_COORD,z:-MAX_COORD},0+16*15+256*15)));
    assert_eq!(far.global([0.5,1.01,0.5])[0],29_999_984.5);
}
fn directed_ray(){
    let reg=registry();let center=Key{x:-1,z:-1};let f=Frame::new(center,1,-2).unwrap();
    let shape=|x:i32,y:i32,z:i32|if y==2&&x==3&&z==-1{3}else{shape_flat(x,y,z)};
    let data=inputs(&reg,None,f,1,Format::Mcc1,shape);
    let mut s=Session::<true>::load(&reg,f,limits(1,true),Format::Mcc1,&refs(&data),[15.5,1.01,15.5]).unwrap();
    s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();
    assert_eq!(s.access([19,2,15]),Access::Solid);assert_eq!(s.access([18,2,15]),Access::Air);
    let key=Key{x:0,z:-1};let initial=s.entry(key).unwrap().stamp;
    s.select(7).unwrap();assert!(s.step(0.,0.,0.,0.,0.,2).unwrap());
    let v=s.view(key).unwrap();let raw=v.cells[2+16*15+256*2];
    assert_eq!(reg.canonical(reg.from_raw(raw).unwrap()),Some(ORIGINAL[7]));
    assert!(s.entry(key).unwrap().dirty);assert_eq!(s.entry(key).unwrap().stamp.revision,initial.revision+1);
    assert!(s.step(0.,0.,0.,0.,0.,3).unwrap());assert_eq!(s.access([18,2,15]),Access::Air);
    assert!(s.step(0.,0.,0.,0.,0.,1).unwrap());assert_eq!(s.access([19,2,15]),Access::Air);
    assert_eq!(s.entry(key).unwrap().stamp.revision,initial.revision+3);
    // Cross the negative/global-zero section seam without flattening coords.
    for _ in 0..8{s.step(0.1,0.,1.,0.,0.,0).unwrap();assert!(s.clear_body());}
    assert!(s.global_position()[0]>0.);assert!((s.global_position()[1]-(-32.+1.0)).abs()<0.002);
    // Dirty anywhere blocks even overlap shift before any staged publication.
    let old=s.pose();let next=Frame::new(Key{x:0,z:-1},1,-2).unwrap();
    let more=inputs(&reg,Some(f),next,1,Format::Mcc1,shape);
    assert_eq!(s.move_window(next.center(),MoveMode::KeepPose,Format::Mcc1,&refs(&more)),Err(Error::Dirty));
    same_pose(old,s.pose());assert_eq!(s.frame(),f);
    // Exact snapshot/ack test on synthetic bytes only, not disk durability.
    let stamp=s.entry(key).unwrap().stamp;let snapshot=s.snapshot(stamp).unwrap();
    let mut bad=snapshot.bytes().to_vec();bad[0]^=1;
    assert!(s.acknowledge_verified(stamp,&bad).is_err());
    assert!(s.entry(key).unwrap().dirty);s.acknowledge_verified(stamp,snapshot.bytes()).unwrap();
    assert!(!s.entry(key).unwrap().dirty);
    // This pose may carry a tiny nonrepresentable fraction after walking.
    // Demonstrate explicit exact overlap relocation from a representable pose
    // without moving the window or silently altering prior dirty data.
    s.move_window(f.center(),MoveMode::Teleport([15.5,1.01,8.5]),Format::Mcc1,&[]).unwrap();
    let global=s.global_position();let saved_pose=s.pose();let retained=s.entry(key).unwrap();
    s.move_window(next.center(),MoveMode::KeepPose,Format::Mcc1,&refs(&more)).unwrap();
    assert_eq!(s.global_position(),global);assert_eq!(s.pose().1.to_bits(),saved_pose.1.to_bits());
    assert_eq!(s.entry(key).unwrap(),retained);assert!(s.clear_body());
    println!("PASS negative seam ray place amber/remove exact stamps, movement, dirty refusal/verified readback, exact overlap rebase");
}
fn barriers(){
    let reg=registry();let f=Frame::new(Key{x:-1,z:-1},1,0).unwrap();
    let shape=|x:i32,y:i32,z:i32|if x==1&&(1..=4).contains(&y)&&z==-1{8}
        else if x==3&&y==2&&z==-1{3}else{shape_flat(x,y,z)};
    let data=inputs(&reg,None,f,1,Format::Mcs2,shape);
    let mut s=Session::<false>::load(&reg,f,limits(1,true),Format::Mcs2,&refs(&data),[15.5,1.01,15.5]).unwrap();
    s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();
    assert_eq!(s.access([17,2,15]),Access::Unsupported);assert_eq!(s.access([19,2,15]),Access::Solid);
    let e=s.entry(Key{x:0,z:-1}).unwrap();
    for a in [1,2,3]{assert!(!s.step(0.,0.,0.,0.,0.,a).unwrap(),"unsupported ray terminates");}
    assert_eq!(s.entry(Key{x:0,z:-1}),Some(e));assert_eq!(s.access([19,2,15]),Access::Solid);
    for _ in 0..100{s.step(0.1,0.,1.,0.,0.,0).unwrap();assert!(s.clear_body());}
    assert!(s.global_position()[0]<=1.-f64::from(controller::RADIUS)+0.001);
    // Explicit same-window safe teleport near outer loaded boundary. Unknown
    // beyond boundary cannot be entered or used as a hit/placement target.
    s.move_window(f.center(),MoveMode::Teleport([31.5,1.01,8.5]),Format::Mcs2,&[]).unwrap();
    assert_eq!(s.access([32,2,8]),Access::Outside);
    let before=s.entry(Key{x:0,z:-1}).unwrap();
    assert!(!s.step(0.,0.,0.,0.,0.,1).unwrap());assert!(!s.step(0.,0.,0.,0.,0.,2).unwrap());
    for _ in 0..80{s.step(0.1,0.,1.,0.,0.,0).unwrap();assert!(s.clear_body());}
    assert!(s.pose().0[0]<=32.-controller::RADIUS+0.001);assert_eq!(s.entry(Key{x:0,z:-1}),Some(before));
    let high=|_:i32,y:i32,_:i32|if y<=13{3}else{0};
    let hi=inputs(&reg,None,f,1,Format::Mcc1,high);
    let mut t=Session::<true>::load(&reg,f,limits(1,true),Format::Mcc1,&refs(&hi),[8.5,14.01,8.5]).unwrap();
    for i in 0..50{t.step(0.1,0.,0.,0.,0.,if i==0{4}else{0}).unwrap();assert!(t.clear_body());assert!(t.pose().0[1]<=16.-controller::BODY);}
    assert_eq!(t.access([8,16,8]),Access::Outside);
    println!("PASS unsupported stored state blocks ray and movement, no hidden flattening; missing/outside boundary and bounded Y jump");
}
fn switch_guards(){
    let reg=registry();let f=Frame::new(Key{x:-1,z:0},1,0).unwrap();
    let data=inputs(&reg,None,f,1,Format::Mcc1,shape_flat);
    let mut s=Session::<true>::load(&reg,f,limits(1,true),Format::Mcc1,&refs(&data),[8.5,1.01,8.5]).unwrap();
    let old=s.pose();let leave=Key{x:-2,z:-1};let retained=s.entry(leave).unwrap().stamp;
    s.pin(retained,true).unwrap();
    let next=Frame::new(Key{x:0,z:0},1,0).unwrap();let ni=inputs(&reg,Some(f),next,1,Format::Mcc1,shape_flat);
    assert_eq!(s.move_window(next.center(),MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&refs(&ni)),Err(Error::Owner(owner::Error::Planner(PlannerError::Pin))));
    assert_eq!(s.frame(),f);same_pose(old,s.pose());assert!(s.entry(leave).unwrap().pinned);
    s.pin(retained,false).unwrap();
    // Missing required incoming input; current window/pose untouched.
    let far=Frame::new(Key{x:MAX_COORD-1,z:-MAX_COORD+1},1,0).unwrap();let incoming=inputs(&reg,None,far,1,Format::Mcc1,shape_flat);
    let mut bad=refs(&incoming);bad.pop();
    assert!(s.move_window(far.center(),MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&bad).is_err());assert_eq!(s.frame(),f);same_pose(old,s.pose());
    // Corrupt target body bytes, wrong origin, duplicate keys, unsupported
    // destination pose all reject BEFORE commit of resident data.
    let mut changed=incoming.clone();let i=changed.iter().position(|p|p.0==far.center()).unwrap();changed[i].1[0]^=1;
    assert!(s.move_window(far.center(),MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&refs(&changed)).is_err());
    let mut wrong=incoming.clone();let other=if i==0{1}else{0};wrong[i].1=wrong[other].1.clone();
    assert_eq!(s.move_window(far.center(),MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&refs(&wrong)),Err(Error::Inputs));
    let mut dup=refs(&incoming);dup[1].0=dup[0].0;assert_eq!(s.move_window(far.center(),MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&dup),Err(Error::Inputs));
    let blocked=inputs(&reg,None,far,1,Format::Mcc1,|_,y,_|if y==1||y==2{8}else{shape_flat(0,y,0)});
    assert_eq!(s.move_window(far.center(),MoveMode::Teleport([8.5,1.01,8.5]),Format::Mcc1,&refs(&blocked)),Err(Error::BlockedPose));
    assert!(s.move_window(far.center(),MoveMode::Teleport([f32::NAN,1.,0.]),Format::Mcc1,&refs(&incoming)).is_err());
    assert!(s.move_window(far.center(),MoveMode::KeepPose,Format::Mcc1,&refs(&incoming)).is_err());
    assert_eq!(s.frame(),f);same_pose(old,s.pose());
    s.move_window(far.center(),MoveMode::Teleport([0.5,1.01,0.5]),Format::Mcc1,&refs(&incoming)).unwrap();
    assert_eq!(s.frame(),far);assert_eq!(s.global_position()[0],29_999_984.5);
    assert_eq!(s.global_position()[2],-29_999_983.5);assert_eq!(s.pose().3.to_bits(),0f32.to_bits());
    assert!(s.entry(leave).is_none());assert!(s.clear_body());
    let m=s.memory();assert_eq!(m.resident_count,9);assert!(m.peak_reserved_payload_bytes<=m.limits.max_owned_payload_bytes);
    assert!(s.preflight_peak_bytes()<=m.limits.max_owned_payload_bytes);
    // Budget-constrained owner retains old world on far teleport refusal.
    let mut low=Session::<true>::load(&reg,f,limits(1,false),Format::Mcc1,&refs(&data),[8.5,1.01,8.5]).unwrap();
    let e=low.move_window(far.center(),MoveMode::Teleport([0.5,1.01,0.5]),Format::Mcc1,&refs(&incoming));
    assert!(matches!(e,Err(Error::Budget)|Err(Error::Owner(owner::Error::Budget))));
    assert_eq!(low.frame(),f);same_pose(old,low.pose());assert!(low.entry(leave).is_some());
    println!("PASS pinned/missing/CRC/origin/duplicate/unsupported/NaN/budget teleport refusal unchanged, far signed teleport, {}B resident peak-owned reservation {}B preflight {}B",m.resident_payload_bytes,m.peak_reserved_payload_bytes,s.preflight_peak_bytes());
}
fn next(r:&mut u32)->u32{*r^=*r<<13;*r^=*r>>17;*r^=*r<<5;*r}
fn signed(r:&mut u32)->f32{(next(r)%4097)as f32/2048.-1.}
fn legacy_replay(){
    let mut steps=0;let mut edits=0;let mut snapshots=0;
    for seed in 1u32..=8{
        let mut a=baseline::Game::new(seed);let mut b=controller::Game::new(seed);let mut r=0x49ca_f021^seed;
        for i in 0..12500{
            if i%997==0{let bytes=a.world.save();assert_eq!(bytes,b.world.save());snapshots+=1;
                a.replace_world(World::load(&bytes).unwrap());b.replace_world(World::load(&bytes).unwrap());}
            let q=next(&mut r);let id=1+(q%6)as i32;assert!(a.select_material(id)&&b.select_material(id));
            let dt=[0.,0.0083,0.0167,0.05,0.1,0.25,f32::NAN][q as usize%7];
            let s=signed(&mut r);let f=signed(&mut r);let lx=if q%101==0{f32::INFINITY}else{signed(&mut r)*0.5};
            let ly=if q%127==0{f32::NAN}else{signed(&mut r)*0.4};let action=q>>13&7;
            let rev=a.world.revision();a.step(dt,s,f,lx,ly,action);b.step(dt,s,f,lx,ly,action);
            same_pose((a.position,a.yaw,a.pitch,baseline::vertical(&a)),(b.position,b.yaw,b.pitch,b.vertical_velocity()));
            let aspect=if q%113==0{f32::NAN}else{0.2+(q%600)as f32/100.};
            assert_eq!(a.view_projection(aspect).map(f32::to_bits),b.view_projection(aspect).map(f32::to_bits));
            assert_eq!(a.world.mesh_blocks(),b.world.mesh_blocks());assert_eq!(a.world.revision(),b.world.revision());
            for j in 0..4{assert_eq!(a.world.chunk_revision(j),b.world.chunk_revision(j))}
            if i%128==0{assert_eq!(a.world.save(),b.world.save());snapshots+=1}
            if a.world.revision()!=rev{edits+=1}steps+=1;
        }
    }assert!(edits>0);
    println!("PASS immutable 0.13 legacy {steps} steps rotating palette, bit-exact pose/velocity/matrix/all cells/revisions, {edits} edits and {snapshots} VXL comparisons");
}
fn cache_directed<C:section_play::LookupCache>(s:&mut Session<'_,true,C>){
    s.step(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,0).unwrap();s.select(7).unwrap();
    assert_eq!(s.access([18,2,15]),Access::Air); // warm known-air key
    assert!(s.step(0.,0.,0.,0.,0.,2).unwrap());assert_eq!(s.access([18,2,15]),Access::Solid);
    assert!(s.step(0.,0.,0.,0.,0.,1).unwrap());assert_eq!(s.access([18,2,15]),Access::Air);
    assert_eq!(s.access([23,2,23]),Access::Unsupported); // blocked storage
    assert_eq!(s.access([32,2,0]),Access::Outside);
}
fn cache_gate(){
    let reg=registry();let f=Frame::new(Key{x:-1,z:-1},1,0).unwrap();
    let shape=|x:i32,y:i32,z:i32|if y==2&&x==3&&z==-1{3}else if x==7&&z==7&&(1..=4).contains(&y){8}else{shape_flat(x,y,z)};
    let data=inputs(&reg,None,f,1,Format::Mcc1,shape);
    let mut cached=Session::<true,CellCache16>::load(&reg,f,limits(1,true),Format::Mcc1,&refs(&data),[15.5,1.01,15.5]).unwrap();
    let mut direct=Session::<true>::load(&reg,f,limits(1,true),Format::Mcc1,&refs(&data),[15.5,1.01,15.5]).unwrap();
    cache_directed(&mut cached);cache_directed(&mut direct);
    let mut r=0x8a64_25d1;let mut comparisons=0;
    for i in 0..25000{
        let q=next(&mut r);let dt=[0.,0.0083,0.0167,0.05,0.1][q as usize%5];
        let(strafe,forward,lx,ly)=(signed(&mut r),signed(&mut r),signed(&mut r)*0.3,signed(&mut r)*0.3);
        let action=q>>13&7;assert_eq!(cached.step(dt,strafe,forward,lx,ly,action),direct.step(dt,strafe,forward,lx,ly,action));
        same_pose(cached.pose(),direct.pose());assert!(cached.clear_body()&&direct.clear_body());
        for _ in 0..12{
            let c=[(next(&mut r)%60)as i32-22,(next(&mut r)%20)as i32-2,(next(&mut r)%60)as i32-22];
            assert_eq!(cached.access(c),direct.access(c));comparisons+=1;
        }
        if i%64==0||i==24999{
            for key in fixtures::incoming_keys(None,f,1){
                let a=cached.view(key).unwrap();let b=direct.view(key).unwrap();
                assert_eq!(a.cells,b.cells);assert_eq!((a.stamp.generation,a.stamp.revision),(b.stamp.generation,b.stamp.revision));
                let ea=cached.entry(key).unwrap();let eb=direct.entry(key).unwrap();assert_eq!((ea.dirty,ea.pinned),(eb.dirty,eb.pinned));
            }
        }
    }
    // Explicit test-only exact readback; no claim of durable file.
    for k in fixtures::incoming_keys(None,f,1){
        let ca=cached.entry(k).unwrap();let da=direct.entry(k).unwrap();
        if ca.dirty{let b=cached.snapshot(ca.stamp).unwrap();cached.acknowledge_verified(ca.stamp,b.bytes()).unwrap();}
        if da.dirty{let b=direct.snapshot(da.stamp).unwrap();direct.acknowledge_verified(da.stamp,b.bytes()).unwrap();}
    }
    let next=Frame::new(Key{x:4,z:5},1,0).unwrap();
    let before=cached.access([8,2,8]);
    let new=if before==Access::Solid{0}else{7};let want=if new==0{Access::Air}else{Access::Solid};
    let changed=inputs(&reg,None,next,1,Format::Mcc1,|x,y,z|if x==next.anchor()[0]+8&&z==next.anchor()[2]+8&&y==2{new}else{shape_flat(x,y,z)});
    // Same exact local key now points at a DIFFERENT section/anchor. Invalidate
    // only after successful owner commit, old cell remains on failure.
    let old=cached.pose();let mut bad=refs(&changed);bad.pop();
    assert!(cached.move_window(next.center(),MoveMode::Teleport([8.5,1.01,9.5]),Format::Mcc1,&bad).is_err());
    same_pose(old,cached.pose());assert_eq!(cached.frame(),f);assert_eq!(cached.access([8,2,8]),before);
    cached.move_window(next.center(),MoveMode::Teleport([8.5,1.01,9.5]),Format::Mcc1,&refs(&changed)).unwrap();
    direct.move_window(next.center(),MoveMode::Teleport([8.5,1.01,9.5]),Format::Mcc1,&refs(&changed)).unwrap();
    assert_ne!(before,want);assert_eq!(cached.access([8,2,8]),want);assert_eq!(cached.access([8,2,8]),direct.access([8,2,8]));
    same_pose(cached.pose(),direct.pose());assert!(cached.clear_body());
    println!("PASS optional exact epoch/key cache 25k shared controller steps, {comparisons} random negative/boundary/missing/unsupported reads, exact edits/dirty/readback/teleport invalidation");
}
fn main(){far_precision();directed_ray();barriers();switch_guards();legacy_replay();cache_gate();println!("PASS generalized signed section controller")}
