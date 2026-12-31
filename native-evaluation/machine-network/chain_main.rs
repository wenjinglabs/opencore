//! Fixed fixture trace adapter; no arbitrary world/topology import.
#![allow(dead_code)]
#[path="../inventory-reference/inventory.rs"]mod inventory;
mod network;
use inventory::{ItemId,Stack};
use network::{Network,FullScan,ActiveSet,Schedule,Destination,HopperState};
use std::io::{self,Read,Write};
#[derive(Clone,Debug,PartialEq,Eq)]struct Observation{time:u64,a:HopperState,b:HopperState,chest:[Option<Stack>;27]}
fn observe<S:Schedule>(n:&Network<S>)->Observation{Observation{time:n.now(),a:n.hopper(0).unwrap(),b:n.hopper(1).unwrap(),chest:n.chest(0).unwrap()}}
fn execute(input:&str)->Result<Vec<Observation>,&'static str>{
    if input.len()>4096||input.contains('\r'){return Err("input")}
    let mut ls=input.lines();let mut h=ls.next().ok_or("header")?.split('\t');
    if h.next()!=Some("CHAIN1"){return Err("header")}
    let text=h.next().ok_or("tick")?;let time:u64=text.parse().map_err(|_|"tick")?;
    if time.to_string()!=text||h.next().is_some(){return Err("header")}
    let d=[Destination::Hopper(1),Destination::Chest(0)];
    let mut scan=Network::<FullScan>::new(time,&d,1).unwrap();let mut active=Network::<ActiveSet>::new(time,&d,1).unwrap();
    let mut inserted=false;let mut out=vec![];
    for ln in ls{
        if out.len()>=128{return Err("actions")}
        match ln{
            "observe"=>{},
            "insert_four"=>{if inserted{return Err("duplicate insertion")}scan.insert_hopper(0,ItemId::Stone,4).map_err(|_|"insert")?;active.insert_hopper(0,ItemId::Stone,4).map_err(|_|"insert")?;inserted=true;},
            _=>{if !inserted{return Err("before insertion")}let s=ln.strip_prefix("step\t").ok_or("action")?;let n:u16=s.parse().map_err(|_|"batch")?;
                if n.to_string()!=s||!(1..=4096).contains(&n)||scan.now().checked_add(u64::from(n)).is_none(){return Err("batch")}
                for _ in 0..n{let a=scan.tick().map_err(|_|"tick")?;let b=active.tick().map_err(|_|"tick")?;
                    if a.transferred!=b.transferred||observe(&scan)!=observe(&active){return Err("layout parity")}}
            }
        }
        let a=observe(&scan);if a!=observe(&active)||scan.total(ItemId::Stone)!=if inserted{4}else{0}{return Err("parity/conservation")}
        out.push(a);
    }
    if out.is_empty(){return Err("empty trace")}Ok(out)
}
fn count(slots:&[Option<Stack>])->u32{slots.iter().flatten().map(|s|u32::from(s.count())).sum()}
fn items(out:&mut impl Write,slots:&[Option<Stack>])->io::Result<()>{
    write!(out,"[")?;let mut first=true;
    for (i,it) in slots.iter().enumerate(){if let Some(s)=it{
        assert_eq!(s.item(),ItemId::Stone);
        if !first{write!(out,",")?}first=false;write!(out,"{{\"slot\":{},\"id\":\"minecraft:stone\",\"count\":{}}}",i,s.count())?;
    }}
    write!(out,"]")
}
fn emit(out:&mut impl Write,rows:Vec<Observation>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_two_hopper_chain_observed_subset\",\"schedule_parity\":true,\"observations\":[")?;
    for (i,o) in rows.iter().enumerate(){
        if i!=0{write!(out,",")?;}
        write!(out,"{{\"game_time\":{},\"a_count\":{},\"b_count\":{},\"chest_count\":{},\"a_cooldown\":{},\"b_cooldown\":{},\"a_items\":",o.time,count(&o.a.slots),count(&o.b.slots),count(&o.chest),o.a.cooldown,o.b.cooldown)?;
        items(out,&o.a.slots)?;write!(out,",\"b_items\":")?;items(out,&o.b.slots)?;write!(out,",\"chest_items\":")?;items(out,&o.chest)?;write!(out,"}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn main(){
    let mut input=String::new();let r=io::stdin().take(4097).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok(o)=r else{eprintln!("invalid or unsupported machine chain trace");std::process::exit(1)};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),o).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_protocol(){
        for s in ["","CHAIN1\t0\n","CHAIN1\t01\nobserve","CHAIN1\t0\nstep\t1","CHAIN1\t0\ninsert_four\ninsert_four","CHAIN1\t0\nstep 2","CHAIN1\t0\ninsert_four\nstep\t01","CHAIN1\t0\ninsert_four\nstep\t4097"]{assert!(execute(s).is_err())}
        let rs=execute("CHAIN1\t90\nobserve\ninsert_four\nstep\t1\nstep\t7\nstep\t24").unwrap();
        assert_eq!(rs[2].b.cooldown,7);assert_eq!(rs[3].b.cooldown,8);assert_eq!(count(&rs[4].chest),4);
    }
}
