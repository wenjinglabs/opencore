//! Synthetic predictor for the separately authorized official reference.
#![allow(dead_code)]
#[path="light.rs"]mod light;
use light::*;
use std::collections::VecDeque;
use std::io::{self,Write};
fn emit_phase(out:&mut impl Write,phase:&str,l:&Lighting)->io::Result<()>{
    let mut oracle=Vec::new();let mut q=VecDeque::new();full(l.grid(),l.blocks(),&mut oracle,&mut q).unwrap();
    if l.values()!=oracle{return Err(io::Error::other("full/incremental mismatch"))}
    write!(out,"{{\"phase\":\"{phase}\",\"block_ids\":[")?;
    let mut first=true;
    for y in 16..32{for z in 16..32{for x in 16..32{
        if !first{write!(out,",")?;}first=false;write!(out,"{}",l.blocks()[l.grid().index([x,y,z]).unwrap()]as u8)?;
    }}}
    write!(out,"],\"values\":[")?;first=true;
    for y in 16..32{for z in 16..32{for x in 16..32{
        if !first{write!(out,",")?;}first=false;write!(out,"{}",l.value([x,y,z]).unwrap())?;
    }}}
    write!(out,"]}}")
}
fn main()->io::Result<()>{
    let g=Grid::new([48,48,48]).unwrap();let mut l=Lighting::new(g,vec![Block::Air;g.len()]).unwrap();
    let src=[24,24,24];l.edit(&[Edit{pos:src,block:Block::Glowstone}]).unwrap();
    let mut out=io::BufWriter::new(io::stdout().lock());
    write!(out,"{{\"schema_version\":1,\"scope\":\"finite_opaque_air_glowstone_block_light_only\",\"phases\":[")?;
    emit_phase(&mut out,"open",&l)?;
    let wall:Vec<_>=(20..=28).flat_map(|y|(20..=28).map(move|z|Edit{pos:[25,y,z],block:Block::Stone})).collect();
    l.edit(&wall).unwrap();write!(out,",")?;emit_phase(&mut out,"blocked",&l)?;
    l.edit(&[Edit{pos:src,block:Block::Air}]).unwrap();write!(out,",")?;emit_phase(&mut out,"removed",&l)?;
    let recreated=Lighting::new(g,l.blocks().to_vec()).unwrap();write!(out,",")?;emit_phase(&mut out,"restart_removed",&recreated)?;
    writeln!(out,"]}}")?;out.flush()
}
