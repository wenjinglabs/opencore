//! Local private TSV protocol for typed section validation. stdout canonical
//! rows are private and consumed by typed_adapter.py; do not publish raw stdout.
#![allow(dead_code)]
mod state_registry;
use state_registry::*;
use std::io::{self,Read,Write};
const MAX_INPUT:u64=2*1024*1024;

enum Outcome{Pass(StateSection,usize),Rejected(Vec<(usize,StateError)>)}
fn run(input:&str)->Result<Outcome,&'static str>{
    if input.len()as u64>MAX_INPUT||input.contains('\r'){return Err("input_protocol")}
    let mut lines=input.lines();let header=lines.next().ok_or("header")?;
    let mut fields=header.split('\t');
    if fields.next()!=Some("MCSR1"){return Err("header")}
    let mut origin=[0i32;3];
    for p in &mut origin{
        let s=fields.next().ok_or("header")?;
        *p=s.parse().map_err(|_|"origin")?;
        if p.to_string()!=s||!(-30_000_000..=30_000_000).contains(p)||*p%16!=0{return Err("origin")}
    }
    if fields.next().is_some(){return Err("header")}
    let mut ids=Vec::with_capacity(SECTION_CELLS);
    let mut errors=Vec::new();
    let mut n=0;
    for (i,line) in lines.enumerate(){
        if i>=SECTION_CELLS{return Err("cell_count")}
        match parse_line(line){Ok(state)=>ids.push(state.id()),Err(e)=>errors.push((i,e))}
        n+=1;
    }
    if n!=SECTION_CELLS{return Err("cell_count")}
    if !errors.is_empty(){return Ok(Outcome::Rejected(errors))}
    let section=StateSection::new(origin,ids)?;
    let saved=section.save();
    let loaded=StateSection::load(&saved)?;
    if saved.len()!=SECTION_BYTES||loaded!=section||loaded.save()!=saved{return Err("sidecar_roundtrip")}
    let mut seen=[false;STATE_COUNT as usize];
    for y in 0..16{for z in 0..16{for x in 0..16{
        let i=(y*16+z)*16+x;
        let state=section.cells()[i].state();
        if loaded.get(x,y,z)!=Some(state)||state.id()!=section.cells()[i]{return Err("cell_roundtrip")}
        seen[state.id().byte()as usize]=true;
    }}}
    Ok(Outcome::Pass(loaded,seen.into_iter().filter(|&x|x).count()))
}
fn emit(out:&mut impl Write,result:Result<Outcome,&'static str>)->io::Result<i32>{
    match result{
        Err(e)=>{writeln!(out,"{{\"status\":\"rejected\",\"error\":\"{e}\"}}")?;Ok(1)}
        Ok(Outcome::Rejected(errors))=>{
            writeln!(out,"{{\"status\":\"unsupported\",\"cells_rejected\":{}}}",errors.len())?;
            for (i,e) in errors{writeln!(out,"{i}\t{}",e.code())?;}
            Ok(2)
        }
        Ok(Outcome::Pass(section,distinct))=>{
            writeln!(out,"{{\"status\":\"pass\",\"scope\":\"typed_storage_only\",\"registry_version\":{REGISTRY_VERSION},\"registry_states\":{STATE_COUNT},\"section_cells_verified\":{SECTION_CELLS},\"state_bytes\":{SECTION_CELLS},\"save_roundtrip_bytes\":{SECTION_BYTES},\"distinct_states\":{distinct}}}")?;
            let [x,y,z]=section.origin();writeln!(out,"MCSR1\t{x}\t{y}\t{z}")?;
            for state in section.cells(){writeln!(out,"{}",state.state())?;}
            Ok(0)
        }
    }
}
fn emit_and_flush(out:&mut impl Write,result:Result<Outcome,&'static str>)->io::Result<i32>{
    let code=emit(out,result)?;
    out.flush()?;
    Ok(code)
}
fn main(){
    let mut input=String::new();
    let r=io::stdin().take(MAX_INPUT+1).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|run(&input));
    let mut out=io::BufWriter::new(io::stdout().lock());
    let result=emit_and_flush(&mut out,r);
    drop(out);
    std::process::exit(result.unwrap_or(1));
}
#[cfg(test)]mod tests{
    use super::*;
    fn fixture(line:&str)->String{format!("MCSR1\t-16\t96\t0\n{}",format!("{line}\n").repeat(SECTION_CELLS))}
    #[test]fn flush_error_is_not_success(){
        struct FailFlush;
        impl Write for FailFlush{
            fn write(&mut self,b:&[u8])->io::Result<usize>{Ok(b.len())}
            fn flush(&mut self)->io::Result<()>{Err(io::Error::new(io::ErrorKind::BrokenPipe,"test flush"))}
        }
        let result=run(&fixture("minecraft:stone"));
        assert!(emit_and_flush(&mut FailFlush,result).is_err());
    }
    #[test]fn protocol(){
        match run(&fixture("minecraft:lever\tpowered=false\tfacing=east\tface=wall")).unwrap(){
            Outcome::Pass(s,n)=>{assert_eq!(n,1);assert_eq!(s.origin(),[-16,96,0]);assert_eq!(s.get(0,0,0).unwrap().canonical(),"minecraft:lever\tface=wall\tfacing=east\tpowered=false")}
            _=>panic!()
        }
        let mut s=fixture("minecraft:stone");s=s.replacen("minecraft:stone","minecraft:emerald_block\tx=1",1);
        match run(&s).unwrap(){Outcome::Rejected(e)=>assert_eq!(e,vec![(0,StateError::PropertyKeys)]),_=>panic!()}
        assert!(run("MCSR1\t0\t0\t0\n").is_err());assert!(run(&fixture("minecraft:air").replace("-16","-15")).is_err());
    }
}
