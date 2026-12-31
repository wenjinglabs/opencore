//! Bounded local trajectory prediction for independently observed fixture.
#![allow(dead_code)]
#[path="../scheduled-ticks/queue.rs"]mod queue;
mod model;
use model::{FallingSand,Observation};use queue::{Sorted,Wheel};
use std::io::{self,Read,Write};
fn execute(input:&str)->Result<Vec<Observation>,&'static str>{
    if input.len()>4096||input.contains('\r'){return Err("protocol")}
    let mut lines=input.lines();let mut h=lines.next().ok_or("header")?.split('\t');
    if h.next()!=Some("FALL1"){return Err("header")}
    let s=h.next().ok_or("tick")?;let t=s.parse::<u64>().map_err(|_|"tick")?;
    if t.to_string()!=s||h.next().is_some(){return Err("header")}
    let mut a=FallingSand::new(Sorted::new(t,1).unwrap()).unwrap();let mut b=FallingSand::new(Wheel::new(t,1).unwrap()).unwrap();
    let mut out=vec![];
    for action in lines{
        if out.len()>=128{return Err("action_count")}
        let (x,y)=match action{"observe"=>(Ok(a.observe()),Ok(b.observe())),"remove_support"=>(a.remove_support(),b.remove_support()),
            "step"=>(a.step(),b.step()),_=>return Err("unknown_action")};
        if x!=y{return Err("queue_parity")}
        out.push(x.map_err(|_|"unsupported_transition")?);
    }
    if out.is_empty(){return Err("empty_trace")}
    Ok(out)
}
fn emit(out:&mut impl Write,rows:Vec<Observation>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_fitted_falling_sand_column\",\"queue_parity\":true,\"observations\":[")?;
    for (i,o) in rows.iter().enumerate(){
        if i!=0{write!(out,",")?;}
        write!(out,"{{\"game_time\":{},\"support_present\":{},\"original_sand\":{},\"landing_sand\":{},\"entity\":",o.game_time,o.support_present,o.original_sand,o.landing_sand)?;
        if let Some(e)=o.entity{write!(out,"{{\"position\":[{},{},{}],\"motion\":[{},{},{}]}}",e.position[0],e.position[1],e.position[2],e.motion[0],e.motion[1],e.motion[2])?;}
        else{write!(out,"null")?;}write!(out,"}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn main(){
    let mut input=String::new();let result=io::stdin().take(4097).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok(rows)=result else{eprintln!("invalid or unsupported falling sand trace");std::process::exit(1)};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),rows).is_err(){std::process::exit(1)}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_protocol(){
        for v in ["","FALL1\t0\n","FALL1\t01\nobserve","FALL1\t0\nstep","FALL1\t0\nremove_support\nremove_support","FALL1\t0\nstep 2"]{assert!(execute(v).is_err())}
        assert_eq!(execute("FALL1\t88\nobserve\nremove_support\nstep\nstep").unwrap().len(),4);
    }
}
