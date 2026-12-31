//! Small strict input protocol, emits model observations for wrapper comparison.
#![allow(dead_code)]
#[path="../scheduled-ticks/queue.rs"]mod queue;
mod model;
use queue::{Sorted,Wheel};
use model::{Lamp,Observation};
use std::io::{self,Read,Write};
fn execute(input:&str)->Result<Vec<Observation>,&'static str>{
    if input.len()>4096||input.contains('\r'){return Err("protocol")}
    let mut lines=input.lines();let header=lines.next().ok_or("header")?;
    let mut f=header.split('\t');if f.next()!=Some("LAMP1"){return Err("header")}
    let v=f.next().ok_or("header")?;let t:u64=v.parse().map_err(|_|"tick")?;
    if t.to_string()!=v||f.next().is_some(){return Err("header")}
    let mut a=Lamp::new(Sorted::new(t,1).unwrap(),true).unwrap();
    let mut b=Lamp::new(Wheel::new(t,1).unwrap(),true).unwrap();
    let mut out=vec![];
    for line in lines{
        if out.len()>=128{return Err("too_many_actions")}
        let (x,y)=match line{
            "observe"=>(Ok(a.observe()),Ok(b.observe())),
            "source_off"=>(a.set_source(false),b.set_source(false)),
            "source_on"=>(a.set_source(true),b.set_source(true)),
            "step"=>(a.step(),b.step()),_=>return Err("unknown_action"),
        };
        if x!=y{return Err("queue_parity")}
        out.push(x.map_err(|_|"unsupported_transition")?);
    }
    if out.is_empty(){return Err("empty_trace")}
    Ok(out)
}
fn main(){
    let mut input=String::new();
    let result=io::stdin().take(4097).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok(rows)=result else{eprintln!("invalid or unsupported lamp trace");std::process::exit(1)};
    let mut out=io::BufWriter::new(io::stdout().lock());
    let r=(||{
        writeln!(out,"{{\"schema_version\":1,\"scope\":\"direct_lamp_validated_subset\",\"queue_parity\":true,\"observations\":[")?;
        for (i,o) in rows.iter().enumerate(){
            if i!=0{write!(out,",")?;}
            write!(out,"{{\"game_time\":{},\"source_on\":{},\"lamp_lit\":{}}}",o.game_time,o.source_on,o.lamp_lit)?;
        }
        writeln!(out,"]}}")?;out.flush()
    })();
    if r.is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_input(){
        for v in ["","LAMP1\t0\n","LAMP1\t01\nobserve","LAMP1\t0\nstep 2","LAMP1\t0\nsource_off\nsource_on\nsource_off"]{assert!(execute(v).is_err())}
        let r=execute("LAMP1\t9\nobserve\nsource_off\nstep\nstep\nstep\nstep").unwrap();
        assert!(r[4].lamp_lit);assert!(!r[5].lamp_lit);assert_eq!(r[5].game_time,13);
    }
}
