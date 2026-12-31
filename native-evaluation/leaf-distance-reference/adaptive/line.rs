//! Four exact original reference paths for the pinned controlled line.
#![allow(dead_code)]mod leaf;
use leaf::*;
fn row(phase:&str,i:usize,s:&World<false>,f:&World<true>,a:&[AdaptiveWorld;2]){assert_eq!(s.cells(),f.cells());for m in a{assert_eq!(s.cells(),m.cells())}print!("{phase},{i}");for v in &s.cells()[1..8]{print!(",{v}")}println!()}
fn main(){let shape=Shape::new(9,1,1).unwrap();let mut raw=[7;9];raw[0]=AIR;raw[8]=AIR;let mut s=World::<false>::new(shape,&raw,0).unwrap();let mut f=World::<true>::new(shape,&raw,0).unwrap();let mut a=[AdaptiveWorld::new(shape,&raw,0,AdaptivePolicy::Conservative).unwrap(),AdaptiveWorld::new(shape,&raw,0,AdaptivePolicy::Aggressive).unwrap()];s.step().unwrap();f.step().unwrap();for m in &mut a{m.step().unwrap();}
 println!("phase,offset,d1,d2,d3,d4,d5,d6,d7");row("initial",0,&s,&f,&a);
 for(phase,before,after,last)in[("add",AIR,LOG,9),("remove",LOG,AIR,19)]{let e=[Edit{index:0,expected:before,value:after}];s.edit(&e).unwrap();f.edit(&e).unwrap();for m in &mut a{m.edit(&e).unwrap();}row(phase,0,&s,&f,&a);for i in 1..=last{s.step().unwrap();f.step().unwrap();for m in &mut a{m.step().unwrap();}row(phase,i,&s,&f,&a)}}
}
