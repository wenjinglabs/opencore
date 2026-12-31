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
fn run_oracle()->usize{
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
    cases
}
#[repr(C)] struct Ts{sec:c_long,nsec:c_long}
unsafe extern "C" {fn clock_gettime(id:i32,t:*mut Ts)->i32;}
fn clock()->u64{let mut t=Ts{sec:0,nsec:0}; assert_eq!(unsafe{clock_gettime(3,&mut t)},0); t.sec as u64*1000000000+t.nsec as u64}

const MIXED:[u16;64]={
    let mut a=[0x1ff;64]; let mut i=0;
    while i<64{
        a[i]=if i%32==31{0x10}else if i%16==15{0xba}else if i%8==7{0x1f7}else if i%8==3{0x1bf}else{0x1ff};
        i+=1;
    }
    a
};
macro_rules! timed{($name:ident,$ty:path)=>{
    #[inline(never)] fn $name(h:&mut $ty,v:&[View<'_>;64],o:&mut [u32;4096],reps:usize)->u64 {
        let start=clock();
        for i in 0..reps { h.fill(black_box(&v[i%64]),(i%3) as i32,black_box(o));black_box(h.data()); }
        clock()-start
    }
}}
timed!(ta,before::Harness);timed!(tb,after::Harness);
fn hash_data(mut h:u64,d:(&[u32],&[u8]))->u64{
    for v in d.0{
        for b in v.to_le_bytes(){h=(h^u64::from(b)).wrapping_mul(0x100000001b3)}
    }
    for b in d.1 { h=(h^u64::from(*b)).wrapping_mul(0x100000001b3) }
    h
}
const UPSTREAM:&str="97dd36553a67cbd7af3038603464f7725b9efaa0";
const A_BLOB:&str="9c87aecdaed8b44b4f7e5f913294019a64f7a120";
const B_BLOB:&str="caeadad09079723b769e2595a7cfe124b92679ec";
fn report(profile:&str){
    let quick=profile=="quick";
    let reps=if quick {192}else{1024};
    let measured=if quick{6}else{12};
    let started=std::time::Instant::now();
    // Untimed exhaustive validation. A panic cannot yield a valid JSON report.
    let cases=run_oracle();
    let mut body=String::new();use std::fmt::Write;
    let mut first=true;
    for family in [4,0,3]{
        let g=make_grid(family);
        for (masks,name) in [([0x1ff;64],"all_loaded"),(MIXED,"mixed_75pct_full"),([0x10;64],"isolated"),([0x1f7;64],"one_west_missing")]{
            let views=std::array::from_fn(|i|view(&g,masks[i]));
            let(mut a,mut b)=(before::Harness::default(),after::Harness::default());
            let(mut o,mut p)=(Box::new([0;4096]),Box::new([0;4096]));
            a.fill(&views[0],0,&mut o); b.fill(&views[0],0,&mut p);
            // Validate all 64 schedule positions at all three heights independently
            // and hash the complete baseline/candidate data, never only the last timed fill.
            let(mut digest,mut b_digest)=(0xcbf29ce484222325,0xcbf29ce484222325);
            for (i, v) in views.iter().enumerate(){
                for sy in 0..3{
                    let(e,l)=oracle(&g,masks[i],family,sy);
                    a.fill(v,sy,&mut o);b.fill(v,sy,&mut p);
                    assert_eq!(a.data(),(e.as_slice(),l.as_slice()));
                    assert_eq!(b.data(),a.data());assert_eq!(o,p);
                    digest=hash_data(digest,a.data());b_digest=hash_data(b_digest,b.data());
                }
            }
            assert_eq!(digest,b_digest);
            if !first{body.push(',')}first=false;
            write!(body,"{{\"id\":\"f{family}_{name}\",\"oracle_ok\":true,\"output_digest_hex\":\"{digest:016x}\",\"padded_cells\":8000,\"section_fills\":{reps},\"samples\":[").unwrap();
            for k in 0..(measured+2){
                let(x,y)=if k%2==0 {
                    let x=ta(&mut a,&views,&mut o,reps); (x,tb(&mut b,&views,&mut p,reps))
                } else {
                    let y=tb(&mut b,&views,&mut p,reps); (ta(&mut a,&views,&mut o,reps),y)
                };
                assert_eq!(a.data(),b.data());assert_eq!(o,p);assert!(x>0&&y>0);
                if k>=2 {
                    if k>2{body.push(',')}
                    write!(body,"{{\"order\":\"{}\",\"a_ns\":{x},\"b_ns\":{y}}}",if k%2==0{"AB"}else{"BA"}).unwrap();
                }
            }
            body.push_str("]}");
        }
    }
    let elapsed=started.elapsed().as_millis();
    // Single JSON line. Derived metrics and CPU affinity/thermal assessment are done outside timing.
    println!("{{\"schema_version\":1,\"status\":\"ok\",\"kind\":\"standalone_padding_cpu\",\"target_arch\":\"{}\",\"target_os\":\"{}\",\"profile\":\"{profile}\",\"upstream\":\"{UPSTREAM}\",\"a_blob\":\"{A_BLOB}\",\"b_blob\":\"{B_BLOB}\",\"clock\":\"thread_cpu_ns\",\"oracle_cases\":{cases},\"oracle_cells_per_variant\":{},\"elapsed_wall_ms\":{elapsed},\"results\":[{body}]}}",std::env::consts::ARCH,std::env::consts::OS,cases*8000);
}
fn main(){
    let args:Vec<_>=std::env::args().skip(1).collect();
    match args.as_slice(){
        [flag] if flag=="--oracle"=>{let n=run_oracle();println!("oracle cases={n} cells/variant={} original/candidate exact",n*8000)},
        []=>report("quick"),
        [flag] if flag=="--quick"=>report("quick"),
        [flag] if flag=="--full"=>report("full"),
        [flag] if flag=="--help"=>println!("padding-bench [--quick|--full|--oracle]"),
        _=>{eprintln!("usage: padding-bench [--quick|--full|--oracle]");std::process::exit(2)}
    }
}
