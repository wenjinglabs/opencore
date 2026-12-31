//! Strict local typed-inventory/cooldown trace predictor.
#![allow(dead_code)]
mod inventory;mod hopper;
use inventory::{Stack,Scan,Masked,ItemId};use hopper::{Hopper,Observation};
use std::io::{self,Read,Write};
fn execute(input:&str)->Result<Vec<Observation>,&'static str>{
    if input.len()>4096||input.contains('\r'){return Err("input")}
    let mut ls=input.lines();let mut h=ls.next().ok_or("header")?.split('\t');
    if h.next()!=Some("HOP1"){return Err("header")}
    let text=h.next().ok_or("tick")?;let t:u64=text.parse().map_err(|_|"tick")?;
    if t.to_string()!=text||h.next().is_some(){return Err("header")}
    let mut a=Hopper::<Scan>::new(t).unwrap();let mut b=Hopper::<Masked>::new(t).unwrap();let mut out=vec![];
    for line in ls{
        if out.len()>=128{return Err("actions")}
        let (x,y)=match line{"observe"=>(Ok(a.observe()),Ok(b.observe())),"insert_four"=>(a.insert_four(),b.insert_four()),
            "step"=>(a.step(),b.step()),_=>return Err("unknown action")};
        if x!=y{return Err("layout parity")}
        out.push(x.map_err(|_|"unsupported transition")?);
    }
    if out.is_empty(){return Err("empty trace")}Ok(out)
}
fn items(out:&mut impl Write,s:&[Option<Stack>])->io::Result<()>{
    write!(out,"[")?;let mut first=true;
    for (slot,v) in s.iter().copied().enumerate(){if let Some(v)=v{
        assert_eq!(v.item(),ItemId::Stone);
        if !first{write!(out,",")?;}first=false;
        write!(out,"{{\"slot\":{slot},\"id\":\"minecraft:stone\",\"count\":{}}}",v.count())?;
    }}
    write!(out,"]")
}
fn emit(out:&mut impl Write,rows:Vec<Observation>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_hopper_to_chest_observed_subset\",\"layout_parity\":true,\"observations\":[")?;
    for (i,o) in rows.iter().enumerate(){
        if i!=0{write!(out,",")?;}
        write!(out,"{{\"game_time\":{},\"transfer_cooldown\":{},\"hopper_count\":{},\"chest_count\":{},\"hopper_items\":",o.game_time,o.cooldown,o.hopper_count,o.chest_count)?;
        items(out,&o.hopper)?;write!(out,",\"chest_items\":")?;items(out,&o.chest)?;write!(out,"}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn main(){
    let mut input=String::new();let r=io::stdin().take(4097).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok(o)=r else{eprintln!("invalid or unsupported hopper trace");std::process::exit(1)};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),o).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_protocol(){
        for s in ["","HOP1\t0\n","HOP1\t01\nobserve","HOP1\t0\nstep","HOP1\t0\ninsert_four\ninsert_four","HOP1\t0\nstep 2"]{assert!(execute(s).is_err())}
        let rs=execute("HOP1\t90\nobserve\ninsert_four\nstep").unwrap();assert_eq!(rs[2].chest_count,1);assert_eq!(rs[2].cooldown,8);
    }
}
