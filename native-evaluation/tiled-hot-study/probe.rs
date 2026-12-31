//! Matched fixed-batch storage experiment; no actual engine/owner or I/O.
#![allow(dead_code)]
mod store;
#[path="../workload-shape/profile.rs"]mod profile;
use store::{Dense,Whole,Tiles,Registry,Code,Limits,Stamp,Memory,Stats,DENSE_BYTES};
use store::codec::{ColdSection,CELLS,DecodePath};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*h^(*h>>29)}
fn fold(h:u64,v:u64)->u64{(h^v).wrapping_mul(0x100000001B3)}
fn value(x:Option<u16>)->u64{x.map(u64::from).unwrap_or(65536)}
fn source(reg:&Registry,layout:profile::Layout)->Vec<ColdSection>{
    profile::generate(profile::Shape::RestartDominant,layout,0x487ec168196a).into_iter().enumerate().map(|(s,f)|{
        // Original synthetic extension IDs, no actual material/air or
        // correlated Minecraft voxel arrangement.
        let data=std::array::from_fn(|i|256+f.cells[i]);
        ColdSection::encode(reg,reg.fingerprint(),[(s as i32-100)*16,0,0],&data).unwrap()
    }).collect()
}
fn limits(n:usize,p:usize)->Limits{
    Limits{max_payload_bytes:n*DENSE_BYTES,max_metadata_bytes:2*1024*1024,max_pages:n*(CELLS/p),max_intern_entries:64.min(n*(CELLS/p))}
}
trait Store<'r>{
    fn get(&self,s:usize,i:usize)->Option<u16>;
    fn edit(&mut self,s:usize,i:usize,c:Code<'r>)->bool;
    fn stamp(&self,s:usize)->Stamp;
    fn copy_into(&self,s:usize,out:&mut[u16;CELLS]);
    fn memory(&self)->Memory;
    fn stats(&self)->Stats;
}
impl<'r> Store<'r> for Dense<'r>{
    #[inline]fn get(&self,s:usize,i:usize)->Option<u16>{self.get(s,i)}
    #[inline]fn edit(&mut self,s:usize,i:usize,c:Code<'r>)->bool{self.edit(s,i,c).unwrap()}
    fn stamp(&self,s:usize)->Stamp{self.stamp(s).unwrap()}fn copy_into(&self,s:usize,out:&mut[u16;CELLS]){self.copy_into(s,out).unwrap()}
    fn memory(&self)->Memory{self.memory()}fn stats(&self)->Stats{self.stats()}
}
impl<'r> Store<'r> for Whole<'r,true>{
    #[inline]fn get(&self,s:usize,i:usize)->Option<u16>{self.get(s,i)}
    #[inline]fn edit(&mut self,s:usize,i:usize,c:Code<'r>)->bool{self.edit(s,i,c).unwrap()}
    fn stamp(&self,s:usize)->Stamp{self.stamp(s).unwrap()}fn copy_into(&self,s:usize,out:&mut[u16;CELLS]){self.copy_into(s,out).unwrap()}
    fn memory(&self)->Memory{self.memory()}fn stats(&self)->Stats{self.stats()}
}
impl<'r,const P:usize,const N:usize> Store<'r> for Tiles<'r,P,N>{
    #[inline]fn get(&self,s:usize,i:usize)->Option<u16>{self.get(s,i)}
    #[inline]fn edit(&mut self,s:usize,i:usize,c:Code<'r>)->bool{self.edit(s,i,c).unwrap()}
    fn stamp(&self,s:usize)->Stamp{self.stamp(s).unwrap()}fn copy_into(&self,s:usize,out:&mut[u16;CELLS]){self.copy_into(s,out).unwrap()}
    fn memory(&self)->Memory{self.memory()}fn stats(&self)->Stats{self.stats()}
}
#[derive(Clone,Copy,Debug)]enum Op{Read{section:usize,index:usize},Edit{section:usize,index:usize,raw:u16}}
#[derive(Clone,Copy)]struct Case{label:&'static str,mode:u8}
fn trace(c:Case,src:&[ColdSection])->Vec<Op>{
    let uniform:Vec<_>=src.iter().enumerate().filter_map(|(i,s)|(s.width()==0).then_some(i)).collect();
    assert_eq!(uniform.len(),135);let n=src.len();let mut h=0xa8586f3fcb2157u64;let mut ops=Vec::new();
    match c.mode{
        0=>{},
        // Global arbitrary scalar reads: 5% unavailable section IDs.
        1=>for _ in 0..1_048_576{let a=rng(&mut h);let b=rng(&mut h);
            let section=if a%20==0{n+1}else{(a%n as u64)as usize};
            ops.push(Op::Read{section,index:(b%CELLS as u64)as usize});
        },
        // First differing edit in one tile of each initial uniform source.
        2=>for &section in &uniform{let i=(rng(&mut h)%CELLS as u64)as usize;ops.push(Op::Edit{section,index:i,raw:257});},
        // Sparse build/edit burst with interleaved global read pressure.
        3=>for &section in &uniform{
            let i=(rng(&mut h)%CELLS as u64)as usize;ops.push(Op::Edit{section,index:i,raw:257});
            for _ in 0..512{ops.push(Op::Read{section:(rng(&mut h)%n as u64)as usize,index:(rng(&mut h)%CELLS as u64)as usize})}
        },
        // Locality-heavy mixed: 192 grouped edit sites, 24 edits each,
        // 64 reads around same tile/neighborhood and periodic global reads.
        4=>for site in 0..192{
            let section=if site%3==0{(rng(&mut h)%n as u64)as usize}else{uniform[(rng(&mut h)%uniform.len()as u64)as usize]};
            let base=(rng(&mut h)%64)as usize*64;
            for _ in 0..24{
                let index=base+(rng(&mut h)%64)as usize;let raw=256+(rng(&mut h)%35)as u16;
                ops.push(Op::Edit{section,index,raw});
                for j in 0..64{let a=rng(&mut h);
                    let (section,index)=if j%4==0{((a%n as u64)as usize,(rng(&mut h)%CELLS as u64)as usize)}
                    else{(section,base+(a%64)as usize)};
                    ops.push(Op::Read{section,index});
                }
            }
        },
        // Broad edits with scattered queries, eventually dirties most
        // sections/pages: useful counterexample to memory sharing.
        5=>for _ in 0..16_384{
            ops.push(Op::Edit{section:(rng(&mut h)%n as u64)as usize,index:(rng(&mut h)%CELLS as u64)as usize,raw:256+(rng(&mut h)%35)as u16});
            for _ in 0..8{ops.push(Op::Read{section:(rng(&mut h)%n as u64)as usize,index:(rng(&mut h)%CELLS as u64)as usize})}
        },
        _=>unreachable!()
    }ops
}
struct Expected{cells:Vec<Box<[u16;CELLS]>>,stamps:Vec<Stamp>,digest:u64,reads:usize,misses:usize,changes:usize,noops:usize}
fn expected(reg:&Registry,src:&[ColdSection],ops:&[Op])->Expected{
    let mut cells=Vec::new();let mut stamps=Vec::new();
    for s in src{let mut a=Box::new([0;CELLS]);s.decode_into(reg,&mut a,DecodePath::Scalar).unwrap();cells.push(a);stamps.push(Stamp{origin:s.origin(),revision:0,dirty:false});}
    let(mut digest,mut reads,mut misses,mut changes,mut noops)=(0xCBF29CE484222325u64,0,0,0,0);
    for &op in ops{match op{
        Op::Read{section,index}=>{let v=cells.get(section).map(|a|a[index]);reads+=1;misses+=usize::from(v.is_none());digest=fold(digest,value(v));},
        Op::Edit{section,index,raw}=>{let changed=cells[section][index]!=raw;if changed{cells[section][index]=raw;stamps[section].revision+=1;stamps[section].dirty=true;changes+=1}else{noops+=1}digest=fold(digest,changed as u64);}
    }}Expected{cells,stamps,digest,reads,misses,changes,noops}
}
struct Run{wall:u128,cpu:u64,digest:u64,final_digest:u64,memory:Memory,stats:Stats}
fn timed<'r,S:Store<'r>>(make:impl FnOnce()->S,reg:&'r Registry,c:Case,ops:&[Op],expect:&Expected)->Run{
    let mut c0=cpu();let mut start=Instant::now();
    let mut w=make();
    let(mut digest,mut reads,mut misses)=(0xCBF29CE484222325u64,0,0);
    let codes:Vec<_>=(256..291).map(|raw|Code::new(reg,raw).unwrap()).collect();
    if c.mode!=0{
        // Equal first-read warm-up, no edit or mutation.
        for i in 0..expect.cells.len(){black_box(w.get(black_box(i),black_box(0)));}c0=cpu();start=Instant::now();
        for &op in ops{match black_box(op){
            Op::Read{section,index}=>{let v=black_box(w.get(section,index));reads+=1;misses+=usize::from(v.is_none());digest=fold(digest,value(v));},
            Op::Edit{section,index,raw}=>{let v=black_box(w.edit(section,index,codes[(raw-256)as usize]));digest=fold(digest,v as u64);}
        }}
    }
    let wall=start.elapsed().as_nanos();let cpu=cpu()-c0;let memory=w.memory();let stats=w.stats();
    assert_eq!((digest,reads,misses,stats.changes as usize,stats.noops as usize),(expect.digest,expect.reads,expect.misses,expect.changes,expect.noops));
    let mut final_digest=0xCBF29CE484222325u64;
    let mut out=[0u16;CELLS];for s in 0..expect.cells.len(){
        w.copy_into(s,&mut out);assert_eq!(&out,&*expect.cells[s]);assert_eq!(w.stamp(s),expect.stamps[s]);
        for &raw in &out{final_digest=fold(final_digest,u64::from(raw))}
        final_digest=fold(final_digest,w.stamp(s).revision);final_digest=fold(final_digest,w.stamp(s).dirty as u64);
    }
    Run{wall,cpu,digest,final_digest,memory,stats}
}
fn go(reg:&Registry,src:&[ColdSection],c:Case,ops:&[Op],e:&Expected,path:usize)->Run{
    let n=src.len();match path{
        0=>timed(||Dense::load(reg,src,limits(n,CELLS)).unwrap(),reg,c,ops,e),
        1=>timed(||Whole::<true>::load(reg,src,limits(n,CELLS)).unwrap(),reg,c,ops,e),
        2=>timed(||Tiles::<256,16>::load(reg,src,limits(n,256)).unwrap(),reg,c,ops,e),
        3=>timed(||Tiles::<1024,4>::load(reg,src,limits(n,1024)).unwrap(),reg,c,ops,e),
        4=>timed(||Tiles::<4096,1>::load(reg,src,limits(n,4096)).unwrap(),reg,c,ops,e),
        _=>unreachable!(),
    }
}
fn main(){
    let lines:Vec<_>=(0..35).map(|i|format!("native_demo:v_{i:02}")).collect();let refs:Vec<_>=lines.iter().map(String::as_str).collect();
    let reg=Registry::new(&refs).unwrap();
    let cases=[Case{label:"activate",mode:0},Case{label:"global_random",mode:1},Case{label:"first_edit",mode:2},Case{label:"sparse_mix",mode:3},
        Case{label:"local_mixed",mode:4},Case{label:"broad_mixed",mode:5}];
    let names=["dense","whole_uniform","tile256","tile1024","tile4096"];
    println!("layout,case,group,order,path,operations,reads,misses,changes,noops,wall_ns,cpu_ns,digest,final_digest,payload_bytes,metadata_bytes,peak_payload_bytes,pages,intern_entries,decode_scratch_bytes,copies,copied_bytes");
    for (layout_name,layout) in [("shuffled",profile::Layout::Shuffled),("run_grouped",profile::Layout::RunGrouped)]{
        let src=source(&reg,layout);
        for c in cases{
            let ops=trace(c,&src);let expected=expected(&reg,&src,&ops);
            // Ten balanced rotations+reverse rotations, each path twice
            // at each order position, all exact synthetic oracle.
            for group in 0..10{
                let base=group%5;
                let order:Vec<_>=(0..5).map(|i|if group<5{(base+i)%5}else{(base+5-i)%5}).collect();
                let label:String=order.iter().map(|&i|char::from(b'A'+i as u8)).collect();
                let mut runs=Vec::new();for path in order{runs.push((path,go(&reg,&src,c,&ops,&expected,path)))}
                assert!(runs.iter().all(|r|r.1.final_digest==runs[0].1.final_digest&&r.1.digest==runs[0].1.digest));
                let n=if c.mode==0{src.len()}else{ops.len()};
                for (p,r) in runs{
                    println!("{},{},{},{},{},{},{},{},{},{},{},{},{:016x},{:016x},{},{},{},{},{},{},{},{}",
                        layout_name,c.label,group,label,names[p],n,expected.reads,expected.misses,expected.changes,expected.noops,r.wall,r.cpu,r.digest,r.final_digest,
                        r.memory.payload_bytes,r.memory.metadata_bytes,r.memory.peak_payload_bytes,r.memory.pages,r.memory.intern_entries,r.memory.source_decode_scratch_bytes,r.stats.copies,r.stats.copied_bytes);
                }
            }
            eprintln!("completed {layout_name}/{}",c.label);
        }
    }
}
