// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code,unused_imports)] #[path="../section-world/world.rs"] mod world;
use world::*;
use std::{hint::black_box,time::Instant};
#[repr(C)] struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
fn id(v:u8)->StateId{StateId::from_byte(v).unwrap()}
const N:usize=256;
type Cells=[StateId;SECTION_CELLS];
struct RefSlot{origin:Origin,cells:Box<Cells>}
struct DenseReference{slots:Vec<RefSlot>}
/// Both arms perform one index lookup for a section; neighborhood uses six
/// additional lookups. The dense reference borrows its contiguous u8 array
/// directly and uses the same count kernel, never a per-cell world lookup.
trait Views {
    fn view(&self,o:Origin)->Option<SectionView<'_>>;
    fn neighborhood(&self,o:Origin)->Option<Neighborhood<'_>>;
    fn bytes(&self)->(usize,usize);
}
impl Views for DenseReference{
    #[inline] fn view(&self,o:Origin)->Option<SectionView<'_>>{
        self.slots.binary_search_by_key(&o,|s|s.origin).ok().map(|i|SectionView::Dense(self.slots[i].cells.as_ref()))
    }
    fn neighborhood(&self,o:Origin)->Option<Neighborhood<'_>>{
        let center=self.view(o)?;
        let neighbors=FACE_DIRS.map(|d|self.view([o[0]+d[0]*16,o[1]+d[1]*16,o[2]+d[2]*16]));
        Some(Neighborhood{origin:o,center,neighbors})
    }
    fn bytes(&self)->(usize,usize){(self.slots.len()*SECTION_CELLS,self.slots.capacity()*size_of::<RefSlot>())}
}
impl Views for SparseWorld{
    #[inline] fn view(&self,o:Origin)->Option<SectionView<'_>>{self.section_view(o).unwrap()}
    fn neighborhood(&self,o:Origin)->Option<Neighborhood<'_>>{self.section_neighborhood(o).unwrap()}
    fn bytes(&self)->(usize,usize){let m=self.memory();(m.payload_bytes,m.metadata_capacity_bytes)}
}
fn fixture(name:&str)->(Vec<Origin>,DenseReference,SparseWorld){
    let mut origins=Vec::new();let mut a=DenseReference{slots:Vec::with_capacity(N)};
    let mut b=SparseWorld::new(N).unwrap();
    let mut i=0usize;
    for x in -8i32..8{for z in -8i32..8{
        let o=[x*16,0,z*16];origins.push(o);
        let omitted=name=="mixed_holes"&&i%8==0;
        if !omitted{
            let base=if i%3==0{id((i%3)as u8)}else{id(3+(i%5)as u8)};
            let mut c=[base;SECTION_CELLS];
            if name=="all_dense"||(name=="mixed_holes"&&i%4==1){
                // Synthetic rolling surface with narrow openings, multiple
                // opaque IDs and three air variants. No imported assets.
                for y in 0..16{for z in 0..16{for x in 0..16{
                    let height=4+((x*3+z*2+i)%9);
                    let p=x+16*z+256*y;
                    c[p]=if y<height&&((x+z+y+i)%23!=0){id(3+((x+z+i)%14)as u8)}else{id(((x+z+i)%3)as u8)};
                }}}
            }
            let side=StateSection::new(o,c.to_vec()).unwrap().save();
            b.import_mcsr(&side).unwrap();a.slots.push(RefSlot{origin:o,cells:Box::new(c)});
        }
        i+=1;
    }}
    assert_eq!(i,N);
    // All resident cells and both face counts checked independently of timing.
    let mut x=[id(0);SECTION_CELLS];let mut y=x;
    for &o in &origins{
        let (v,w)=(a.view(o),b.view(o));assert_eq!(v.is_some(),w.is_some());
        if let (Some(v),Some(w))=(v,w){
            v.copy_to(&mut x);w.copy_to(&mut y);assert_eq!(x,y);
            assert_eq!(a.neighborhood(o).unwrap().exposure(),b.neighborhood(o).unwrap().exposure());
        }
    }
    (origins,a,b)
}
#[derive(Clone,Copy)]enum Kind{Copy,Visit,Exposure}
struct M{cpu:u64,wall:u128,digest:u64,bytes:usize,known:u64,unknown:u64,payload:usize,meta:usize}
#[inline(never)]fn run<S:Views>(s:&S,o:&[Origin],kind:Kind)->M{
    let mut digest=0u64;let mut out=[id(0);SECTION_CELLS];
    let mut known=0u64;let mut unknown=0u64;let mut bytes=0usize;
    let t=cpu();let wall=Instant::now();
    match kind{
        Kind::Copy=>{for _ in 0..32{for &key in black_box(o){
            if let Some(v)=s.view(key){v.copy_to(black_box(&mut out));black_box(&out);bytes+=SECTION_CELLS;
                digest=digest.wrapping_mul(16777619)^((out[0].byte()as u64)<<8|out[4095].byte()as u64);}
            else{digest=digest.wrapping_mul(16777619)^65535;}
        }}}
        Kind::Visit=>{for _ in 0..2{for &key in black_box(o){
            if let Some(v)=s.view(key){v.visit(|_,id|{digest=digest.wrapping_mul(16777619)^id.byte()as u64;});bytes+=SECTION_CELLS;}
            else{digest=digest.wrapping_mul(16777619)^65535;}
        }}}
        Kind::Exposure=>{for _ in 0..4{for &key in black_box(o){
            if let Some(n)=s.neighborhood(key){let e=n.exposure();known+=e.known_exposed as u64;unknown+=e.unknown_boundary as u64;
                digest=digest.wrapping_mul(16777619)^(e.known_exposed as u64)<<32^e.unknown_boundary as u64;}
            else{digest=digest.wrapping_mul(16777619)^u64::MAX;}
        }}}
    }
    let ns=cpu()-t;let wall=wall.elapsed().as_nanos();let(payload,meta)=s.bytes();
    M{cpu:ns,wall,digest,bytes,known,unknown,payload,meta}
}
fn check(a:&M,b:&M){assert_eq!((a.digest,a.bytes,a.known,a.unknown),(b.digest,b.bytes,b.known,b.unknown));}
fn main(){
    println!("fixture,case,round,order,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,a_payload,b_payload,a_metadata,b_metadata,logical_scan_bytes,known_exposure,unknown_boundary,digest");
    for name in ["all_uniform","mixed_holes","all_dense"]{
        let(o,a,b)=fixture(name);
        for(case,kind) in [("copy",Kind::Copy),("visit",Kind::Visit),("exposure",Kind::Exposure)]{
            let (aa,bb)=(run(&a,&o,kind),run(&b,&o,kind));check(&aa,&bb);
            for r in 0..18{
                let (aa,bb)=if r%2==0{(run(&a,&o,kind),run(&b,&o,kind))}
                    else{let bb=run(&b,&o,kind);let aa=run(&a,&o,kind);(aa,bb)};
                check(&aa,&bb);
                println!("{name},{case},{r},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    if r%2==0{"AB"}else{"BA"},aa.cpu,bb.cpu,aa.wall,bb.wall,aa.payload,bb.payload,
                    aa.meta,bb.meta,aa.bytes,aa.known,aa.unknown,aa.digest);
            }
        }
    }
}
