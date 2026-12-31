//! Matched five-way host due scheduling experiment, original isolated model.
#![allow(dead_code)]
mod wheel;
use wheel::{DueWheel,Node,Error,Work,observer::Bank};
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
const N:usize=4096;const T:u64=4000;
#[derive(Clone,Copy,Debug)]struct Case{label:&'static str,mode:u8,start:u64}
const CASES:[Case;7]=[
    Case{label:"idle",mode:0,start:0},Case{label:"sparse",mode:1,start:0},Case{label:"rotating",mode:2,start:0},
    Case{label:"burst",mode:3,start:0},Case{label:"dense",mode:4,start:0},Case{label:"staggered",mode:5,start:0},
    Case{label:"max_boundary",mode:6,start:u64::MAX-T},
];
fn edits(c:Case,tick:u64)->(usize,usize){
    let count=match c.mode{0=>0,1=>1,2|6=>64,3=>if tick%64==0{N}else{0},4=>N,5=>N/4,_=>unreachable!()};
    ((tick as usize*113)%N,count)
}
trait Model{
    fn nodes(&self)->&[Node];fn edit(&mut self,i:usize,v:bool)->Result<bool,Error>;
    fn step(&mut self)->Result<Work,Error>;fn clock(&self)->u64;fn bytes(&self)->usize;fn invariant(&self)->bool;
}
impl<const A:bool,const B:bool> Model for Bank<A,B>{
    #[inline]fn nodes(&self)->&[Node]{self.nodes()}#[inline]fn edit(&mut self,i:usize,v:bool)->Result<bool,Error>{self.edit(i,v)}
    #[inline]fn step(&mut self)->Result<Work,Error>{self.step()}fn clock(&self)->u64{self.clock()}fn bytes(&self)->usize{self.bytes()}fn invariant(&self)->bool{self.invariant()}
}
impl<const F:bool> Model for DueWheel<F>{
    #[inline]fn nodes(&self)->&[Node]{self.nodes()}#[inline]fn edit(&mut self,i:usize,v:bool)->Result<bool,Error>{self.edit(i,v)}
    #[inline]fn step(&mut self)->Result<Work,Error>{self.step()}fn clock(&self)->u64{self.clock()}fn bytes(&self)->usize{self.bytes()}fn invariant(&self)->bool{self.invariant()}
}
fn fold(h:u64,x:u64)->u64{(h^x).wrapping_mul(0x100000001B3)}
fn digest(nodes:&[Node])->u64{
    let mut h=0xCBF29CE484222325u64;for n in nodes{
        h=fold(h,n.watched as u64);h=fold(h,n.powered as u64);
        h=fold(h,n.due.is_some()as u64);h=fold(h,n.due.unwrap_or(0))
    }h
}
#[derive(Debug,Default,Clone,Copy,PartialEq,Eq)]
struct Exact{edges:u64,edits:u64,errors:u64,nonempty:u64,digest:u64}
struct Run{cpu:u64,wall:u128,exact:Exact,visited:u64,backing:usize,inline:usize}
fn run<M:Model>(mut b:M,c:Case)->Run{
    let(mut x,mut visits)=(Exact::default(),0u64);let c0=cpu();let start=Instant::now();
    for tick in 0..T{
        let (first,count)=edits(c,tick);
        for j in 0..count{
            let i=(first+j)%N;let v=!b.nodes()[i].watched;
            match b.edit(i,v){
                Ok(changed)=>{assert!(changed);x.edits+=1;},
                Err(Error::TickOverflow) if c.mode==6=>x.errors+=1,
                x=>panic!("unexpected edit {x:?}"),
            }
        }
        let w=black_box(b.step().unwrap());x.edges+=u64::from(w.edges);visits+=u64::from(w.visited);x.nonempty+=u64::from(w.edges!=0);
    }
    let wall=start.elapsed().as_nanos();let cpu=cpu()-c0;
    assert_eq!(b.clock(),c.start+T);assert!(b.invariant());
    if c.mode==6{let n=digest(b.nodes());assert_eq!(b.step(),Err(Error::TickOverflow));assert_eq!(digest(b.nodes()),n)}
    x.digest=digest(b.nodes());Run{cpu,wall,exact:x,visited:visits,backing:b.bytes(),inline:size_of::<M>()}
}
fn go(c:Case,p:usize)->Run{match p{
    0=>run(Bank::<false,false>::new(N,c.start).unwrap(),c),
    1=>run(Bank::<true,false>::new(N,c.start).unwrap(),c),
    2=>run(Bank::<true,true>::new(N,c.start).unwrap(),c),
    3=>run(DueWheel::<false>::new(N,c.start).unwrap(),c),
    4=>run(DueWheel::<true>::new(N,c.start).unwrap(),c),
    _=>unreachable!(),
}}
fn verify(c:Case)->(Exact,u64){
    let mut a=Bank::<false,false>::new(N,c.start).unwrap();let mut b=Bank::<true,false>::new(N,c.start).unwrap();let mut d=Bank::<true,true>::new(N,c.start).unwrap();
    let mut w=DueWheel::<false>::new(N,c.start).unwrap();let mut f=DueWheel::<true>::new(N,c.start).unwrap();
    let mut aa=vec![u16::MAX;N];let mut bb=vec![u16::MAX;N];let mut expected=Vec::with_capacity(N);
    let(mut exact,mut order_digest)=(Exact::default(),0xCBF29CE484222325u64);
    for rel in 0..T{
        let (first,count)=edits(c,rel);
        for j in 0..count{
            let i=(first+j)%N;let v=!a.nodes()[i].watched;let x=a.edit(i,v);
            assert_eq!(x,b.edit(i,v));assert_eq!(x,d.edit(i,v));assert_eq!(x,w.edit(i,v));assert_eq!(x,f.edit(i,v));
            if x==Ok(true){exact.edits+=1}else{assert_eq!(x,Err(Error::TickOverflow));assert_eq!(c.mode,6);exact.errors+=1;}
        }
        let now=a.clock()+1;
        expected.clear();for(i,n)in a.nodes().iter().enumerate(){if n.due==Some(now){expected.push(i as u16);}}
        let x=a.step().unwrap();let y=b.step().unwrap();let z=d.step().unwrap();
        let u=w.step_ordered(&mut aa).unwrap();let v=f.step_ordered(&mut bb).unwrap();
        assert_eq!(x.edges,y.edges);assert_eq!(x.edges,z.edges);assert_eq!(x.edges,u.edges);assert_eq!(u,v);
        assert_eq!(&aa[..u.edges as usize],&expected);assert_eq!(&bb[..v.edges as usize],&expected);
        assert_eq!(a.nodes(),b.nodes());assert_eq!(a.nodes(),d.nodes());assert_eq!(a.nodes(),w.nodes());assert_eq!(a.nodes(),f.nodes());
        if rel%127==0{assert!(a.invariant()&&b.invariant()&&d.invariant()&&w.invariant()&&f.invariant())}
        // Exact due time and ascending node index per emitted edge.
        for &i in &expected{order_digest=fold(order_digest,now);order_digest=fold(order_digest,u64::from(i));order_digest=fold(order_digest,a.nodes()[i as usize].powered as u64)}
        exact.edges+=u64::from(x.edges);exact.nonempty+=u64::from(x.edges!=0);
    }
    exact.digest=digest(a.nodes());assert_eq!(a.clock(),c.start+T);(exact,order_digest)
}
fn main(){
    let names=["full","fixed_active","adaptive","due_bits","due_full_word"];
    println!("case,group,order,path,nodes,ticks,start_clock,edits,edit_overflows,edges,nonempty_edge_steps,visits,wall_ns,cpu_ns,backing_bytes,inline_bytes,final_digest,exact_order_digest");
    for c in CASES{
        let (expected,order_digest)=verify(c);
        // All variants warmed once, exact same final.
        for p in 0..5{assert_eq!(go(c,p).exact,expected)}
        for group in 0..10{
            let r=group%5;let order:Vec<_>=(0..5).map(|i|if group<5{(r+i)%5}else{(r+5-i)%5}).collect();
            let label:String=order.iter().map(|p|char::from(b'A'+*p as u8)).collect();
            for p in order{
                let x=go(c,p);assert_eq!(x.exact,expected);
                println!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:016x},{:016x}",
                    c.label,group,label,names[p],N,T,c.start,x.exact.edits,x.exact.errors,x.exact.edges,x.exact.nonempty,x.visited,x.wall,x.cpu,x.backing,x.inline,x.exact.digest,order_digest);
            }
        }eprintln!("completed {}",c.label);
    }
}
