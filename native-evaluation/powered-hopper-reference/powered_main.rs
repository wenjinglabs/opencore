//! Local fixed one-hopper power trace; no world or executable mod input.
#![allow(dead_code)]
#[path="../inventory-reference/inventory.rs"]mod inventory;
mod powered;
use inventory::{ItemId,Stack};use powered::{Powered,Observation};
use std::io::{self,Read,Write};
fn execute(input:&str)->Result<Vec<Observation>,&'static str>{
    if input.len()>4096||input.contains('\r'){return Err("input")}
    let mut ls=input.lines();let mut h=ls.next().ok_or("header")?.split('\t');
    if h.next()!=Some("PWR1"){return Err("header")}
    let s=h.next().ok_or("tick")?;let time:u64=s.parse().map_err(|_|"tick")?;
    if time.to_string()!=s||h.next().is_some(){return Err("header")}
    let mut a=Powered::<false>::new(time);let mut b=Powered::<true>::new(time);let mut out=vec![];
    for line in ls{
        if out.len()>=128{return Err("actions")}
        match line{
            "observe"=>{},
            "insert_four"=>{let x=a.insert_four();let y=b.insert_four();if x!=y||x.is_err(){return Err("insert")}},
            "power_on"|"power_off"=>{let p=line=="power_on";let x=a.set_powered(p);let y=b.set_powered(p);if x!=y||x.is_err(){return Err("power")}},
            _=>{let s=line.strip_prefix("step\t").ok_or("action")?;let n:u16=s.parse().map_err(|_|"steps")?;
                if n.to_string()!=s||!(1..=4096).contains(&n)||a.now().checked_add(u64::from(n)).is_none(){return Err("steps")}
                for _ in 0..n{a.tick().map_err(|_|"tick")?;b.tick().map_err(|_|"tick")?;
                    if a.observe()!=b.observe(){return Err("schedule parity")}}
            }
        }
        let o=a.observe();if o!=b.observe(){return Err("schedule parity")}out.push(o);
    }
    if out.is_empty(){return Err("empty trace")}Ok(out)
}
fn count(s:&[Option<Stack>])->u32{s.iter().flatten().map(|v|u32::from(v.count())).sum()}
fn items(out:&mut impl Write,s:&[Option<Stack>])->io::Result<()>{
    write!(out,"[")?;let mut first=true;
    for (i,v) in s.iter().enumerate(){if let Some(v)=v{
        assert_eq!(v.item(),ItemId::Stone);if !first{write!(out,",")?;}first=false;
        write!(out,"{{\"slot\":{i},\"id\":\"minecraft:stone\",\"count\":{}}}",v.count())?;
    }}
    write!(out,"]")
}
fn emit(out:&mut impl Write,rows:Vec<Observation>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_powered_hopper_observed_subset\",\"schedule_parity\":true,\"observations\":[")?;
    for (i,o) in rows.iter().enumerate(){
        if i!=0{write!(out,",")?;}
        write!(out,"{{\"game_time\":{},\"source_present\":{},\"hopper_enabled\":{},\"transfer_cooldown\":{},\"hopper_count\":{},\"chest_count\":{},\"hopper_items\":",o.time,o.powered,!o.powered,o.cooldown,count(&o.hopper),count(&o.chest))?;
        items(out,&o.hopper)?;write!(out,",\"chest_items\":")?;items(out,&o.chest)?;write!(out,"}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn main(){
    let mut input=String::new();let r=io::stdin().take(4097).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok(o)=r else{eprintln!("invalid or unsupported powered hopper trace");std::process::exit(1)};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),o).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_protocol(){
        for s in ["","PWR1\t0\n","PWR1\t01\nobserve","PWR1\t0\npower_on","PWR1\t0\nstep\t1","PWR1\t0\ninsert_four\ninsert_four","PWR1\t0\ninsert_four\nstep\t01","PWR1\t0\ninsert_four\npower_off","PWR1\t0\ninsert_four\npower_on\npower_on"]{assert!(execute(s).is_err())}
        let r=execute("PWR1\t91\nobserve\ninsert_four\nstep\t1\npower_on\nstep\t10\npower_off\nstep\t1\nstep\t16").unwrap();
        assert_eq!(r[4].cooldown,0);assert_eq!(count(&r[6].chest),2);assert_eq!(count(&r[7].chest),4);
    }
}
