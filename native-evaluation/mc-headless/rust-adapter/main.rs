//! Original Rust World block-ID adapter, one section only, no Minecraft code.
#![allow(dead_code)]
#[path="../../voxel-opt/native/world.rs"] mod world;
use std::io::{self,Read};
use world::{World,WIDTH,HEIGHT,DEPTH};
const CELLS:usize=16*16*16;
const MAX_INPUT:u64=CELLS as u64*64;
fn native(id:&str)->Option<u8>{
    Some(match id{
        "minecraft:air"|"minecraft:cave_air"|"minecraft:void_air"=>0,
        "minecraft:grass_block"=>1,"minecraft:dirt"=>2,"minecraft:stone"=>3,
        "minecraft:sand"=>4,"minecraft:oak_log"=>5,"minecraft:oak_leaves"=>6,
        _=>return None,
    })
}
fn run(input:&str)->Result<(usize,usize),&'static str>{
    if input.len()as u64>MAX_INPUT{return Err("input_length")}
    let mut ids=[0u8;CELLS];let mut count=0;
    for line in input.lines(){
        if count>=CELLS{return Err("too_many_cells")}
        ids[count]=native(line).ok_or("unsupported_block_id")?; count+=1;
    }
    if count!=CELLS{return Err("wrong_cell_count")}
    // The finite native world is not the full real world. Place the imported
    // section at local 0..15; every cell beyond it must remain air.
    let mut w=World::new(0);
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{w.set(x,y,z,0);}}}
    let get_expected=|x:i32,y:i32,z:i32|if x<16&&y<16&&z<16{ids[((y*16+z)*16+x)as usize]}else{0};
    for y in 0..16{for z in 0..16{for x in 0..16{w.set(x,y,z,get_expected(x,y,z));}}}
    let saved=w.save();
    let loaded=World::load(&saved).map_err(|_|"native_save_load")?;
    if loaded.save()!=saved{return Err("native_save_bytes_changed")}
    let mut verified=0;
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        let e=get_expected(x,y,z);
        if w.get(x,y,z)!=e||loaded.get(x,y,z)!=e{return Err("native_cell_mismatch")}
        verified+=1;
    }}}
    Ok((verified,saved.len()))
}
fn main(){
    let mut input=String::new();
    let res=io::stdin().take(MAX_INPUT+1).read_to_string(&mut input).map_err(|_|"stdin").and_then(|_|run(&input));
    match res{
        Ok((world,bytes))=>println!("{{\"status\":\"pass\",\"section_cells_verified\":{CELLS},\"native_world_cells_verified\":{world},\"save_roundtrip_bytes\":{bytes},\"scope\":\"projected_block_ids_only\"}}"),
        Err(e)=>{println!("{{\"status\":\"rejected\",\"error\":\"{e}\"}}");std::process::exit(1);}
    }
}
#[cfg(test)] mod tests{
    use super::*;
    #[test]fn mapped_roundtrip(){
        let ids=["minecraft:air","minecraft:cave_air","minecraft:void_air","minecraft:grass_block","minecraft:dirt","minecraft:stone","minecraft:sand","minecraft:oak_log","minecraft:oak_leaves"];
        let data=(0..CELLS).map(|i|ids[(i*17+i/16)%ids.len()]).collect::<Vec<_>>().join("\n");
        assert_eq!(run(&data),Ok((24576,12304)));
    }
    #[test]fn fail_closed(){
        assert!(run("").is_err());assert!(run(&"minecraft:air\n".repeat(CELLS+1)).is_err());
        assert_eq!(run(&"minecraft:emerald_block\n".repeat(CELLS)),Err("unsupported_block_id"));
        assert_eq!(run(&"example:stone\n".repeat(CELLS)),Err("unsupported_block_id"));
    }
}
