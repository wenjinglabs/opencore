// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
mod adapter;mod owner;mod controller;mod world;
use adapter::{Walker,ReadWorld,LocalFrame,ORIGINAL,Fault};
use owner::{Registry,Frame,Shape,PayloadOwner,OwnerLimits,codec::{ColdSection,MAX_BYTES}};
use controller::{PlayWorld,CellKind,Game,Cell,Vec3};
const UNKNOWN:&str="opencore:unsupported_shape";
fn kind([x,y,z]:Cell,extent:[i32;3])->CellKind{
    if (0..3).any(|i|[x,y,z][i]<0||[x,y,z][i]>=extent[i]) {return CellKind::Barrier}
    if x==6 && (14..=17).contains(&y) && z==6 {return CellKind::Barrier}
    if y==14 || (y>=14&&y<=18&&x==9&&(z%16)<12) || (y==19&&z==12&&(x%5)==2) {return CellKind::KnownSolid}
    CellKind::KnownAir
}
struct Oracle{extent:[i32;3]}
impl PlayWorld for Oracle{
    type Material=();type Error=Fault;
    fn occupied(&self,x:i32,y:i32,z:i32)->bool{kind([x,y,z],self.extent)!=CellKind::KnownAir}
    fn collision_solid(&self,c:Cell)->bool{kind(c,self.extent)!=CellKind::KnownAir}
    fn ray_cell(&self,c:Cell)->CellKind{kind(c,self.extent)}
    fn collision_wall(&self,p:Vec3)->bool{
        let [x,y,z]=p;
        !x.is_finite()||!y.is_finite()||!z.is_finite()||x<0.29||z<0.29||y<0.||x>self.extent[0]as f32-0.29||z>self.extent[2]as f32-0.29||y>self.extent[1]as f32-1.78
    }
    fn remove_block(&mut self,_:i32,_:i32,_:i32)->Result<bool,Fault>{Err(Fault::ReadOnly)}
    fn place_block(&mut self,_:i32,_:i32,_:i32,_:())->Result<bool,Fault>{Err(Fault::ReadOnly)}
}
fn main(){
    let mut lines=ORIGINAL.to_vec();lines.push(UNKNOWN);
    let r=Registry::new(&lines).unwrap();
    let raw=|line:&str|r.parse_line(line).unwrap().raw();
    let mut cells=0u64;let mut steps=0u64;let mut crossed=0;let mut seed=1u32;
    for (cx,cz,y) in [(0,0,0),(-1,-2,-2),(1_874_999,-1_874_999,-64),(-1_874_999,1_874_999,62)]{
        let f=Frame::new(Shape::new(1,2).unwrap(),cx,cz,y).unwrap();
        let a=LocalFrame::from_frame(f);let anchor=a.anchor();let extent=a.extent();
        assert_eq!(extent,[48,32,48]);
        let encoded:Vec<_>=f.keys().map(|k|{
            let origin=[k.x*16,k.y*16,k.z*16];let mut buf=[0u16;4096];
            for i in 0..4096{
                let c=[origin[0]-anchor[0]+(i%16)as i32,origin[1]-anchor[1]+(i/256)as i32,origin[2]-anchor[2]+(i/16%16)as i32];
                buf[i]=raw(match kind(c,extent){CellKind::KnownAir=>ORIGINAL[0],CellKind::KnownSolid=>ORIGINAL[3],CellKind::Barrier=>UNKNOWN,_=>unreachable!()});
            }
            ColdSection::encode(&r,r.fingerprint(),origin,&buf).unwrap()
        }).collect();
        let input:Vec<_>=encoded.iter().map(|c|c.bytes()).collect();
        let n=input.len();let o=PayloadOwner::new(&r,f,OwnerLimits{max_payloads:n+1,max_payload_bytes:n*8192+MAX_BYTES},&input).unwrap();
        let w=ReadWorld::new(&o).unwrap();
        for x in -1..=extent[0] {for y in -1..=extent[1] {for z in -1..=extent[2]{
            assert_eq!(w.cell([x,y,z]),kind([x,y,z],extent));cells+=1;
        }}}
        assert!(Walker::new(&o,[6.5,14.1,6.5]).is_err());
        assert!(Walker::new(&o,[f32::NAN,14.1,10.5]).is_err());
        let p=[3.5,15.001,5.5];
        let mut game=Walker::new(&o,p).unwrap();let mut oracle=Game::from_validated_pose(Oracle{extent},(),p).unwrap();
        for t in 0..6000{
            seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;
            let (s,fw,lx,ly,jump)=if t<200{(0.,0.,0.,0.,t%58==0)}else{(((seed&255) as f32-128.)/128.,(((seed>>8)&255)as f32-128.)/128.,((seed>>16&255)as f32-128.)*0.0003,0.,seed%53==0)};
            game.step(0.016,s,fw,lx,ly,jump);
            oracle.step_shared(0.016,s,fw,lx,ly,if jump{4}else{0}).unwrap();
            let [x,y,z]=oracle.position;let expected=[x,y,z,oracle.yaw,oracle.pitch,oracle.vertical_velocity()];
            assert_eq!(game.pose().map(f32::to_bits),expected.map(f32::to_bits));
            assert_eq!(game.view_projection(1.33).map(f32::to_bits),oracle.view_projection(1.33).map(f32::to_bits));
            assert_eq!(game.global(),std::array::from_fn(|i|f64::from(anchor[i])+f64::from(expected[i])));
            if y>=16.0 {crossed+=1;}
            steps+=1;
        }
        assert_eq!(o.epoch(),1);assert_eq!(o.memory().staged_payloads,0);
    }
    assert!(crossed>0);
    println!("PASS actual MCC1 3D controller: {cells} independent cells, {steps} exact pose/projection steps, {crossed} above vertical seam; signed ±30M, no mutation");
}
