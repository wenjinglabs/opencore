//! Strict local typed settled-stage predictor. No ticking or game IO.
#![allow(dead_code)]
mod mixed;
use mixed::{Chest,ScanUnits,CachedUnits,Observation,Stack,Item,SLOTS};
use std::io::{self,Read,Write};
fn num(s:Option<&str>)->Result<u32,&'static str>{
    let s=s.ok_or("number")?;let n:u32=s.parse().map_err(|_|"number")?;if n.to_string()!=s{return Err("number")}Ok(n)
}
fn execute(input:&str)->Result<Vec<Observation>,&'static str>{
    if input.len()>65536||input.contains('\r'){return Err("input")}
    let mut ls=input.lines();if ls.next()!=Some("MIX1"){return Err("header")}
    let(mut a,mut b)=(Chest::<ScanUnits>::new(),Chest::<CachedUnits>::new());let mut out=vec![];
    for line in ls{
        if out.len()>=64{return Err("actions")}
        if line!="observe"{
            let mut fields=line.split('\t');if fields.next()!=Some("settled"){return Err("action")}
            let mut slots=[None;SLOTS];let mut prev=None;
            for field in fields{
                let mut it=field.split(',');let i=num(it.next())? as usize;
                if i>=SLOTS||prev.is_some_and(|p|p>=i){return Err("slot")}
                let item=Item::from_name(it.next().ok_or("item")?).ok_or("item")?;let n=num(it.next())?;
                if it.next().is_some(){return Err("fields")}
                slots[i]=Some(Stack::new(item,n).map_err(|_|"count")?);prev=Some(i);
            }
            a.set_slots(slots);b.set_slots(slots);
        }
        let o=a.observe();if o!=b.observe(){return Err("tally parity")}out.push(o);
    }
    if out.is_empty(){return Err("empty trace")}Ok(out)
}
fn emit(out:&mut impl Write,rows:Vec<Observation>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_three_plain_item_comparator_settled_subset\",\"tally_parity\":true,\"observations\":[")?;
    for (i,o) in rows.iter().enumerate(){
        if i!=0{write!(out,",")?;}
        write!(out,"{{\"item_count\":{},\"stack_count\":{},\"normalized_units\":{},\"comparator_output\":{},\"dust_power\":{},\"comparator_powered\":{},\"lamp_lit\":{},\"items\":[",o.item_count,o.stack_count,o.units,o.comparator_output,o.dust_power,o.comparator_powered,o.lamp_lit)?;
        let mut first=true;
        for (slot,v) in o.slots.iter().enumerate(){if let Some(s)=v{
            if !first{write!(out,",")?;}first=false;
            write!(out,"{{\"slot\":{slot},\"count\":{},\"id\":\"{}\"}}",s.count(),s.item().name())?;
        }}
        write!(out,"]}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn main(){
    let mut input=String::new();let r=io::stdin().take(65537).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok(o)=r else{eprintln!("invalid or unsupported mixed comparator trace");std::process::exit(1)};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),o).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_protocol(){
        for s in ["","MIX1\n","MIX1\nsettled\t00,minecraft:stone,1","MIX1\nsettled\t27,minecraft:stone,1",
            "MIX1\nsettled\t0,minecraft:dirt,1","MIX1\nsettled\t0,minecraft:egg,17","MIX1\nsettled\t0,minecraft:wooden_shovel,2",
            "MIX1\nsettled\t1,minecraft:stone,1\t0,minecraft:egg,1","MIX1\nsettled\t0,minecraft:stone,1\t0,minecraft:egg,1",
            "MIX1\nsettled\t0,minecraft:egg,0","MIX1\nsettled\t0,minecraft:egg,1,extra","MIX1\nstep\t1"]{assert!(execute(s).is_err())}
        let o=execute("MIX1\nobserve\nsettled\t0,minecraft:stone,64\t1,minecraft:egg,14\nsettled\t0,minecraft:stone,64\t1,minecraft:egg,15\nsettled").unwrap();
        assert_eq!(o.iter().map(|v|v.comparator_output).collect::<Vec<_>>(),[0,1,2,0]);assert_eq!(o[2].units,124);
    }
}
