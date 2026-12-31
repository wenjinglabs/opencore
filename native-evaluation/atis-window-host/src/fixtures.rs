//! Authored exact semantic states for host-only window tests.
use crate::{Key,Access,Error};
use anvil_typed_import::{Builtins,import_section,codec};
use anvil_container::{Region,region_coordinates,location_slot};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use anvil_nbt::parse_chunk;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Scenario{Route,Floor,AllBarrier}
const NAMES:[(&str,&[(&str,&str)]);8]=[
    ("opencore:air",&[]),("opencore:gray_rock",&[]),("native_demo:amber_tile",&[("finish","matte")]),
    ("minecraft:air",&[]),("minecraft:stone",&[]),("example:alien",&[]),
    ("opencore:air",&[("extra","true")]),("native_demo:amber_tile",&[("finish","gloss")]),
];
fn state_at(x:i32,y:i32,z:i32,s:Scenario)->usize{
    if s==Scenario::AllBarrier{return 3}
    if y==0{return 1}
    if s==Scenario::Route {
        if x==3&&z==0&&(1..=3).contains(&y){return 3}
        if x==4&&y==2&&(z==0||z==1){return 1}
        if x==6&&y==2&&z==2{return 2}
        if x==7&&y==2&&z==2{return 4}
        if x==8&&y==2&&z==2{return 5}
        if x==9&&y==2&&z==2{return 6}
        if x==10&&y==2&&z==2{return 7}
    }
    0
}
pub fn expected_access(x:i32,y:i32,z:i32,s:Scenario)->Access{
    match state_at(x,y,z,s){0=>Access::Air,1=>Access::Solid(3),2=>Access::Solid(7),_=>Access::Unsupported}
}
pub fn expected_name(x:i32,y:i32,z:i32,s:Scenario)->(&'static str,&'static[(&'static str,&'static str)]){NAMES[state_at(x,y,z,s)]}
fn string(v:&[u8])->Vec<u8>{let mut b=(v.len()as u16).to_be_bytes().to_vec();b.extend(v);b}
fn field(t:u8,k:&[u8],v:&[u8])->Vec<u8>{let mut b=vec![t];b.extend(string(k));b.extend(v);b}
fn compound(f:Vec<Vec<u8>>)->Vec<u8>{let mut v=f.concat();v.push(0);v}
fn nbt(key:Key,layer:i8,s:Scenario)->Vec<u8>{
    let mut palette=vec![10];palette.extend((NAMES.len()as i32).to_be_bytes());
    for(name,props)in NAMES{
        let mut fields=vec![field(8,b"Name",&string(name.as_bytes()))];
        if !props.is_empty(){fields.push(field(10,b"Properties",&compound(props.iter().map(|(k,v)|field(8,k.as_bytes(),&string(v.as_bytes()))).collect())));}
        palette.extend(compound(fields));
    }
    let mut words=256i32.to_be_bytes().to_vec();
    for row in 0..256{
        let mut word=0u64;for x in 0..16{
            let y=row/16;let z=row%16;let gx=key.x*16+x;let gz=key.z*16+z;
            word|=(state_at(gx,y,gz,s)as u64)<<(4*x);
        }words.extend(word.to_be_bytes());
    }
    let section=compound(vec![field(1,b"Y",&[layer as u8]),field(10,b"block_states",&compound(vec![field(9,b"palette",&palette),field(12,b"data",&words)]))]);
    let mut list=vec![10,0,0,0,1];list.extend(section);
    field(10,b"",&compound(vec![field(3,b"xPos",&key.x.to_be_bytes()),field(3,b"zPos",&key.z.to_be_bytes()),field(9,b"sections",&list)]))
}
/// Synthetic local plain Anvil region record -> bounded inflate interface ->
/// NBT -> exact import -> canonical ATIS. No writes, external game files or
/// proprietary content. Raw region ephemeral and all returns owned bytes.
pub fn section(b:&Builtins,k:Key,layer:i8,s:Scenario,claims:bool)->Result<Vec<u8>,Error>{
    crate::frame(k,0,i32::from(layer))?;
    let nbt=nbt(k,layer,s);let sectors=(nbt.len()+5).div_ceil(4096);
    if sectors>255{return Err(Error::Invariant)}
    let mut region=vec![0u8;(2+sectors)*4096];let slot=location_slot(k.x,k.z);
    region[slot*4..slot*4+4].copy_from_slice(&((2u32<<8)|sectors as u32).to_be_bytes());
    region[8192..8196].copy_from_slice(&((nbt.len()+1)as u32).to_be_bytes());region[8196]=3;region[8197..8197+nbt.len()].copy_from_slice(&nbt);
    let(rx,rz)=region_coordinates(k.x,k.z);
    let r=Region::parse(std::hint::black_box(&region),rx,rz).map_err(|_|Error::Invariant)?;
    let record=r.chunk(k.x,k.z).map_err(|_|Error::Invariant)?;
    let decoded=decode_record(&record,MAX_OUTPUT_BYTES).map_err(|_|Error::Invariant)?;
    let chunk=parse_chunk(&decoded,k.x,k.z).map_err(|_|Error::Invariant)?;
    let s=import_section(&chunk,layer,b).map_err(|_|Error::Invariant)?;
    codec::encode(&s,claims).map_err(Error::Codec)
}
pub fn inputs(b:&Builtins,prior:Option<Key>,target:Key,radius:u8,layer:i8,s:Scenario,claims:bool)->Result<Vec<(Key,Vec<u8>)>,Error>{
    crate::frame(target,radius,i32::from(layer))?;
    if let Some(c)=prior{crate::frame(c,radius,i32::from(layer))?;}
    let r=i32::from(radius);let mut out=Vec::new();
    for x in target.x-r..=target.x+r{for z in target.z-r..=target.z+r{
        let k=Key{x,z};
        if prior.is_some_and(|c|(c.x-r..=c.x+r).contains(&x)&&(c.z-r..=c.z+r).contains(&z)){continue}
        out.push((k,section(b,k,layer,s,claims)?));
    }}
    Ok(out)
}
pub fn refs(data:&[(Key,Vec<u8>)])->Vec<(Key,&[u8])>{data.iter().map(|(k,v)|(*k,v.as_slice())).collect()}

