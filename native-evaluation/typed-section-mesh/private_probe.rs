// SPDX-License-Identifier: Apache-2.0
//! Private local typed marker adapter. Only aggregate geometry results are
//! printed. Input is bounded canonical block-state TSV; no raw output.
#![allow(dead_code,unused_imports)]
#[path="../section-world/world.rs"]mod world;
#[path="../mc-headless/rust-adapter/state_registry.rs"]mod checked_registry;
mod mesh;mod oracle;
use world::*;use mesh::*;
use std::io::{self,Read};
fn main()->Result<(),&'static str>{
    let mut text=String::new();io::stdin().take(2*1024*1024+1).read_to_string(&mut text).map_err(|_|"read")?;
    if text.len()>2*1024*1024||text.contains('\r'){return Err("input limit")}
    let mut lines=text.lines();let mut h=lines.next().ok_or("header")?.split('\t');
    if h.next()!=Some("MCSR1"){return Err("header")}
    let mut origin=[0;3];for v in &mut origin{*v=h.next().ok_or("coordinate")?.parse::<i32>().map_err(|_|"coordinate")?;}
    if h.next().is_some(){return Err("header")}
    let mut ids=Vec::with_capacity(SECTION_CELLS);
    for line in lines{
        if ids.len()>=SECTION_CELLS{return Err("cell count")}
        let raw=checked_registry::parse_line(line).map_err(|_|"unsupported typed block state")?.id().byte();
        let id=StateId::from_byte(raw).ok_or("registry mismatch")?;ids.push(id);
    }
    let side=StateSection::new(origin,ids).map_err(|_|"section")?.save();
    let mut w=SparseWorld::new(1).map_err(|_|"world")?;w.import_mcsr(&side).map_err(|_|"import")?;
    if w.export_mcsr(origin).map_err(|_|"export")?!=side{return Err("sidecar parity")}
    let n=w.section_neighborhood(origin).map_err(|_|"neighborhood")?.ok_or("missing")?;
    let mut a=Mesh::default();let mut b=Mesh::default();
    build(&n,&mut a,false).map_err(|_|"unsupported mesh state")?;
    build(&n,&mut b,true).map_err(|_|"unsupported mesh state")?;
    let expected=oracle::expected(&n);
    if oracle::actual(&a)!=expected||oracle::actual(&b)!=expected{return Err("oracle")}
    let mut counts=[0u32;72];n.center.visit(|_,id|counts[id.byte()as usize]+=1);
    let (cells,distinct)=(counts.iter().sum::<u32>(),counts.iter().filter(|&&x|x>0).count());
    println!("{{\"status\":\"pass\",\"scope\":\"supported_typed_one_section_no_neighbors\",\"cells\":{cells},\"distinct\":{distinct},\"air\":{},\"stone\":{},\"dirt\":{},\"known_unit_faces\":{},\"deferred_faces\":{},\"unit_quads\":{},\"greedy_quads\":{},\"unit_quad_bytes\":{},\"greedy_quad_bytes\":{},\"deferred_mask_bytes\":192,\"sidecar_roundtrip\":true}}",
        counts[0],counts[3],counts[4],expected.0.len(),expected.1.len(),a.quads.len(),b.quads.len(),a.quads.len()*8,b.quads.len()*8);
    Ok(())
}
