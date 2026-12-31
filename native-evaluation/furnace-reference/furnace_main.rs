//! Strict local trace prediction; no world I/O or executable recipes.
mod furnace;
use furnace::{Furnace,Observation,Item};
use std::io::{self,Read,Write};
fn execute(input:&str)->Result<Vec<Observation>,&'static str>{
    if input.len()>4096||input.contains('\r'){return Err("input")}
    let mut ls=input.lines();let mut h=ls.next().ok_or("header")?.split('\t');
    if h.next()!=Some("FUR1"){return Err("header")}
    let text=h.next().ok_or("tick")?;let t:u64=text.parse().map_err(|_|"tick")?;
    if t.to_string()!=text||h.next().is_some(){return Err("header")}
    let mut f=Furnace::new(t);let mut out=vec![];
    for line in ls{
        if out.len()>=128{return Err("actions")}
        let o=match line{
            "observe"=>f.observe(),
            "insert_recipe"=>f.insert_recipe().map_err(|_|"insert")?,
            _=>{let s=line.strip_prefix("step\t").ok_or("action")?;let n:u16=s.parse().map_err(|_|"batch")?;
                if n.to_string()!=s{return Err("batch")}
                f.step(n).map_err(|_|"unsupported")?}
        };
        out.push(o);
    }
    if out.is_empty(){return Err("empty trace")}Ok(out)
}
fn emit(out:&mut impl Write,rows:Vec<Observation>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_single_furnace_recipe_observed_subset\",\"observations\":[")?;
    for (i,a) in rows.iter().enumerate(){
        if i!=0{write!(out,",")?;}
        let c=&a.counters;
        write!(out,"{{\"game_time\":{},\"input_count\":{},\"fuel_count\":{},\"output_count\":{},\"lit\":{},\"counters\":{{\"cook_spent\":{},\"cook_total\":{},\"fuel_remaining\":{},\"fuel_total\":{}}},\"items\":[",
               a.game_time,u8::from(a.slots[0].is_some()),u8::from(a.slots[1].is_some()),u8::from(a.slots[2].is_some()),a.lit,c.cook_spent,c.cook_total,c.fuel_remaining,c.fuel_total)?;
        let mut first=true;
        for (slot,it) in a.slots.iter().enumerate(){if let Some(it)=it {
            if !first{write!(out,",")?;}first=false;
            let id=match it{Item::Cobblestone=>"minecraft:cobblestone",Item::Coal=>"minecraft:coal",Item::Stone=>"minecraft:stone"};
            write!(out,"{{\"slot\":{slot},\"id\":\"{id}\",\"count\":1}}")?;
        }}
        write!(out,"]}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn main(){
    let mut input=String::new();let r=io::stdin().take(4097).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|execute(&input));
    let Ok(o)=r else{eprintln!("invalid or unsupported furnace trace");std::process::exit(1)};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),o).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_protocol(){
        for s in ["","FUR1\t0\n","FUR1\t01\nobserve","FUR1\t0\nstep\t1","FUR1\t0\ninsert_recipe\ninsert_recipe","FUR1\t0\nstep 2","FUR1\t0\ninsert_recipe\nstep\t01","FUR1\t0\ninsert_recipe\nstep\t4097"]{assert!(execute(s).is_err())}
        let rs=execute("FUR1\t90\nobserve\ninsert_recipe\nstep\t1\nstep\t199\nstep\t1401").unwrap();
        assert_eq!(rs[2].counters.fuel_remaining,1600);assert_eq!(rs[3].slots[2],Some(Item::Stone));assert!(!rs[4].lit);
    }
}
