// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use owner::{Key,Registry,codec::{ColdSection,CELLS},residency::MAX_COORD};
use section_play::{ORIGINAL,UNSUPPORTED};
use terrain::Terrain;
use std::{ffi::c_long,time::Instant,hint::black_box};
#[repr(C)]struct Ts{sec:c_long,ns:c_long}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
#[derive(Clone,Copy)]enum Method{Ref,Columns,Rows,TileColumns,ColumnsEncode,TileEncode,RowsEncode,DirectEncode}
fn fill(t:&Terrain,r:&Registry,k:Key,o:&mut[u16;CELLS],m:Method){
 match m{
  Method::Ref=>t.fill_ref(r,k,0,o).unwrap(),
  Method::Columns=>t.fill_columns(r,k,0,o).unwrap(),
  Method::Rows=>t.fill_rows(r,k,0,o).unwrap(),
  Method::TileColumns=>t.fill_tile_columns(r,k,0,o).unwrap(),
  _=>unreachable!(),
 }
}
#[inline(never)]fn sample(t:&Terrain,r:&Registry,keys:&[Key],n:usize,m:Method)->(u64,u128){
 match m{
  Method::Ref|Method::Columns|Method::Rows|Method::TileColumns=>{
   let mut out=[0u16;CELLS];let c=cpu();let w=Instant::now();
   for _ in 0..n{for &k in keys{fill(t,r,black_box(k),&mut out,m);black_box(&out);}}
   (cpu()-c,w.elapsed().as_nanos())
  }
  Method::RowsEncode|Method::ColumnsEncode|Method::TileEncode=>{
   let mut out=[0u16;CELLS];let c=cpu();let w=Instant::now();
   for _ in 0..n{for &k in keys{let k=black_box(k);match m{Method::RowsEncode=>t.fill_rows(r,k,0,&mut out),Method::ColumnsEncode=>t.fill_columns(r,k,0,&mut out),Method::TileEncode=>t.fill_tile_columns(r,k,0,&mut out),_=>unreachable!()}.unwrap();let v=ColdSection::encode(r,r.fingerprint(),[k.x*16,0,k.z*16],&out).unwrap();black_box(v.bytes());}}
   (cpu()-c,w.elapsed().as_nanos())
  }
  Method::DirectEncode=>{
   // No caller dense buffer in this arm. Existing checked parse included.
   let c=cpu();let w=Instant::now();
   for _ in 0..n{for &k in keys{let v=t.encode_direct(r,black_box(k),0).unwrap();black_box(v.bytes());}}
   (cpu()-c,w.elapsed().as_nanos())
  }
 }
}
fn main(){
 let mut names=ORIGINAL.to_vec();names.push(UNSUPPORTED);let r=Registry::new(&names).unwrap();
 println!("case,comparison,pair,order,sections,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,palette3,palette4,palette5,min_encoded_bytes,max_encoded_bytes,a_dense_backing,b_dense_backing");
 for(case,seed,center) in [("near",41,Key{x:-2,z:-2}),("far",u32::MAX,Key{x:MAX_COORD-3,z:-MAX_COORD+1}),("mixed",0x5ab03,Key{x:-511,z:481})]{
  let t=Terrain::new(&r,seed).unwrap();
  let keys:Vec<_>=(center.x-1..=center.x+2).flat_map(|x|(center.z-1..=center.z+2).map(move|z|Key{x,z})).collect();
  let mut hist=[0usize;6];let mut min=usize::MAX;let mut max=0;
  let(mut a,mut b,mut c)=([0u16;CELLS],[0u16;CELLS],[0u16;CELLS]);
  for &k in &keys{
   t.fill_ref(&r,k,0,&mut a).unwrap();t.fill_columns(&r,k,0,&mut b).unwrap();t.fill_rows(&r,k,0,&mut c).unwrap();assert_eq!(a,b);assert_eq!(a,c);t.fill_tile_columns(&r,k,0,&mut c).unwrap();assert_eq!(a,c);
   let exact=ColdSection::encode(&r,r.fingerprint(),[k.x*16,0,k.z*16],&a).unwrap();let direct=t.encode_direct(&r,k,0).unwrap();assert_eq!(exact.bytes(),direct.bytes());hist[direct.palette_count()]+=1;
   min=min.min(direct.backing_bytes());max=max.max(direct.backing_bytes());
  }
  for(label,ma,mb,n,bb) in [
    ("tile_vs_columns",Method::Columns,Method::TileColumns,80,8192),
    ("tile_vs_ref",Method::Ref,Method::TileColumns,20,8192),
    ("direct_vs_columns_encode",Method::ColumnsEncode,Method::DirectEncode,30,0),
    ("direct_vs_tile_encode",Method::TileEncode,Method::DirectEncode,30,0),
  ]{
   let _=sample(&t,&r,&keys,n,ma);let _=sample(&t,&r,&keys,n,mb);
   for i in 0..18{
    let (a,b,o)=if i%2==0{(sample(&t,&r,&keys,n,ma),sample(&t,&r,&keys,n,mb),"AB")}else{let b=sample(&t,&r,&keys,n,mb);(sample(&t,&r,&keys,n,ma),b,"BA")};
    println!("{case},{label},{i},{o},{},{},{},{},{},{},{},{},{min},{max},8192,{bb}",n*keys.len(),a.0,b.0,a.1,b.1,hist[3],hist[4],hist[5]);
   }
  }
 }
}
