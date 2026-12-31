use anvil_container::Codec;
fn main(){
    let stream: &[u8]=&[120,156,203,47,202,76,207,204,75,204,81,200,201,204,203,86,40,40,202,79,74,5,0,74,185,7,92];
    let data=anvil_inflate::decode_payload(Codec::Zlib,std::hint::black_box(stream),128).expect("inflate link probe");
    assert_eq!(&*data,b"original link probe");
    println!("bounded zlib link probe ok");
}
