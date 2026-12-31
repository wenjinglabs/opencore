//! Canonical settled-state prediction for the original horizontal subset.
#![allow(dead_code)]
mod model;
use model::*;
use std::io::{self,Write};
fn run(out:&mut impl Write,n:usize)->io::Result<()>{
    let mut ch=HorizontalChannel::new(n).map_err(io::Error::other)?;
    write!(out,"{{\"schema_version\":1,\"scope\":\"isolated_horizontal_single_source_settled_only\",\"channel_cells\":{n},\"phases\":[")?;
    for (i,(phase,on)) in [("flowing",true),("restart_flowing",true),("removed",false),("restart_removed",false)].into_iter().enumerate(){
        if i!=0{write!(out,",")?;}
        if phase.starts_with("restart"){ch=HorizontalChannel::new(n).unwrap();}
        ch.settle(on);
        write!(out,"{{\"phase\":\"{phase}\",\"source_present\":{},\"cells\":[",ch.source_present())?;
        for (j,c) in ch.cells().iter().enumerate(){
            if j!=0{write!(out,",")?;}
            match c{
                Cell::Air=>write!(out,"{{\"id\":\"minecraft:air\",\"properties\":{{}}}}")?,
                Cell::Water(level)=>write!(out,"{{\"id\":\"minecraft:water\",\"properties\":{{\"level\":\"{}\"}}}}",level.value())?,
            }
        }
        write!(out,"]}}")?;
    }
    writeln!(out,"]}}")?;out.flush()
}
fn count(args:impl IntoIterator<Item=String>)->Result<usize,&'static str>{
    let mut a=args.into_iter();let s=a.next().ok_or("channel_length")?;
    if s.len()>2||a.next().is_some(){return Err("channel_length")}
    let n=s.parse::<usize>().map_err(|_|"channel_length")?;
    if n.to_string()!=s||n==0||n>MAX_CHANNEL_CELLS{return Err("channel_length")}
    Ok(n)
}
fn main(){
    let n=match count(std::env::args().skip(1)){Ok(n)=>n,Err(_)=>{eprintln!("Expected channel length 1..64");std::process::exit(1)}};
    if run(&mut io::BufWriter::new(io::stdout().lock()),n).is_err(){std::process::exit(1);}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn strict_cli(){
        for v in [vec![],vec!["0".into()],vec!["01".into()],vec!["65".into()],vec!["12".into(),"12".into()],vec!["-1".into()]]{
            assert!(count(v).is_err());
        }
        assert_eq!(count(vec!["12".into()]),Ok(12));
    }
    #[test]fn exact_named_state_output(){
        let mut out=Vec::new();run(&mut out,12).unwrap();let s=String::from_utf8(out).unwrap();
        assert!(s.contains("\"level\":\"0\""));assert!(s.contains("\"level\":\"7\""));
        assert!(!s.contains("\"level\":\"8\""));assert!(s.contains("\"phase\":\"removed\",\"source_present\":false"));
    }
}
