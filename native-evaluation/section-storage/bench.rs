// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code)] #[path="storage.rs"] mod storage;
use storage::*;
use std::{hint::black_box,time::Instant};
#[repr(C)] struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.ns as u64}
fn rng(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
#[derive(Clone,Copy)] enum Kind{Copy,Get,Set,EditScan,Demote}
struct Work{case:&'static str,base:[StateId;CELLS],kind:Kind,positions:Vec<usize>,writes:Vec<(usize,StateId)>}
trait Store {
    fn from_cells(d:&[StateId;CELLS])->Self;
    fn get(&self,i:usize)->StateId;
    fn set(&mut self,i:usize,v:StateId)->bool;
    fn copy(&self,d:&mut [StateId;CELLS]);
    fn bytes(&self)->usize;
    fn peak(&self)->usize;
    fn transitions(&self)->u64{0}
    fn prepare(&mut self,_pin:bool){}
    fn cold(&mut self){}
}
impl Store for DenseBaseline{
    fn from_cells(d:&[StateId;CELLS])->Self{Self::from_cells(d)}
    #[inline] fn get(&self,i:usize)->StateId{self.get(i).unwrap()}
    #[inline] fn set(&mut self,i:usize,v:StateId)->bool{self.set(i,v)}
    #[inline] fn copy(&self,d:&mut [StateId;CELLS]){self.copy_into(d)}
    fn bytes(&self)->usize{self.resident_bytes()}
    fn peak(&self)->usize{self.resident_bytes()}
}
impl Store for Section{
    fn from_cells(d:&[StateId;CELLS])->Self{Self::from_cells(d)}
    #[inline] fn get(&self,i:usize)->StateId{self.get(i).unwrap()}
    #[inline] fn set(&mut self,i:usize,v:StateId)->bool{self.set(i,v)}
    #[inline] fn copy(&self,d:&mut [StateId;CELLS]){self.copy_into(d)}
    fn bytes(&self)->usize{self.resident_bytes()}
    fn peak(&self)->usize{self.promotion_peak_bytes()}
    fn transitions(&self)->u64{self.transitions()}
    fn prepare(&mut self,pin:bool){if pin{self.pin_hot_dense();}}
    fn cold(&mut self){self.compact_when_cold();}
}
struct Measured{cpu:u64,wall:u128,initial:usize,bytes:usize,peak:usize,trans:u64,digest:u64,final_cells:[StateId;CELLS],prepare_ns:u64}
#[inline(never)] fn run<S:Store>(w:&Work,pin:bool)->Measured{
    let mut s=S::from_cells(&w.base);let prep=cpu();s.prepare(pin);let prepare_ns=cpu()-prep;
    let initial=s.bytes();let mut out=[0;CELLS];let mut dig=0u64;
    let t=cpu();let wall=Instant::now();
    match w.kind{
        Kind::Copy=>{for _ in 0..1024{s.copy(black_box(&mut out));black_box(&out);}}
        Kind::Get=>{for &i in black_box(&w.positions){dig=dig.wrapping_mul(16777619)^s.get(i) as u64;}}
        Kind::Set=>{for &(i,v) in black_box(&w.writes){dig+=u64::from(s.set(i,v));}}
        Kind::EditScan=>{for &(i,v) in black_box(&w.writes){dig+=u64::from(s.set(i,v));s.copy(black_box(&mut out));black_box(&out);}}
        Kind::Demote=>{for &(i,v) in black_box(&w.writes){dig+=u64::from(s.set(i,v));}s.cold();}
    }
    let ns=cpu()-t;let wall=wall.elapsed().as_nanos();
    s.copy(&mut out);for &v in &out{dig=dig.wrapping_mul(16777619)^v as u64;}
    Measured{cpu:ns,wall,initial,bytes:s.bytes(),peak:s.peak(),trans:s.transitions(),digest:dig,final_cells:out,prepare_ns}
}
#[inline(never)] fn run_hot(w:&Work)->Measured{
    let mut s=Section::from_cells(&w.base);
    let prep=cpu();s.pin_hot_dense();let prepare_ns=cpu()-prep;
    let initial=s.resident_bytes();let mut out=[0;CELLS];let mut dig=0u64;
    let t=cpu();let wall=Instant::now();
    {
        let cells=s.dense_cells_mut().unwrap();
        let assign=|cells:&mut [StateId;CELLS],i:usize,v:StateId|{
            // For this isolated batch the direct array has no revision or
            // notification hooks; same-value stores are semantically a no-op.
            std::mem::replace(&mut cells[i],v)!=v
        };
        match w.kind{
            Kind::Copy=>{for _ in 0..1024{black_box(&mut out).copy_from_slice(cells);black_box(&out);}}
            Kind::Get=>{for &i in black_box(&w.positions){dig=dig.wrapping_mul(16777619)^cells[i] as u64;}}
            Kind::Set|Kind::Demote=>{for &(i,v) in black_box(&w.writes){dig+=u64::from(assign(cells,i,v));}}
            Kind::EditScan=>{for &(i,v) in black_box(&w.writes){dig+=u64::from(assign(cells,i,v));black_box(&mut out).copy_from_slice(cells);black_box(&out);}}
        }
    }
    if matches!(w.kind,Kind::Demote){s.compact_when_cold();}
    let ns=cpu()-t;let wall=wall.elapsed().as_nanos();s.copy_into(&mut out);
    for &v in &out{dig=dig.wrapping_mul(16777619)^v as u64;}
    Measured{cpu:ns,wall,initial,bytes:s.resident_bytes(),peak:s.promotion_peak_bytes(),
             trans:s.transitions(),digest:dig,final_cells:out,prepare_ns}
}
fn id(i:usize)->u32{0x80409127u32.wrapping_add(i as u32*973_913)}
fn workload(case:&'static str)->Work{
    let mut s=0x981bad3_u64;let mut base=[id(0);CELLS];let mut positions=Vec::new();let mut writes=Vec::new();
    let kind=match case{
        "uniform_copy"=>Kind::Copy,
        "sparse3_copy"|"sparse3_get"|"sparse3_edit_scan"=>{
            // Distribution from controlled real section summary only, synthetic IDs/layout.
            for i in 0..8{base[1024+16*i+2]=id(1);}base[1024+2*16+3]=id(2);
            match case{"sparse3_copy"=>Kind::Copy,"sparse3_get"=>Kind::Get,_=>Kind::EditScan}
        }
        "random16_set"|"random64_set"|"dense4096_get"=>{
            let n=if case=="random16_set"{16}else if case=="random64_set"{64}else{4096};
            for(i,v)in base.iter_mut().enumerate(){*v=id(i%n);}
            if n==4096{Kind::Get}else{Kind::Set}
        }
        "promotion_outburst"=>Kind::Set,
        "cold_recompact"=>{for(i,v)in base.iter_mut().enumerate(){*v=id(i);}Kind::Demote}
        _=>unreachable!()
    };
    match kind {
        Kind::Copy=>{},
        Kind::Get=>{positions=(0..262144).map(|_|rng(&mut s)as usize%CELLS).collect();}
        Kind::Set=>{
            if case=="promotion_outburst"{
                // Measure one real transition chain plus ordinary writes. 64 repeats
                // not required to infer promotion peak; this case is diagnostic.
                writes=(0..CELLS).map(|i|(i,id(i))).collect();
            }else{
                let n=if case=="random16_set"{16}else{64};
                writes=(0..65536).map(|_|(rng(&mut s)as usize%CELLS,id(rng(&mut s)as usize%n))).collect();
            }
        }
        Kind::EditScan=>{writes=(0..512).map(|_|(rng(&mut s)as usize%CELLS,id(rng(&mut s)as usize%3))).collect();}
        Kind::Demote=>{writes=(0..CELLS).map(|i|(i,id(0))).collect();}
    }
    Work{case,base,kind,positions,writes}
}
fn assert_same(a:&Measured,b:&Measured){assert_eq!(a.digest,b.digest);assert_eq!(a.final_cells,b.final_cells);}
fn main(){
    println!("case,round,order,a_cpu_ns,b_cpu_ns,c_cpu_ns,a_wall_ns,b_wall_ns,c_wall_ns,a_initial,b_initial,c_initial,a_final,b_final,c_final,a_peak,b_peak,c_peak,b_trans,c_trans,digest,c_prepare_cpu_ns");
    for case in ["uniform_copy","sparse3_copy","sparse3_get","sparse3_edit_scan","random16_set","random64_set","dense4096_get","promotion_outburst","cold_recompact"]{
        let w=workload(case);let _=w.case;
        let run=|id|match id{0=>run::<DenseBaseline>(&w,false),1=>run::<Section>(&w,false),2=>run_hot(&w),_=>unreachable!()};
        let a=run(0);let b=run(1);let c=run(2);assert_same(&a,&b);assert_same(&a,&c);
        let permutations=[[0,1,2],[1,2,0],[2,0,1],[2,1,0],[1,0,2],[0,2,1]];
        for i in 0..18{
            let order=permutations[i%6];let mut m=[None,None,None];for r in order{m[r]=Some(run(r));}
            let [Some(a),Some(b),Some(c)]=m else{unreachable!()};assert_same(&a,&b);assert_same(&a,&c);
            println!("{case},{i},{}{}{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            (b'A'+order[0] as u8)as char,(b'A'+order[1]as u8)as char,(b'A'+order[2]as u8)as char,
            a.cpu,b.cpu,c.cpu,a.wall,b.wall,c.wall,a.initial,b.initial,c.initial,a.bytes,b.bytes,c.bytes,
            a.peak,b.peak,c.peak,b.trans,c.trans,a.digest,c.prepare_ns);
        }
    }
}
