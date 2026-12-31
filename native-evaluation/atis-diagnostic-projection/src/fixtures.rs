// SPDX-License-Identifier: Apache-2.0
//! Entirely authored original test NBT. No asset, actual world data or
//! Minecraft server/game invocation.
use anvil_typed_import::{Builtins,ImportedSection,import_section,codec,CELLS};
use anvil_container::{Region,location_slot,region_coordinates};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use anvil_nbt::parse_chunk;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Case{Air,Stone,Dirt,Unsupported,Sparse,Checker,Mixed,Layered}
const NAMES:[(&str,&[(&str,&str)]);16]=[
    ("minecraft:air",&[]),("minecraft:stone",&[]),("minecraft:dirt",&[]),
    ("minecraft:cave_air",&[]),("minecraft:void_air",&[]),
    ("minecraft:grass_block",&[("snowy","false")]),("minecraft:stone",&[("diagnostic","example")]),
    ("minecraft:air",&[("diagnostic","example")]),("minecraft:dirt",&[("diagnostic","example")]),
    ("example:alien",&[]),("opencore:air",&[]),("opencore:gray_rock",&[]),
    ("minecraft:water",&[("level","0")]),("minecraft:grass_block",&[]),
    ("minecraft:stone",&[("variant","other")]),("example:air",&[]),
];
fn mix(seed:u32,x:i32,y:i32,z:i32)->u32{
    let a=seed^(x as u32).wrapping_mul(0x9e3779b1)^(z as u32).wrapping_mul(0x85ebca77)^(y as u32).wrapping_mul(0xc2b2ae3d);
    a^(a>>15)
}
fn at(case:Case,seed:u32,x:i32,y:i32,z:i32)->usize{
    let h=mix(seed,x,y,z);
    match case{
        Case::Air=>0,Case::Stone=>1,Case::Dirt=>2,Case::Unsupported=>3+(h%13)as usize,
        Case::Sparse=>if h%97==0{1+(h%2)as usize}else if h%67==0{3+(h%13)as usize}else{0},
        Case::Checker=>if (x+y+z)&1==0{1+(h%2)as usize}else{0},
        Case::Mixed=>(h%16)as usize,
        Case::Layered=>if y.rem_euclid(32)<16{if h%9==0{3+(h%13)as usize}else{1+(h%2)as usize}}else{0},
    }
}
fn string(v:&[u8])->Vec<u8>{let mut b=(v.len()as u16).to_be_bytes().to_vec();b.extend(v);b}
fn field(t:u8,k:&[u8],v:&[u8])->Vec<u8>{let mut b=vec![t];b.extend(string(k));b.extend(v);b}
fn compound(fields:Vec<Vec<u8>>)->Vec<u8>{let mut v=fields.concat();v.push(0);v}
fn nbt(origin:[i32;3],case:Case,seed:u32)->Vec<u8>{
    let mut palette=vec![10];palette.extend((NAMES.len()as i32).to_be_bytes());
    for (name,props)in NAMES{
        let mut fields=vec![field(8,b"Name",&string(name.as_bytes()))];
        if !props.is_empty(){fields.push(field(10,b"Properties",&compound(props.iter().map(|(k,v)|field(8,k.as_bytes(),&string(v.as_bytes()))).collect())))}
        palette.extend(compound(fields));
    }
    let mut words=256i32.to_be_bytes().to_vec();
    for row in 0..256{let mut word=0u64;for x in 0..16{word|=(at(case,seed,origin[0]+x,origin[1]+row/16,origin[2]+row%16)as u64)<<(4*x)}words.extend(word.to_be_bytes());}
    let sy=(origin[1]/16)as i8;
    let section=compound(vec![field(1,b"Y",&[sy as u8]),field(10,b"block_states",&compound(vec![field(9,b"palette",&palette),field(12,b"data",&words)]))]);
    let mut list=vec![10,0,0,0,1];list.extend(section);
    field(10,b"",&compound(vec![field(3,b"xPos",&(origin[0]/16).to_be_bytes()),field(3,b"zPos",&(origin[2]/16).to_be_bytes()),field(9,b"sections",&list)]))
}
pub fn section(b:&Builtins,origin:[i32;3],case:Case,seed:u32,claims:bool)->ImportedSection{
    assert!(origin.iter().all(|x|x%16==0&&(-30_000_000..=29_999_985).contains(x)));assert!((-128..=127).contains(&(origin[1]/16)));
    let x=origin[0]/16;let z=origin[2]/16;let(rx,rz)=region_coordinates(x,z);
    let nbt=nbt(origin,case,seed);let sectors=(nbt.len()+5).div_ceil(4096);assert!(sectors<=255);
    let mut region=vec![0u8;(2+sectors)*4096];let slot=location_slot(x,z);
    region[slot*4..slot*4+4].copy_from_slice(&((2u32<<8)|sectors as u32).to_be_bytes());
    region[8192..8196].copy_from_slice(&((nbt.len()+1)as u32).to_be_bytes());region[8196]=3;
    region[8197..8197+nbt.len()].copy_from_slice(&nbt);
    let r=Region::parse(&region,rx,rz).unwrap();let rec=r.chunk(x,z).unwrap();
    let raw=decode_record(&rec,MAX_OUTPUT_BYTES).unwrap();let view=parse_chunk(&raw,x,z).unwrap();
    let imported=import_section(&view,(origin[1]/16)as i8,b).unwrap();
    let encoded=codec::encode(&imported,claims).unwrap();let decoded=codec::decode(&encoded,b).unwrap();
    let q=decoded.section();
    for i in 0..CELLS{
        let gx=origin[0]+(i%16)as i32;let gy=origin[1]+(i/256)as i32;let gz=origin[2]+((i/16)%16)as i32;
        let v=q.at(i).unwrap();let(name,props)=NAMES[at(case,seed,gx,gy,gz)];
        assert_eq!(v.name(),name);assert!(v.properties().eq(props.iter().copied()));
        assert_eq!(v.identity_key(),imported.at(i).unwrap().identity_key());
    }
    decoded.into_section()
}
