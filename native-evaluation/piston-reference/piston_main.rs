//! Bounded strict local predictor. No arbitrary block/NBT inputs.
mod piston;
use piston::{Piston,Observation,State,Progress,POSITIONS};
use std::io::{self,Read,Write};
fn execute(input:&str)->Result<Vec<Observation>,&'static str>{
    if input.len()>4096||input.contains('\r'){return Err("input")}
    let mut ls=input.lines();let mut h=ls.next().ok_or("header")?.split('\t');
    if h.next()!=Some("PIS1"){return Err("header")}
    let s=h.next().ok_or("tick")?;let time:u64=s.parse().map_err(|_|"tick")?;
    if time.to_string()!=s||h.next().is_some(){return Err("header")}
    let mut p=Piston::new(time);let mut out=vec![];
    for line in ls{
        if out.len()>=128{return Err("actions")}
        let o=match line{
            "observe"=>p.observe(),
            "power_on"|"power_off"=>p.power(line=="power_on").map_err(|_|"power")?,
            _=>{let s=line.strip_prefix("step\t").ok_or("action")?;let n:u16=s.parse().map_err(|_|"steps")?;
                if n.to_string()!=s{return Err("steps")}p.step(n).map_err(|_|"step")?}
        };
        out.push(o);
    }
    if out.is_empty(){return Err("empty trace")}Ok(out)
}
fn label(s:State)->&'static str{match s{State::Air=>"air",State::Stone=>"stone",State::Retracted=>"piston_retracted",State::Extended=>"piston_extended",State::Moving=>"moving",State::HeadFull=>"head_full"}}
fn moved_state(s:State)->&'static str{
    match s{
        State::Stone=>r#"{"id":"minecraft:stone","properties":{}}"#,
        State::HeadFull=>r#"{"id":"minecraft:piston_head","properties":{"facing":"east","short":"false","type":"normal"}}"#,
        State::Retracted=>r#"{"id":"minecraft:piston","properties":{"extended":"false","facing":"east"}}"#,
        _=>unreachable!("unsupported moved state"),
    }
}
fn emit(out:&mut impl Write,rows:Vec<Observation>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_ordinary_piston_one_stone_observed_subset\",\"observations\":[")?;
    for (i,o) in rows.iter().enumerate(){
        if i!=0{write!(out,",")?;}
        write!(out,"{{\"game_time\":{},\"source_on\":{},\"positions\":{{",o.time,o.powered)?;
        for (j,key) in ["base","front","target"].iter().enumerate(){
            if j!=0{write!(out,",")?}
            let c=o.cells[j];let [x,y,z]=POSITIONS[j];
            write!(out,"\"{key}\":{{\"position\":[{x},{y},{z}],\"state\":\"{}\",\"moving_be\":",label(c.state))?;
            if let Some(m)=c.moving{
                let p=match m.progress{Progress::Start=>"0.0",Progress::Half=>"0.5"};
                write!(out,"{{\"id\":\"minecraft:piston\",\"position\":[{x},{y},{z}],\"facing\":5,\"facing_tag\":\"byte\",\"extending\":{},\"source\":{},\"boolean_tag\":\"byte\",\"progress_decimal\":\"{p}\",\"progress_tag\":\"float\",\"progress\":{p},\"moved_state\":{}}}",m.extending,m.source,moved_state(m.moved))?;
            }else{write!(out,"null")?;}
            write!(out,"}}")?;
        }
        write!(out,"}}}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn main(){
    let mut input=String::new();let r=io::stdin().take(4097).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok(o)=r else{eprintln!("invalid or unsupported piston trace");std::process::exit(1)};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),o).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_protocol(){
        for s in ["","PIS1\t0\n","PIS1\t01\nobserve","PIS1\t0\npower_off","PIS1\t0\npower_on\npower_off","PIS1\t0\npower_on\nstep\t01","PIS1\t0\npower_on\nstep\t2\npower_off","PIS1\t0\nstep\t4097"]{assert!(execute(s).is_err())}
        let r=execute("PIS1\t89\nobserve\npower_on\nstep\t1\nstep\t4\npower_off\nstep\t1\nstep\t4").unwrap();assert_eq!(r[2].cells[2].moving.unwrap().moved,State::Stone);assert_eq!(r[6].cells[2].state,State::Stone);
    }
}
