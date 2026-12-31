//! Paired host benchmark of optimized full BFS and dirty-region relighting.
//! No unsafe or FFI. Wall times are high-res; Linux thread CPU ticks from
//! /proc are deliberately coarse (CLK_TCK obtained separately). No phone claim.
#![allow(dead_code)]
#[path="light.rs"]mod light;
use light::*;
use std::{collections::VecDeque,time::Instant,hint::black_box};
#[derive(Default)]struct Sample{ns:u128,ticks:u64,peak:usize,reset:usize,pushes:usize,capacity:usize,full_updates:usize,dirty_updates:usize}
fn ticks()->u64{
    let s=std::fs::read_to_string("/proc/thread-self/stat").unwrap();let tail=s.rsplit_once(')').unwrap().1;
    let f:Vec<_>=tail.split_whitespace().collect();f[11].parse::<u64>().unwrap()+f[12].parse::<u64>().unwrap()
}
fn update_stats(a:&mut Sample,s:WorkStats){a.peak=a.peak.max(s.queue_peak);a.reset=a.reset.max(s.cells_reset);a.pushes+=s.pushes;}
fn run_full(g:Grid,b:&mut[Block],v:&mut Vec<u8>,q:&mut VecDeque<usize>,on:&[Edit],off:&[Edit],ops:usize)->Sample{
    let mut s=Sample::default();let c=ticks();let t=Instant::now();
    for i in 0..ops{let e=if i%2==0{on}else{off};for x in black_box(e){b[g.index(x.pos).unwrap()]=x.block;}
        let r=full_fast(g,black_box(b),v,q).unwrap();update_stats(&mut s,r);black_box(v.as_slice());}
    s.ns=t.elapsed().as_nanos();s.ticks=ticks()-c;s.capacity=q.capacity()*size_of::<usize>();s
}
fn run_inc(l:&mut Lighting,on:&[Edit],off:&[Edit],ops:usize,adaptive:bool)->Sample{
    let mut s=Sample::default();let c=ticks();let t=Instant::now();
    for i in 0..ops{let e=if i%2==0{on}else{off};let r=if adaptive{let r=l.edit_adaptive(black_box(e)).unwrap();match r.path{UpdatePath::Full=>s.full_updates+=1,UpdatePath::Dirty=>s.dirty_updates+=1,UpdatePath::Noop=>{}}r.stats}else{l.edit(black_box(e)).unwrap()};update_stats(&mut s,r);black_box(l.values());}
    s.ns=t.elapsed().as_nanos();s.ticks=ticks()-c;s.capacity=l.queue_capacity_bytes();s
}
fn run(name:&str,n:usize,style:u8,ops:usize){
    let g=Grid::new([n,n,n]).unwrap();let mut base=vec![Block::Air;g.len()];let m=n/2;let p=[m,m,m];
    let mut on=vec![];let mut off=vec![];
    match style{
        0=>{on.push(Edit{pos:p,block:Block::Glowstone});off.push(Edit{pos:p,block:Block::Air});}
        1=>{base[g.index(p).unwrap()]=Block::Glowstone;
            for y in m-4..=m+4{for z in m-4..=m+4{on.push(Edit{pos:[m+1,y,z],block:Block::Stone});off.push(Edit{pos:[m+1,y,z],block:Block::Air});}}}
        2=>{for y in (5..n).step_by(16){for z in (5..n).step_by(16){for x in (5..n).step_by(16){base[g.index([x,y,z]).unwrap()]=Block::Glowstone;}}}
            base[g.index(p).unwrap()]=Block::Air;on.push(Edit{pos:p,block:Block::Glowstone});off.push(Edit{pos:p,block:Block::Air});}
        _=>{for p in [[2,2,2],[n-3,n-3,n-3]]{on.push(Edit{pos:p,block:Block::Glowstone});off.push(Edit{pos:p,block:Block::Air});}}
    }
    let mut l=Lighting::new(g,base.clone()).unwrap();let mut auto=Lighting::new(g,base.clone()).unwrap();let mut b=base;let mut a=Vec::new();let mut q=VecDeque::new();full_fast(g,&b,&mut a,&mut q).unwrap();
    // Untimed correctness in both intermediate and final states, compared
    // to independent full signed-coordinate BFS and faster full BFS.
    for e in [&on,&off]{l.edit(e).unwrap();auto.edit_adaptive(e).unwrap();for x in e{b[g.index(x.pos).unwrap()]=x.block;}
        let mut oracle=Vec::new();let mut oq=VecDeque::new();full(g,&b,&mut oracle,&mut oq).unwrap();
        full_fast(g,&b,&mut a,&mut q).unwrap();assert_eq!(l.values(),oracle);assert_eq!(auto.values(),oracle);assert_eq!(a,oracle);}
    // Equal warm/steady allocation reuse; each batch even so both end off.
    run_full(g,&mut b,&mut a,&mut q,&on,&off,2);run_inc(&mut l,&on,&off,2,false);run_inc(&mut auto,&on,&off,2,true);
    let orders=[[0,1,2],[1,2,0],[2,0,1],[2,1,0],[1,0,2],[0,2,1]];
    for r in 0..12{
        let mut samples:[Sample;3]=std::array::from_fn(|_|Sample::default());
        let order=orders[r%6];let tag:String=order.iter().map(|&i|char::from(b'A'+i as u8)).collect();
        for i in order{
            samples[i]=match i{0=>run_full(g,&mut b,&mut a,&mut q,&on,&off,ops),
                1=>run_inc(&mut l,&on,&off,ops,false),_=>run_inc(&mut auto,&on,&off,ops,true)};
        }
        assert_eq!(l.values(),a);assert_eq!(auto.values(),a);
        for (i,s) in samples.iter().enumerate(){
            println!("{name},{n},{ops},{r},{tag},{},{},{},{},{},{},{},{},{},{}",
                ["full","dirty","adaptive"][i],s.ns,s.ticks,s.peak,s.reset,s.pushes,s.capacity,
                [0,l.queued_bitset_bytes(),auto.queued_bitset_bytes()][i],s.full_updates,s.dirty_updates);
        }
    }
}
fn main(){
    println!("case,edge,ops,round,order,variant,wall_ns,cpu_ticks,pending_peak,cells_reset,pushes,queue_capacity_bytes,bitset_bytes,full_updates,dirty_updates");
    run("sparse48",48,0,1024);run("wall48",48,1,512);run("distant48",48,3,1024);
    run("sparse64",64,0,512);run("sparse96",96,0,256);run("many_emitters64",64,2,32);
}
