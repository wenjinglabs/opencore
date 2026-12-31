//! Predict canonical settled block states. Geometry is deliberately only
//! a flat isolated +X line and is verified separately by verify_reference.py.
#![allow(dead_code)]
mod model;
use model::*;
use std::{io::{self,Write},collections::BTreeSet};
fn phase(out:&mut impl Write,name:&str,line:&StraightLine)->io::Result<()>{
    let source=if line.source()==Source::RedstoneBlock{"minecraft:redstone_block"}else{"minecraft:air"};
    write!(out,"{{\"phase\":\"{name}\",\"source\":{{\"id\":\"{source}\",\"properties\":{{}}}},\"wires\":[")?;
    for (i,w) in line.wires().iter().enumerate(){
        if i!=0{write!(out,",")?;}
        write!(out,"{{\"id\":\"minecraft:redstone_wire\",\"properties\":{{\"east\":\"side\",\"north\":\"none\",\"power\":\"{}\",\"south\":\"none\",\"west\":\"side\"}}}}",w.power())?;
    }
    write!(out,"],\"lamp\":{{\"id\":\"minecraft:redstone_lamp\",\"properties\":{{\"lit\":\"{}\"}}}}}}",line.lamp_lit())
}
fn emit(out:&mut impl Write,counts:Vec<usize>)->io::Result<()>{
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_flat_plus_x_settled_only\",\"lines\":[")?;
    for (i,n) in counts.into_iter().enumerate(){
        if i!=0{write!(out,",")?;}
        let mut l=StraightLine::new(n).unwrap();
        write!(out,"{{\"wire_count\":{n},\"phases\":[")?;
        let phases=[("powered",Source::RedstoneBlock),("off",Source::Air),("repowered",Source::RedstoneBlock),("restart",Source::RedstoneBlock)];
        for (j,(name,source)) in phases.into_iter().enumerate(){
            if j!=0{write!(out,",")?;}
            if name=="restart"{l=StraightLine::new(n).unwrap();} // fresh construction, not persistence proof
            l.settle(source);phase(out,name,&l)?;
        }
        write!(out,"]}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn counts(args:impl IntoIterator<Item=String>)->Result<Vec<usize>,&'static str>{
    let mut out=Vec::new();let mut seen=BTreeSet::new();
    for a in args{
        if a.len()>3{return Err("wire_count")}
        let n:usize=a.parse().map_err(|_|"wire_count")?;
        if n.to_string()!=a||!(MIN_WIRES..=MAX_WIRES).contains(&n)||!seen.insert(n){return Err("wire_count")}
        out.push(n);
    }
    if out.is_empty(){return Err("wire_count")}
    Ok(out)
}
fn main(){
    let c=match counts(std::env::args().skip(1)){Ok(v)=>v,Err(_)=>{eprintln!("Expected unique wire counts 2..64");std::process::exit(1)}};
    if emit(&mut io::BufWriter::new(io::stdout().lock()),c).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn cli_rejects_unknown(){for a in [vec![],vec!["1".into()],vec!["02".into()],vec!["2".into(),"2".into()],vec!["65".into()],vec!["-2".into()]]{assert!(counts(a).is_err())}}
    #[test]fn emits_complete_named_states(){let mut v=Vec::new();emit(&mut v,vec![2]).unwrap();let s=String::from_utf8(v).unwrap();
        assert!(s.contains("\"phase\":\"off\",\"source\":{\"id\":\"minecraft:air\""));assert!(s.contains("\"west\":\"side\""));assert!(s.ends_with("\n"));}
}
