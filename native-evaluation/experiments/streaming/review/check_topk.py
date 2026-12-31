#!/usr/bin/env python3
"""Run the exact fixed-version top-k functions against an independent full stable sort."""
import argparse, hashlib, os, subprocess, tempfile
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('candidate_bounded',type=Path)
p.add_argument('--rustc',default=os.getenv('RUSTC','rustc'));a=p.parse_args()
b=a.candidate_bounded.read_bytes()
assert hashlib.sha256(b).hexdigest()=='92e4bd9d3588b7abb254a900621375bf725b4e06c668f5cdd4fd506ca1c5b1ed'
rust='''
type V=(i64,i32,i32,[u64;4]);
fn rng(s:&mut u64)->u64{*s^=*s<<13; *s^=*s>>7; *s^=*s<<17; *s}
fn check(input:&[V],room:usize,buf:&mut Vec<V>){
 buf.clear();let mut cut=None;
 let mut best=input.to_vec();best.sort();best.truncate(room);
 let threshold=room.saturating_mul(2).max(32);
 for &v in input{
   let prev=cut;
   funcs::push_nearest(buf,room,&mut cut,v);
   assert!(buf.len()<threshold || threshold==usize::MAX);
   if let (Some(a),Some(b))=(prev,cut){assert!(a>=b);}
 }
 funcs::nearest_first(buf,room);
 assert_eq!(*buf,best); // includes the multiplicity of ties, not just a set of keys.
}
fn val(i:i32)->V{((i%5) as i64,i/3%3,i%2,[((i+5)%3) as u64,0,0,(i%2) as u64])}
fn main(){
 let mut n=0u64;let mut buf=vec![];
 for size in 0..=7{for code in 0..3i32.pow(size){let mut c=code;
  let vals=(0..size).map(|_|{let v=val(c%3);c/=3;v}).collect::<Vec<_>>();
  for room in 0..=9{check(&vals,room,&mut buf);n+=1;}
 }}
 let mut s=0x123a2210d594fea4;
 for iter in 0..2048{let len=(rng(&mut s)%384) as usize;let order=iter%5;
  let mut vals=(0..len).map(|_|val((rng(&mut s)%64) as i32)).collect::<Vec<_>>();
  if order==1{vals.sort()}else if order==2{vals.sort_by(|a,b|b.cmp(a))}
  else if order==3{for v in &mut vals{v.0=0;v.1=0;v.2=0;}}else if order==4{vals.fill(val(5));}
  for room in [0,1,2,15,16,17,31,32,33,63,64,65,len,usize::MAX/2+1,usize::MAX]{
   check(&vals,room,&mut buf);n+=1;
  }
 }
 let mut already_large:Vec<V>=Vec::with_capacity(8192);let before=already_large.capacity();
 check(&[val(0);65],1,&mut already_large);assert_eq!(already_large.capacity(),before);
 println!("{} stable-full-sort differential cases, full key/multiplicity matched",n);
 println!("existing capacity {} retained after tiny k=1 run; logical scratch bound is not retained heap bound",before);
}
'''
with tempfile.TemporaryDirectory() as tmp:
    src=Path(tmp)/'test.rs'; exe=Path(tmp)/'test'
    src.write_text('mod funcs {\n'+b.decode()+'\n}\n'+rust)
    subprocess.run([a.rustc,'--edition=2024','-O',str(src),'-o',str(exe)],check=True)
    subprocess.run([str(exe)],check=True)
