//! Authored synthetic region -> inflate -> NBT actual link probe.
use anvil_container::Region;
use anvil_inflate::decode_record;
use anvil_nbt::{parse_chunk,validate_nbt};
fn main(){
    let stream:&[u8]=&[120, 156, 227, 98, 96, 96, 102, 96, 169, 8, 200, 47, 102, 96, 0, 51, 171, 160, 76, 78, 6, 142, 226, 212, 228, 146, 204, 252, 188, 98, 46, 16, 159, 1, 0, 137, 39, 6, 242];
    let mut raw=[0u8;3*4096];
    raw[..4].copy_from_slice(&((2u32<<8)|1).to_be_bytes());
    raw[8192..8196].copy_from_slice(&((stream.len()+1)as u32).to_be_bytes());
    raw[8196]=2;
    raw[8197..8197+stream.len()].copy_from_slice(stream);
    let region=Region::parse(std::hint::black_box(&raw),0,0).expect("container link probe");
    let record=region.chunk(0,0).unwrap();
    let decoded=decode_record(&record,128).expect("inflate link probe");
    assert_eq!(validate_nbt(&decoded).unwrap(),4);
    let chunk=parse_chunk(&decoded,0,0).unwrap();
    assert_eq!(chunk.coordinates(),(0,0));
    assert!(chunk.sections().is_empty());
    println!("bounded Anvil region/inflate/NBT link probe ok");
}
