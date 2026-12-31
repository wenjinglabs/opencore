//! Controlled 7-leaf original line reference: no game or file input.
#![allow(dead_code)]mod leaf;
use leaf::*;
fn print_row(phase:&str,offset:usize,s:&World<false>,f:&World<true>){assert_eq!(s.cells(),f.cells());print!("{phase},{offset}");for &d in &s.cells()[1..8]{print!(",{d}")}println!();}
fn main(){let shape=Shape::new(9,1,1).unwrap();let mut a=[7;9];a[0]=AIR;a[8]=AIR;let mut s=World::<false>::new(shape,&a,0).unwrap();let mut f=World::<true>::new(shape,&a,0).unwrap();s.step().unwrap();f.step().unwrap();
 println!("phase,offset,d1,d2,d3,d4,d5,d6,d7");print_row("initial",0,&s,&f);
 for (phase,before,after,last)in [("add",AIR,LOG,9usize),("remove",LOG,AIR,19usize)]{let e=[Edit{index:0,expected:before,value:after}];s.edit(&e).unwrap();f.edit(&e).unwrap();print_row(phase,0,&s,&f);for offset in 1..=last{s.step().unwrap();f.step().unwrap();print_row(phase,offset,&s,&f)}}
}
