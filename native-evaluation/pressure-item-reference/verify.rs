// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
#[path="indexed-heap/heap.rs"] mod heap;use heap::queue;mod plate;
use plate::*;
fn main(){
    let kinds=[Kind::Stone,Kind::Oak];let mut a=Scan::new(&kinds).unwrap();let mut b=Scheduled::indexed(&kinds).unwrap();let mut c=PlateWheel::new(&kinds).unwrap();
    assert_eq!(a.view(),b.view());a.set_item(0,true).unwrap();a.set_item(1,true).unwrap();b.set_item(0,true).unwrap();b.set_item(1,true).unwrap();c.set_item(0,true).unwrap();c.set_item(1,true).unwrap();
    let states=|s:&[Plate]|[s[0].powered,s[1].powered];
    for t in 0..10{if t>0{a.step().unwrap();b.step().unwrap();c.step().unwrap();}assert_eq!(a.view(),b.view());assert_eq!(a.view(),c.view());assert_eq!(states(a.view()),[false,t>0]);}
    a.set_item(0,false).unwrap();a.set_item(1,false).unwrap();b.set_item(0,false).unwrap();b.set_item(1,false).unwrap();c.set_item(0,false).unwrap();c.set_item(1,false).unwrap();
    for t in 0..13{if t>0{a.step().unwrap();b.step().unwrap();c.step().unwrap();}assert_eq!(a.view(),b.view());assert_eq!(a.view(),c.view());assert_eq!(states(a.view()),[false,t<12]);}
    let mut checks=0usize;let mut edits=0usize;let mut seed=1u64;
    for n in [1,2,17,256,4096]{
        let k:Vec<_>=(0..n).map(|i|if i%3==0{Kind::Stone}else{Kind::Oak}).collect();
        let mut a=Scan::new(&k).unwrap();let mut b=Scheduled::indexed(&k).unwrap();let mut c=PlateWheel::new(&k).unwrap();
        for _ in 0..1024{
            for _ in 0..(n.min(16)){seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;let i=seed as usize%n;let present=seed&128!=0;a.set_item(i,present).unwrap();b.set_item(i,present).unwrap();c.set_item(i,present).unwrap();edits+=1;}
            let before=a.view().to_vec();assert_eq!(a.set_item(n,true),Err(Fault::Index));assert_eq!(b.set_item(n,true),Err(Fault::Index));assert_eq!(c.set_item(n,true),Err(Fault::Index));assert_eq!(before,a.view());assert_eq!(a.view(),b.view());assert_eq!(a.view(),c.view());
            a.step().unwrap();b.step().unwrap();c.step().unwrap();assert_eq!(a.now(),b.now());assert_eq!(a.now(),c.now());assert_eq!(a.view(),b.view());assert_eq!(a.view(),c.view());checks+=n;
        }
    }
    println!("PASS exact authored 24 item plate observations (initial+10+13); {edits} synthetic item edits, {checks} exact plate checks, no general entity or Minecraft scheduler claim");
}
