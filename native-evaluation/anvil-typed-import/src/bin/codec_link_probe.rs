//! Authored synthetic full region/inflate/NBT/typed import link probe.
use anvil_container::Region;
use anvil_inflate::decode_record;
use anvil_nbt::parse_chunk;
use anvil_typed_import::{Builtins,Mapping,import_section};
fn main(){
    let stream:&[u8]=&[120, 156, 237, 214, 77, 10, 194, 64, 12, 5, 224, 87, 45, 216, 14, 5, 5, 111, 227, 33, 164, 91, 87, 18, 219, 84, 138, 243, 199, 36, 133, 226, 233, 29, 69, 79, 225, 124, 171, 23, 242, 22, 89, 198, 0, 91, 212, 107, 31, 4, 248, 196, 231, 55, 182, 104, 132, 7, 157, 131, 23, 147, 199, 170, 66, 117, 129, 65, 119, 179, 97, 120, 92, 69, 73, 89, 90, 236, 34, 89, 86, 229, 119, 101, 211, 160, 62, 147, 99, 236, 221, 236, 121, 72, 52, 233, 73, 52, 120, 198, 111, 113, 228, 149, 92, 180, 124, 90, 188, 44, 49, 134, 164, 60, 26, 152, 62, 133, 200, 73, 103, 150, 92, 156, 44, 221, 209, 44, 222, 81, 140, 60, 2, 29, 234, 145, 148, 242, 5, 56, 20, 69, 81, 20, 69, 241, 119, 242, 143, 241, 2, 28, 112, 171, 168];
    let mut raw=[0u8;3*4096];
    raw[..4].copy_from_slice(&((2u32<<8)|1).to_be_bytes());
    raw[8192..8196].copy_from_slice(&((stream.len()+1)as u32).to_be_bytes());
    raw[8196]=2;raw[8197..8197+stream.len()].copy_from_slice(stream);
    let r=Region::parse(std::hint::black_box(&raw),0,0).unwrap();
    let rec=r.chunk(0,0).unwrap();let nbt=decode_record(&rec,8192).unwrap();
    let chunk=parse_chunk(&nbt,0,0).unwrap();let builtin=Builtins::new().unwrap();
    let imported=import_section(&chunk,0,&builtin).unwrap();
    assert_eq!(imported.palette_len(),2);
    assert_eq!(imported.coverage().exact_builtin_cells,2048);
    assert_eq!(imported.coverage().unsupported_cells,2048);
    assert_eq!(imported.at(0).unwrap().name(),"minecraft:stone");
    match imported.at(0).unwrap().mapping(){Mapping::ExactBuiltin(id)=>assert_eq!(id.raw(),3),_=>panic!("known mapping")}
    assert_eq!(imported.at(1).unwrap().name(),"example:unsupported");
    assert_eq!(imported.at(1).unwrap().mapping(),Mapping::Unsupported);
    assert_eq!(imported.packed_indices().len(),512);
    for claims in [false,true]{
        let encoded=anvil_typed_import::codec::encode(&imported,claims).unwrap();
        let roundtrip=anvil_typed_import::codec::decode(&encoded,&builtin).unwrap();
        assert_eq!(roundtrip.claims_included(),claims);
        let s=roundtrip.section();assert_eq!(s.section_fingerprint(),imported.section_fingerprint());
        for i in 0..4096{
            let a=imported.at(i).unwrap();let b=s.at(i).unwrap();
            assert_eq!(a.identity_key(),b.identity_key());assert_eq!(a.mapping(),b.mapping());
        }
        assert_eq!(anvil_typed_import::codec::encode(s,claims).unwrap(),encoded);
    }
    println!("bounded region/inflate/NBT/typed exchange link probe ok");
}
