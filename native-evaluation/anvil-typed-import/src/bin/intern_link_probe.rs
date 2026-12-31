//! Authored synthetic region/inflate/NBT/import/shared identity link proof.
use anvil_container::{Region,region_coordinates,location_slot};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use anvil_nbt::parse_chunk;
use anvil_typed_import::{Builtins,import_section,Mapping,intern};
fn text(v:&[u8])->Vec<u8>{let mut b=(v.len()as u16).to_be_bytes().to_vec();b.extend(v);b}
fn field(t:u8,n:&[u8],v:&[u8])->Vec<u8>{let mut b=vec![t];b.extend(text(n));b.extend(v);b}
fn compound(f:Vec<Vec<u8>>)->Vec<u8>{let mut b=f.concat();b.push(0);b}
fn imported(b:&Builtins,x:i32)->anvil_typed_import::ImportedSection{
    let known=compound(vec![field(8,b"Name",&text(b"minecraft:stone"))]);
    let unknown=compound(vec![field(8,b"Name",&text(b"example:unknown"))]);
    let mut palette=vec![10,0,0,0,2];palette.extend(known);palette.extend(unknown);
    let mut words=256i32.to_be_bytes().to_vec();for _ in 0..256{words.extend(0x1010101010101010u64.to_be_bytes());}
    let block=compound(vec![field(9,b"palette",&palette),field(12,b"data",&words)]);
    let mut sections=vec![10,0,0,0,1];sections.extend(compound(vec![field(1,b"Y",&[0]),field(10,b"block_states",&block)]));
    let nbt=field(10,b"",&compound(vec![field(3,b"xPos",&x.to_be_bytes()),field(3,b"zPos",&0i32.to_be_bytes()),field(9,b"sections",&sections)]));
    let mut raw=vec![0u8;3*4096];let slot=location_slot(x,0);raw[slot*4..slot*4+4].copy_from_slice(&((2u32<<8)|1).to_be_bytes());
    raw[8192..8196].copy_from_slice(&((nbt.len()+1)as u32).to_be_bytes());raw[8196]=3;raw[8197..8197+nbt.len()].copy_from_slice(&nbt);
    let(rx,rz)=region_coordinates(x,0);let r=Region::parse(std::hint::black_box(&raw),rx,rz).unwrap();
    let record=r.chunk(x,0).unwrap();let dec=decode_record(&record,MAX_OUTPUT_BYTES).unwrap();
    let chunk=parse_chunk(&dec,x,0).unwrap();import_section(&chunk,0,b).unwrap()
}
fn main(){
    let b=Builtins::new().unwrap();let src=(0..8).map(|i|imported(&b,i)).collect();
    let c=intern::choose(src,&b,intern::Limits::default()).unwrap();let shared=c.store.shared().unwrap();
    assert_eq!(shared.global_count(),2);assert_eq!(shared.map_width_bytes(),1);
    for i in 0..shared.len(){let s=shared.section(i).unwrap();
        for k in 0..4096{let a=s.at(k).unwrap();if k%2==0{assert_eq!(a.name(),"minecraft:stone");assert!(matches!(a.mapping(),Mapping::ExactBuiltin(id)if id.raw()==3));}else{assert_eq!(a.name(),"example:unknown");assert_eq!(a.mapping(),Mapping::Unsupported);}}
    }
    println!("exact shared canonical identity link probe ok");
}
