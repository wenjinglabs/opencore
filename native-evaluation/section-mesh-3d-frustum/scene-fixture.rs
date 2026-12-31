// SPDX-License-Identifier: Apache-2.0
// Actual checked WindowSession fixture over private original synthetic cells.
use owner::{Frame,Key,Shape,Registry,BudgetedOwner,BudgetLimits,HOT_BYTES,HOT_CELLS,WIRE_BYTES};
use adapter::{WindowSession,LocalFrame,MoveMode};
#[derive(Clone,Copy)]struct Source{ids:[u16;10],origin:[i32;3],case:&'static str,level:i32}
impl Source{
 fn new(r:&Registry,f:Frame,case:&'static str,h:u8)->Self{Self{ids:fixtures::ids(r),origin:LocalFrame::from_frame(f).anchor(),case,level:if h==1{8}else{20}}}
 fn raw(&self,k:Key)->[u16;HOT_CELLS]{std::array::from_fn(|i|{let[x,y,z]=[k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32];let local_y=y-self.origin[1];let id=if self.case=="empty"{0}else if local_y==self.level-2{3}else if (self.level-1..=self.level+3).contains(&local_y){0}else{fixtures::shape(self.case,41,x,y,z)};self.ids[id]})}
}
fn frame(r:u8,h:u8,x:i32,y:i32,z:i32)->Frame{Frame::new(Shape::new(r,h).unwrap(),x,z,y).unwrap()}
fn pose(r:u8,h:u8)->[f32;3]{let x=16.*r as f32+8.5;[x,if h==1{8.5}else{20.5},x]}
fn session<'r>(r:&'r Registry,f:Frame,src:Source,local:[f32;3])->WindowSession<'r>{let n=f.keys().count();let budget=BudgetLimits{bytes:2*n*HOT_BYTES+3*WIRE_BYTES,slots:2*n+3,jobs:2};let o=BudgetedOwner::new_original(r,f,budget,|k,c|*c=src.raw(k)).unwrap();let s=WindowSession::new(o,local).unwrap();assert!(s.clear_body());s}
fn stage(s:&mut WindowSession<'_>,r:&Registry,t:owner::Ticket,src:Source){for i in 0..s.incoming(t).unwrap().len(){let k=s.incoming(t).unwrap()[i];let mut j=s.reserve_job(t,k).unwrap();j.encode(r,&src.raw(k)).unwrap();s.stage(&j).unwrap();}}
fn camera_step(s:&mut WindowSession<'_>,i:usize){let look=[(0.,0.),(0.85,0.10),(1.5,-0.36),(-2.30,0.90),(2.95,-1.25),(-0.60,0.30),(0.35,-0.60)][i%7];s.step(0.,0.,0.,look.0,look.1,false).unwrap();assert!(s.clear_body());}
