//! Actual residency owner A/B, synthetic anonymous workload shape only.
#![allow(dead_code)]
mod owner;
#[path="../workload-shape/profile.rs"]mod profile;
use owner::{dense,UniformOwner,Registry,Key,Request,Stamp,Entry,Limits,CellsView,CELLS,HOT_BYTES};
use owner::codec::{ColdSection,MAX_BYTES};
use std::{collections::BTreeMap,hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
fn k(x:i32,z:i32)->Key{Key{x,z}}
fn keys(c:Key,r:u8)->Vec<Key>{let r=i32::from(r);(c.x-r..=c.x+r).flat_map(|x|(c.z-r..=c.z+r).map(move|z|k(x,z))).collect()}
fn is_inside(c:Key,r:u8,key:Key)->bool{c.x.abs_diff(key.x)<=u32::from(r)&&c.z.abs_diff(key.z)<=u32::from(r)}
fn fold(h:u64,v:u64)->u64{(h^v).wrapping_mul(0x100000001B3)}
fn val(v:Option<u16>)->u64{v.map(u64::from).unwrap_or(65536)}
fn lim(r:u8)->Limits{let max=(2*usize::from(r)+1).pow(2)*2+1;Limits{max_owned_payloads:max,max_owned_payload_bytes:(max-1)*HOT_BYTES+MAX_BYTES}}
fn rng(x:&mut u64)->u64{*x=x.wrapping_mul(6364136223846793005).wrapping_add(1);*x^(*x>>29)}
fn source(reg:&Registry)->BTreeMap<Key,ColdSection>{
    let fixtures=profile::generate(profile::Shape::InitialBalanced,profile::Layout::Shuffled,0x4e91c887);
    let mut out=BTreeMap::new();let mut keys=(-9..9).flat_map(|x|(-6..6).map(move|z|k(x,z)));
    for fixture in fixtures{
        // Synthetic local indices mapped to original namespaced extensions,
        // no Minecraft IDs or inferred air/collision semantics.
        let data:Box<[u16;CELLS]>=Box::new(std::array::from_fn(|i|256+fixture.cells[i]));
        let key=keys.next().unwrap();
        let cold=ColdSection::encode(reg,reg.fingerprint(),[key.x*16,0,key.z*16],&data).unwrap();
        assert_eq!(cold.width()==0,fixture.cardinality==1);out.insert(key,cold);
    }
    assert_eq!(out.len(),216);assert_eq!(out.values().filter(|b|b.width()==0).count(),135);out
}
#[derive(Clone,Copy,Debug)]struct Mem{resident:usize,metadata:usize,peak:usize,reserved:usize,planned:usize,commit_meta:usize,dense:usize}
trait World{
    fn center(&self)->Option<Key>;
    fn prepare(&mut self,target:Key,r:u8,source:&BTreeMap<Key,ColdSection>)->Request;
    fn incoming(&self,req:Request)->Vec<Key>;
    fn stage(&mut self,req:Request,key:Key,b:&[u8]);
    fn commit(&mut self,req:Request);
    fn view(&self,key:Key)->Option<CellsView<'_>>;
    fn raw(&self,key:Key,i:usize)->Option<u16>;
    fn block(&self,x:i32,y:i32,z:i32)->Option<u16>;
    fn entry(&self,key:Key)->Option<Entry>;
    fn edit(&mut self,key:Key,i:usize,line:&str)->Stamp;
    fn memory(&self)->Mem;
}
impl World for dense::Owner<'_,false>{
    fn center(&self)->Option<Key>{self.center()}
    fn prepare(&mut self,target:Key,_:u8,_:&BTreeMap<Key,ColdSection>)->Request{self.begin_move(target,dense::Format::Mcc1).unwrap()}
    fn incoming(&self,req:Request)->Vec<Key>{self.incoming(req).unwrap().to_vec()}
    fn stage(&mut self,req:Request,key:Key,b:&[u8]){self.stage(req,key,b).unwrap()}
    fn commit(&mut self,req:Request){self.commit(req).unwrap()}
    #[inline]fn view(&self,k:Key)->Option<CellsView<'_>>{self.view_cells(k).map(CellsView::Dense)}
    #[inline]fn raw(&self,k:Key,i:usize)->Option<u16>{self.cell(k,i).unwrap()}
    #[inline]fn block(&self,x:i32,y:i32,z:i32)->Option<u16>{self.block_cell(x,y,z)}
    fn entry(&self,key:Key)->Option<Entry>{self.entry(key)}
    fn edit(&mut self,key:Key,i:usize,line:&str)->Stamp{self.edit_line(self.entry(key).unwrap().stamp,i,line).unwrap()}
    fn memory(&self)->Mem{let m=self.memory();Mem{resident:m.resident_payload_bytes,metadata:m.metadata_backing_bytes,peak:m.peak_retained_payload_bytes,reserved:m.peak_reserved_payload_bytes,planned:m.peak_reserved_payload_bytes,commit_meta:m.peak_commit_scratch_metadata_bytes,dense:m.resident_count}}
}
impl World for UniformOwner<'_,false>{
    fn center(&self)->Option<Key>{self.center()}
    fn prepare(&mut self,target:Key,r:u8,source:&BTreeMap<Key,ColdSection>)->Request{
        // Include exact source index/declaration computation in B timing.
        let old=self.center();let radius=i32::from(r);let mut count=0;
        // Exact source-declaration count without a temporary key vector.
        for x in target.x-radius..=target.x+radius{for z in target.z-radius..=target.z+radius{
            let key=k(x,z);count+=usize::from(!old.is_some_and(|c|is_inside(c,r,key))&&source[&key].width()!=0);
        }}
        self.begin_move(target,count).unwrap()
    }
    fn incoming(&self,req:Request)->Vec<Key>{self.incoming(req).unwrap().to_vec()}
    fn stage(&mut self,req:Request,key:Key,b:&[u8]){self.stage(req,key,b).unwrap()}
    fn commit(&mut self,req:Request){self.commit(req).unwrap()}
    #[inline]fn view(&self,k:Key)->Option<CellsView<'_>>{self.view_cells(k)}
    #[inline]fn raw(&self,k:Key,i:usize)->Option<u16>{self.cell(k,i).unwrap()}
    #[inline]fn block(&self,x:i32,y:i32,z:i32)->Option<u16>{self.block_cell(x,y,z)}
    fn entry(&self,key:Key)->Option<Entry>{self.entry(key)}
    fn edit(&mut self,key:Key,i:usize,line:&str)->Stamp{self.edit_line(self.entry(key).unwrap().stamp,i,line).unwrap()}
    fn memory(&self)->Mem{let m=self.memory();Mem{resident:m.resident_payload_bytes,metadata:m.metadata_backing_bytes,peak:m.peak_retained_payload_bytes,reserved:m.peak_reserved_payload_bytes,planned:m.peak_plan_reserved_bytes,commit_meta:m.peak_commit_scratch_metadata_bytes,dense:m.resident_dense_count}}
}
fn move_to<W:World>(w:&mut W,c:Key,r:u8,src:&BTreeMap<Key,ColdSection>)->usize{
    let req=w.prepare(c,r,src);let keys=w.incoming(req);let n=keys.len();
    for key in keys{w.stage(req,key,src[&key].bytes())}w.commit(req);n
}
#[derive(Clone,Copy)]struct Case{label:&'static str,r:u8,mode:u8}
fn center(c:Case,i:usize)->Key{match c.mode{
    0=>if i%2==0{k(-2,-1)}else{k(-1,-1)},
    1=>if i%2==0{k(-2,-1)}else{k(-1,0)},
    2=>if i%2==0{k(-6,-3)}else{k(5,2)},
    _=>k(0,-1),
}}
#[derive(Clone)]struct Group{key:Key,indices:[usize;64]}
struct Traces{groups:Vec<Group>,ray:Vec<[i32;3]>,random:Vec<(Key,usize)>,promote:Vec<Key>}
fn traces(c:Case,src:&BTreeMap<Key,ColdSection>)->Traces{
    let center=center(c,0);let all=keys(center,c.r);let mut h=0x7e149c22u64;
    let groups=(0..1024).map(|i|{
        let key=all[(rng(&mut h)%all.len()as u64)as usize];
        // Small 4x4x4 local neighborhoods (collision-like, not physics),
        // all points inside their known section.
        let x=(rng(&mut h)%13)as usize;let y=(rng(&mut h)%13)as usize;let z=(i%13)as usize;
        let indices=std::array::from_fn(|j|x+j%4+16*(z+(j/4)%4)+256*(y+j/16));Group{key,indices}
    }).collect();
    let ray=(0..65536).map(|i|{
        let step=i%32;let ray=i/32;
        [center.x*16-32+(ray%32)+step,(ray/32)%16,center.z*16-16+(ray*7)%32]
    }).collect();
    let width=16*(2*i32::from(c.r)+1);
    let random=(0..65536).map(|_|{
        let key=all[(rng(&mut h)%all.len()as u64)as usize];let i=(rng(&mut h)%CELLS as u64)as usize;
        let key=if rng(&mut h)%5==0{k(key.x+width*11,key.z)}else{key};(key,i)
    }).collect();
    let promote=all.into_iter().filter(|key|src[key].width()==0).collect();Traces{groups,ray,random,promote}
}
#[derive(Debug,PartialEq,Eq)]struct Exact{operations:u64,loads:u64,misses:u64,digest:u64,final_digest:u64,dirty:usize}
struct Run{wall:u128,cpu:u64,exact:Exact,memory:Mem}
fn final_check<W:World>(w:&W,reg:&Registry,c:Case,src:&BTreeMap<Key,ColdSection>,trace:&Traces)->(u64,usize){
    let mut sum=0xCBF29CE484222325u64;let mut dirty=0;
    for key in keys(w.center().unwrap(),c.r){
        let v=w.view(key).unwrap();let e=w.entry(key).unwrap();let mut got=[0;CELLS];v.copy_into(&mut got);
        let mut expected=[0;CELLS];src[&key].decode_into(reg,&mut expected,owner::codec::DecodePath::Adaptive).unwrap();
        if trace.promote.contains(&key)&&matches!(c.mode,7|8){expected[37]=if c.mode==7{257}else{258};}
        assert_eq!(got,expected);for x in got{sum=fold(sum,u64::from(x))}
        sum=fold(sum,e.stamp.generation);sum=fold(sum,e.stamp.revision);sum=fold(sum,e.dirty as u64);sum=fold(sum,e.pinned as u64);
        dirty+=usize::from(e.dirty);
    }(sum,dirty)
}
const REPS:usize=32;
fn run<W:World>(mut w:W,reg:&Registry,c:Case,src:&BTreeMap<Key,ColdSection>,trace:&Traces)->Run{
    move_to(&mut w,center(c,0),c.r,src);
    let mut digest=0xCBF29CE484222325u64;let(mut operations,mut loads,mut misses)=(0,0,0);
    if c.mode==8{
        // Setup all chosen uniform sections as dense on both paths, outside
        // timed repeated-edit workload. No automatic compaction.
        for &key in &trace.promote{w.edit(key,37,"native_demo:v_01");}
    }
    let c0=cpu();let t=Instant::now();
    match c.mode{
        0..=2=>{for i in 1..=120{
            loads+=move_to(&mut w,center(c,i),c.r,src)as u64;operations+=1;
            // Same cheap observed read after every actual commit.
            digest=fold(digest,val(w.raw(center(c,i),17)));
        }},
        3=>{ // Whole-section exact raw arithmetic sum; uniform shortcut.
            let ks=keys(center(c,0),c.r);for _ in 0..160{
                for &key in &ks{
                    let n=match black_box(w.view(black_box(key)).unwrap()){
                        CellsView::Uniform(raw)=>u64::from(raw)*CELLS as u64,
                        CellsView::Dense(data)=>data.iter().map(|&x|u64::from(x)).sum()
                    };digest=fold(digest,black_box(n));operations+=1;
                }
            }
        },
        4=>{for _ in 0..REPS{for g in &trace.groups{for &i in &g.indices{
            let v=black_box(w.raw(black_box(g.key),black_box(i)));digest=fold(digest,val(v));operations+=1;
        }}}},
        5=>{for _ in 0..REPS{for xyz in &trace.ray{
            let [x,y,z]=black_box(*xyz);let v=black_box(w.block(x,y,z));digest=fold(digest,val(v));misses+=u64::from(v.is_none());operations+=1;
        }}},
        6=>{for _ in 0..REPS{for &(key,i)in &trace.random{
            let v=black_box(w.raw(black_box(key),black_box(i)));digest=fold(digest,val(v));misses+=u64::from(v.is_none());operations+=1;
        }}},
        7=>{for &key in &trace.promote{
            let s=w.edit(black_box(key),37,"native_demo:v_01");digest=fold(digest,s.revision);operations+=1;
        }},
        8=>{for i in 0..160{for &key in &trace.promote{
            let line=if i%2==0{"native_demo:v_02"}else{"native_demo:v_01"};
            let s=w.edit(black_box(key),37,line);digest=fold(digest,s.revision);operations+=1;
        }}
            // Last iteration must be original promoted v_01. One final
            // v_02 write ensures exact final oracle below, counted.
            for &key in &trace.promote{let s=w.edit(key,37,"native_demo:v_02");digest=fold(digest,s.revision);operations+=1;}
        },
        9=>{ // Borrow section once for local query batch.
            for _ in 0..REPS{for g in &trace.groups{
                match black_box(w.view(black_box(g.key)).unwrap()){
                    CellsView::Uniform(raw)=>for &i in &g.indices{black_box(i);digest=fold(digest,u64::from(black_box(raw)));operations+=1;},
                    CellsView::Dense(data)=>for &i in &g.indices{digest=fold(digest,u64::from(black_box(data[black_box(i)])));operations+=1;},
                }
            }}
        },
        _=>unreachable!(),
    }
    let wall=t.elapsed().as_nanos();let time=cpu()-c0;let memory=w.memory();
    let(final_digest,dirty)=final_check(&w,reg,c,src,trace);
    Run{wall,cpu:time,exact:Exact{operations,loads,misses,digest,final_digest,dirty},memory}
}
fn main(){
    let lines:Vec<_>=(0..35).map(|i|format!("native_demo:v_{i:02}")).collect();let refs:Vec<_>=lines.iter().map(String::as_str).collect();
    let reg=Registry::new(&refs).unwrap();let source=source(&reg);
    let cases=[Case{label:"step_r2",r:2,mode:0},Case{label:"diagonal_r3",r:3,mode:1},Case{label:"teleport_r2",r:2,mode:2},
        Case{label:"whole_section_r5",r:5,mode:3},Case{label:"local_direct_r5",r:5,mode:4},Case{label:"ray_direct_r5",r:5,mode:5},
        Case{label:"random_mixed_r5",r:5,mode:6},Case{label:"promotion_burst_r5",r:5,mode:7},Case{label:"dense_edit_burst_r5",r:5,mode:8},Case{label:"local_borrow_r5",r:5,mode:9}];
    println!("case,pair,order,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,operations,loads,misses,digest,final_digest,dirty,a_resident,b_resident,a_meta,b_meta,a_peak,b_peak,a_reserved,b_reserved,a_plan,b_plan,a_commit_meta,b_commit_meta,a_dense,b_dense");
    for c in cases{
        let ts=traces(c,&source);for pair in 0..12{
            let a=||run(dense::Owner::<false>::new(&reg,c.r,0,lim(c.r)).unwrap(),&reg,c,&source,&ts);
            let b=||run(UniformOwner::<false>::new(&reg,c.r,0,lim(c.r)).unwrap(),&reg,c,&source,&ts);
            let(a,b)=if pair%2==0{(a(),b())}else{let b=b();(a(),b)};
            assert_eq!(a.exact,b.exact);
            println!("{},{},{},{},{},{},{},{},{},{},{:016x},{:016x},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                c.label,pair,if pair%2==0{"AB"}else{"BA"},a.wall,b.wall,a.cpu,b.cpu,
                a.exact.operations,a.exact.loads,a.exact.misses,a.exact.digest,a.exact.final_digest,a.exact.dirty,
                a.memory.resident,b.memory.resident,a.memory.metadata,b.memory.metadata,a.memory.peak,b.memory.peak,
                a.memory.reserved,b.memory.reserved,a.memory.planned,b.memory.planned,a.memory.commit_meta,b.memory.commit_meta,
                a.memory.dense,b.memory.dense);
        }eprintln!("completed {}",c.label);
    }
}
