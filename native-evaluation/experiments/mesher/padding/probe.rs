//! Stand-alone paired Padded::fill probe. No game data; data setup and verification untimed.
#![allow(dead_code)]
mod after; mod before; mod chunk; mod paletted; mod storage;
use chunk::{Chunk,Section,Light};
use paletted::{PalettedContainer,Strategy};
use std::{hint::black_box, sync::Arc, ffi::c_long};
type Grid=[[Chunk;3];3];
type View<'a>=[[Option<&'a Chunk>;3];3];
fn value(i:usize,key:usize,mode:usize)->u32{
    let v=(i*2591+i/16*173+key*31) as u32;
    match mode%4 { 0 => (key*197+23) as u32, 1 => (v%11)*91, 2 => (v%111)*17, _ => 0x10000+v%1021 }
}
fn illumination(i:usize,key:usize,mode:usize)->u8 {
    let v=(i*29+i/7+key*51) as u8;
    match mode%4 {0=>0xc3,1=>(v&0xf0)|7,2=>0xd0|(v&15),_=>v}
}
fn make_grid(family:usize)->Grid{
    std::array::from_fn(|z|std::array::from_fn(|x|{
        let c=z*3+x;
        let min_y=-64+if c==4 {0} else {(c%3) as i32*16-16};
        let sections=(0..3).map(|s|{
            let key=c*5+s; let m=if family==4{(s+2*c)%4}else{family};
            let vals:Box<[u32;4096]>=Box::new(std::array::from_fn(|i|value(i,key,m)));
            let blocks=PalettedContainer::from_values(Strategy::blocks(21),&vals[..]);
            let nibs=|hi:bool|Box::new(std::array::from_fn(|i|{
                let n=|j|{let v=illumination(j,key,m);if hi{v>>4}else{v&15}};
                n(2*i)|(n(2*i+1)<<4)
            }));
            let light=match m%4{0=>Light::Uniform(0xc3),1=>Light::Sky(nibs(true),7),2=>Light::Block(nibs(false),13),_=>Light::Full(Box::new(std::array::from_fn(|i|illumination(i,key,m))))};
            Arc::new(Section{blocks,light})
        }).collect();
        Chunk{min_y,sections}
    }))
}
fn view(g:&Grid,mask:u16)->View<'_>{std::array::from_fn(|z|std::array::from_fn(|x|(mask&(1<<(z*3+x))!=0).then_some(&g[z][x])))}
// Independent coordinate + raw data oracle. Does not use upstream chunk or palette reads.
fn oracle(g:&Grid, mask:u16, family:usize, sy:i32)->(Vec<u32>,Vec<u8>){
    let base=if mask&16!=0{g[1][1].min_y}else{-64}+16*sy;
    let(mut blocks,mut light)=(Vec::with_capacity(8000),Vec::with_capacity(8000));
    for y in -2..18 {for z in -2i32..18 {for x in -2i32..18 {
        let wx=base+y;
        let rz=(1+z.div_euclid(16)) as usize; let rx=(1+x.div_euclid(16)) as usize;
        let ci=rz*3+rx;
        let (c,lx,lz)=if mask&(1<<ci)!=0{(ci,x.rem_euclid(16),z.rem_euclid(16))}
            else if mask&16!=0{(4,x.clamp(0,15),z.clamp(0,15))}
            else{blocks.push(0);light.push(0xf0);continue};
        let col=&g[c/3][c%3];
        let sec=(wx-col.min_y).div_euclid(16);
        if sec<0 || sec>=3{blocks.push(0);light.push(if sec<0{0}else{0xf0});continue}
        let i=(wx.rem_euclid(16)*256+lz*16+lx) as usize;
        let m=if family==4{(sec as usize+2*c)%4}else{family};
        blocks.push(value(i,c*5+sec as usize,m)); light.push(illumination(i,c*5+sec as usize,m));
    }}}
    (blocks,light)
}
fn run_oracle(){
    let mut a=before::Harness::default(); let mut b=after::Harness::default();
    let mut aown=Box::new([0;4096]); let mut bown=Box::new([0;4096]); let mut cases=0;
    for family in 0..5{
        let g=make_grid(family);
        for mask in 0..512 {
            let v=view(&g,mask);
            for sy in [2,0,1] {
                let (e,l)=oracle(&g,mask,family,sy);
                a.fill(&v,sy,&mut aown); b.fill(&v,sy,&mut bown);
                for got in [a.data(),b.data()] {
                    assert!(e.as_slice()==got.0 && l.as_slice()==got.1,"mask={mask}, family={family}, sy={sy}");
                }
                assert_eq!(aown,bown); cases+=1;
            }
        }
    }
    println!("oracle cases={cases} cells/variant={} fields=block+light; original/candidate exact",cases*8000);
}
#[repr(C)] struct Ts{sec:c_long,nsec:c_long}
unsafe extern "C" {fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn clock()->u64{let mut t=Ts{sec:0,nsec:0}; assert_eq!(unsafe{clock_gettime(3,&mut t)},0); t.sec as u64*1000000000+t.nsec as u64}
#[cfg(not(long_samples))] const REPS:usize=96;
#[cfg(long_samples)] const REPS:usize=2048;
macro_rules! timed{($name:ident,$ty:path)=>{
    #[inline(never)] fn $name(h:&mut $ty,v:&View<'_>,o:&mut [u32;4096])->u64 {
        let start=clock();for i in 0..REPS { h.fill(black_box(v),(i%3) as i32,black_box(o));black_box(h.data()); } clock()-start
    }
}}
timed!(ta,before::Harness);timed!(tb,after::Harness);
fn bench(){
    println!("family,mask_hex,scene,sample,order,section_fills,a_cpu_ns,b_cpu_ns");
    for family in [4,0,3]{
        let g=make_grid(family);
        for (mask,name) in [(0x1ff,"all_loaded"),(0x010,"isolated"),(0x1f7,"one_west_missing"),(0x038,"north_south_missing"),(0x0ba,"four_corners_missing")]{
            let v=view(&g,mask);
            let(mut a,mut b)=(before::Harness::default(),after::Harness::default());
            let(mut o,mut p)=(Box::new([0;4096]),Box::new([0;4096]));
            a.fill(&v,0,&mut o); b.fill(&v,0,&mut p);
            for k in 0..14 {let (x,y)=if k%2==0{let x=ta(&mut a,&v,&mut o);(x,tb(&mut b,&v,&mut p))}else{let y=tb(&mut b,&v,&mut p);(ta(&mut a,&v,&mut o),y)};
                assert_eq!(a.data(),b.data());
                if k>=2{println!("{family},{mask:03x},{name},{},{},{REPS},{x},{y}",k-2,if k%2==0{"AB"}else{"BA"});}
            }
        }
    }
}
#[cfg(alloc_probe)] mod alloc_probe {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout,System};
    use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
    struct Count;
    static ALLOC:AtomicUsize=AtomicUsize::new(0); static GROW:AtomicUsize=AtomicUsize::new(0);
    #[global_allocator] static G:Count=Count;
    unsafe impl GlobalAlloc for Count {
        unsafe fn alloc(&self,l:Layout)->*mut u8{ALLOC.fetch_add(1,Relaxed);unsafe{System.alloc(l)}}
        unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{ALLOC.fetch_add(1,Relaxed);unsafe{System.alloc_zeroed(l)}}
        unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)}}
        unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{GROW.fetch_add(1,Relaxed);unsafe{System.realloc(p,l,n)}}
    }
    pub fn measure(){
        let g=make_grid(4);let(mut a,mut b)=(before::Harness::default(),after::Harness::default());let mut own=Box::new([0;4096]);
        let v=view(&g,0x1ff);a.fill(&v,1,&mut own);b.fill(&v,1,&mut own);
        macro_rules! check {($h:expr,$label:literal)=>{{
            let a0=ALLOC.load(Relaxed);let r0=GROW.load(Relaxed);
            for m in 0..512{for y in 0..3{$h.fill(black_box(&view(&g,m)),y,black_box(&mut own));black_box($h.data());}}
            let delta=(ALLOC.load(Relaxed)-a0,GROW.load(Relaxed)-r0);assert_eq!(delta,(0,0));
            println!(concat!($label,",warm_fills=1536,allocations={},reallocations={}"),delta.0,delta.1);
        }}}
        check!(a,"before");check!(b,"after");
    }
}
fn main(){match std::env::args().nth(1).as_deref(){Some("--bench")=>bench(),#[cfg(alloc_probe)] Some("--alloc")=>alloc_probe::measure(),_=>run_oracle()}}
