// SPDX-License-Identifier: Apache-2.0
// Append to generated pinned Bank/extension in scratch, never live source.
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn cpu()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn timed(f:impl FnOnce()->u64)->(u128,u128,u64){let c=cpu();let s=Instant::now();let r=f();(s.elapsed().as_nanos(),cpu()-c,r)}
const WORLD:[u8;16]=[0x41;16];
fn naive_encode(a:&Bank<false>)->Vec<u8>{
    let mut v=Vec::with_capacity(36+a.nodes().len()*16+4);
    v.extend_from_slice(b"OPR1");v.extend_from_slice(&[1,0,0,0]);v.extend_from_slice(&WORLD);v.extend_from_slice(&a.clock().to_le_bytes());v.extend_from_slice(&(a.nodes().len()as u32).to_le_bytes());
    for n in a.nodes(){
        v.extend_from_slice(&[u8::from(n.watched),u8::from(n.powered),u8::from(n.due.is_some()),0]);
        v.extend_from_slice(&n.due.unwrap_or(0).to_le_bytes());v.extend_from_slice(&[0;4]);
    }v.extend_from_slice(&snap_crc(&v).to_le_bytes());v
}
fn naive_decode(v:&[u8])->(u64,Vec<Node>){
    assert!(v.len()>=40&&v.len()<=40+4096*16&&&v[..4]==b"OPR1"&&v[4..8]==[1,0,0,0]&&v[8..24]==WORLD);
    let now=u64::from_le_bytes(v[24..32].try_into().unwrap());let n=u32::from_le_bytes(v[32..36].try_into().unwrap())as usize;
    assert!((1..=4096).contains(&n)&&v.len()==40+n*16&&snap_crc(&v[..v.len()-4])==u32::from_le_bytes(v[v.len()-4..].try_into().unwrap()));
    fn parse(b:&[u8],now:u64)->Node{
        assert!(b[..3].iter().all(|&x|x<=1)&&b[3]==0&&b[12..16]==[0;4]);
        let raw=u64::from_le_bytes(b[4..12].try_into().unwrap());let powered=b[1]==1;
        let due=if b[2]==1{assert!(raw>now&&raw-now<=2&&(powered||raw.checked_add(2).is_some()));Some(raw)}else{assert!(raw==0&&!powered);None};
        Node{watched:b[0]==1,powered,due}
    }
    for b in v[36..v.len()-4].chunks_exact(16){black_box(parse(b,now));}
    let cells=v[36..v.len()-4].chunks_exact(16).map(|b|parse(b,now)).collect();(now,cells)
}
fn d(nodes:&[Node])->u64{nodes.iter().fold(0u64,|h,n|h.rotate_left(3)^u64::from(n.watched)^u64::from(n.powered)<<1^n.due.unwrap_or(0))}
fn main(){
 println!("shape,work,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,a_wire,b_wire");
 for shape in ["idle","sparse","mixed","dense"]{
    let mut a=Bank::<false>::new(4096,200).unwrap();
    match shape{
        "idle"=>{},"sparse"=>{for i in (0..4096).step_by(64){a.edit(i,true).unwrap();}a.step().unwrap();},
        "mixed"=>{for i in (0..4096).step_by(2){a.edit(i,true).unwrap();}a.step().unwrap();a.step().unwrap();for i in (1..4096).step_by(4){a.edit(i,true).unwrap();}},
        _=>{for i in 0..4096{a.edit(i,true).unwrap();}a.step().unwrap();}
    }
    let na=naive_encode(&a);let co=a.encode_snapshot(WORLD).unwrap();
    let n=naive_decode(&na);let c=Bank::<false>::decode_snapshot(&co,WORLD).unwrap();assert_eq!((n.0,&n.1),(c.clock(),&c.nodes));assert_eq!(a.nodes(),c.nodes());
    for work in ["encode","decode"]{for pair in 0..12{
        let aa=||timed(||{let mut h=0;for _ in 0..64{if work=="encode"{let w=naive_encode(&a);black_box(w.as_slice());h^=w.len()as u64;}else{let(n,c)=naive_decode(&na);h^=black_box(d(&c)^n);}}h});
        let bb=||timed(||{let mut h=0;for _ in 0..64{if work=="encode"{let w=a.encode_snapshot(WORLD).unwrap();black_box(w.as_slice());h^=w.len()as u64;}else{let c=Bank::<false>::decode_snapshot(&co,WORLD).unwrap();h^=black_box(d(c.nodes())^c.clock());}}h});
        let(x,y)=if pair%2==0{(aa(),bb())}else{let y=bb();let x=aa();(x,y)};if work=="decode"{assert_eq!(x.2,y.2)}
        println!("{shape},{work},{pair},{},{},{},{},{},{},{}",if pair%2==0{"AB"}else{"BA"},x.0,y.0,x.1,y.1,na.len(),co.len());
    }}
 }
}