#[derive(Debug,Clone,Copy)]
pub struct RouteResult{
    pub initial:crate::Memory,
    pub moved:crate::Memory,
    pub teleported:crate::Memory,
    pub signed_seam:bool,
    pub rejected_late:bool,
    pub unknown_barrier:bool,
    pub retained_generation:bool,
}
/// Deterministic synthetic host/ARM link route. Full section identity and
/// rollback equality are additionally covered by the exhaustive Rust tests.
pub fn route(b:&Builtins)->Result<RouteResult,Error>{
    use crate::{Session,Limits,Move};
    let a=Key{x:-1,z:0};let dst=Key{x:0,z:0};
    let start=inputs(b,None,a,1,0,Scenario::Route,false)?;
    let mut s=Session::load(b,a,1,0,Limits::bounded(1)?,&refs(&start),[15.5,1.01,0.5])?;
    let initial=s.memory();
    for _ in 0..4{s.step(0.1,1.,0.,0.,0.,0)?;}
    let global=s.global_position();let signed_seam=global[0]>0.5;
    let stamp=s.view(dst).ok_or(Error::Invariant)?.0;
    let incoming=inputs(b,Some(a),dst,1,0,Scenario::Route,true)?;
    s.move_window(dst,Move::KeepPose,&refs(&incoming))?;
    let retained_generation=s.view(dst).ok_or(Error::Invariant)?.0==stamp;
    if s.global_position()!=global||!s.clear_body(){return Err(Error::Invariant)}
    let moved=s.memory();let unknown_barrier=s.access([3,2,0])==Access::Unsupported&&s.access([6,2,2])==Access::Solid(7);
    let far=Key{x:-1_874_999,z:1_874_998};let next=inputs(b,Some(dst),far,1,0,Scenario::Floor,false)?;
    let mut bad=next.clone();let tail=bad.last_mut().ok_or(Error::Invariant)?;let i=tail.1.len()-1;tail.1[i]^=1;
    let old_epoch=s.epoch();let old_pose=s.pose();let old_memory=s.memory();
    let rejected_late=s.move_window(far,Move::Teleport([8.,1.01,8.]),&refs(&bad))==Err(Error::Codec(codec::Error::Checksum))
        &&s.epoch()==old_epoch&&s.pose()==old_pose&&s.memory()==old_memory;
    s.move_window(far,Move::Teleport([8.,1.01,8.]),&refs(&next))?;
    let teleported=s.memory();
    if !(signed_seam&&rejected_late&&unknown_barrier&&retained_generation&&s.clear_body()){return Err(Error::Invariant)}
    Ok(RouteResult{initial,moved,teleported,signed_seam,rejected_late,unknown_barrier,retained_generation})
}
