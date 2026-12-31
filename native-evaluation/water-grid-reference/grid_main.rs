//! Strict local bounded ASCII wall mask and source/wall edits.
#![allow(dead_code)]
mod grid;
use grid::{Grid,WALL,DRY};
use std::io::{self,Read,Write};
fn num(s:Option<&str>)->Result<u16,&'static str>{let s=s.ok_or("number")?;let n:u16=s.parse().map_err(|_|"number")?;if n.to_string()!=s{return Err("number")}Ok(n)}
fn execute(input:&str)->Result<(u16,u16,Vec<String>),&'static str>{
    if input.len()>131072||input.contains('\r'){return Err("input")}
    let mut ls=input.lines();let mut h=ls.next().ok_or("header")?.split('\t');
    if h.next()!=Some("WGRID1"){return Err("header")}
    let w=num(h.next())?;let z=num(h.next())?;
    if h.next().is_some()||!(1..=256).contains(&w)||!(1..=256).contains(&z){return Err("dimensions")}
    let mut walls=Vec::with_capacity(usize::from(w)*usize::from(z));
    for _ in 0..z{
        let l=ls.next().ok_or("rows")?;if l.len()!=usize::from(w){return Err("rows")}
        for ch in l.bytes(){walls.push(match ch{b'#'=>true,b'.'=>false,_=>return Err("mask")});}
    }
    let mut a=Grid::<false>::new(w,z,&walls).map_err(|_|"grid")?;let mut b=Grid::<true>::new(w,z,&walls).map_err(|_|"grid")?;let mut out=vec![];
    for l in ls{
        // 64 states × 65536 cells = <=4 MiB output.
        if out.len()>=64{return Err("actions")}
        if l!="observe"{
            let mut s=l.split('\t');let kind=s.next().ok_or("action")?;
            let (r,q)=match kind{
                "remove_source"=>(a.set_source(None),b.set_source(None)),
                "source"|"open"|"close"=>{
                    let x=num(s.next())?;let z=num(s.next())?;
                    match kind{"source"=>(a.set_source(Some((x,z))),b.set_source(Some((x,z)))),_=>{
                        let wall=kind=="close";(a.set_wall(x,z,wall),b.set_wall(x,z,wall))
                    }}
                },
                _=>return Err("action"),
            };
            if s.next().is_some()||r.is_err()||q.is_err(){return Err("action")}
        }
        if a.cells()!=b.cells()||a.source()!=b.source(){return Err("layout parity")}
        out.push(a.cells().iter().map(|&c|match c{WALL=>'#',DRY=>'.',0..=7=>char::from(b'0'+c),_=>unreachable!()}).collect());
    }
    if out.is_empty(){return Err("empty trace")}Ok((w,z,out))
}
fn emit(out:&mut impl Write,w:u16,z:u16,rows:Vec<String>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"single_source_flat_bounded_water_grid\",\"full_sparse_parity\":true,\"width\":{w},\"height\":{z},\"observations\":[")?;
    // ASCII alphabet is exactly # . 0..7, no escaping needed.
    for (i,s) in rows.iter().enumerate(){if i!=0{write!(out,",")?;}write!(out,"\"{s}\"")?;}
    writeln!(out,"]}}")?;out.flush()
}
fn main(){
    let mut input=String::new();let r=io::stdin().take(131073).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok((w,z,o))=r else{eprintln!("invalid or unsupported water grid");std::process::exit(1)};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),w,z,o).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn protocol(){
        for s in ["","WGRID1\t0\t1\nobserve","WGRID1\t01\t1\n.\nobserve","WGRID1\t1\t1\n#\nsource\t0\t0","WGRID1\t1\t1\n.\nsource\t0\t0\nclose\t0\t0","WGRID1\t1\t1\na\nobserve","WGRID1\t1\t1\n.\nremove_source\t0"]{assert!(execute(s).is_err())}
        let(_,_,r)=execute("WGRID1\t3\t2\n.#.\n...\nsource\t0\t0\nopen\t1\t0\nremove_source").unwrap();
        assert_eq!(r,vec!["0#4123","012123","......"]);
    }
}
