//! Settled projections only. No modeled game clock or transition timing.
#![allow(dead_code)]
#[path="../inventory-reference/inventory.rs"]mod inventory;
mod comparator;
use comparator::{Chest,ScanTotal,CachedTotal,Observation};
use inventory::ItemId;
use std::io::{self,Read,Write};
fn execute(input:&str)->Result<Vec<Observation>,&'static str>{
    if input.len()>4096||input.contains('\r'){return Err("input")}
    let mut ls=input.lines();if ls.next()!=Some("CMP1"){return Err("header")}
    let(mut a,mut b)=(Chest::<ScanTotal>::new(),Chest::<CachedTotal>::new());let mut out=vec![];
    for l in ls{
        if out.len()>=128{return Err("actions")}
        if l!="observe"{
            let s=l.strip_prefix("settled_total\t").ok_or("action")?;let n:u32=s.parse().map_err(|_|"total")?;
            if n.to_string()!=s{return Err("total")}let x=a.set_total(n);let y=b.set_total(n);
            if x!=y||x.is_err(){return Err("total")}
        }
        let o=a.observe();if o!=b.observe(){return Err("tally parity")}out.push(o);
    }
    if out.is_empty(){return Err("empty trace")}Ok(out)
}
fn emit(out:&mut impl Write,rows:Vec<Observation>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_homogeneous_stone_comparator_settled_subset\",\"tally_parity\":true,\"observations\":[")?;
    for (i,o) in rows.iter().enumerate(){
        if i!=0{write!(out,",")?;}
        write!(out,"{{\"stone_count\":{},\"comparator_output\":{},\"dust_power\":{},\"comparator_powered\":{},\"lamp_lit\":{},\"items\":[",o.total,o.comparator_output,o.dust_power,o.comparator_powered,o.lamp_lit)?;
        let mut first=true;
        for (slot,v) in o.slots.iter().enumerate(){if let Some(s)=v{
            assert_eq!(s.item(),ItemId::Stone);if !first{write!(out,",")?;}first=false;
            write!(out,"{{\"slot\":{slot},\"count\":{},\"id\":\"minecraft:stone\"}}",s.count())?;
        }}
        write!(out,"]}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn main(){
    let mut input=String::new();let r=io::stdin().take(4097).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok(o)=r else{eprintln!("invalid or unsupported settled comparator trace");std::process::exit(1)};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),o).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_protocol(){
        for s in ["","CMP1\n","CMP1\nsettled_total\t01","CMP1\nsettled_total\t1729","CMP1\nsettled_total\t-1","CMP1\nstep\t1","CMP1\nsettled_total\t1\textra"]{assert!(execute(s).is_err())}
        let o=execute("CMP1\nobserve\nsettled_total\t123\nsettled_total\t124\nsettled_total\t0").unwrap();
        assert_eq!(o.iter().map(|v|v.comparator_output).collect::<Vec<_>>(),[0,1,2,0]);
    }
}
