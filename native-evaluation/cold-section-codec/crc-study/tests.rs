#![allow(dead_code)]
#[path="portable.rs"]mod portable;
#[path="arm.rs"]mod arm;
#[test]fn every_length_every_alignment_and_known(){
    assert_eq!(portable::bitwise(b"123456789"),0xcbf43926);
    assert_eq!(portable::byte(b"123456789"),0xcbf43926);
    assert_eq!(portable::four(b"123456789"),0xcbf43926);
    assert_eq!(portable::eight(b"123456789"),0xcbf43926);
    let mut x=0x1234_5678u32;let mut buf=vec![0u8;8300];
    for v in &mut buf{x^=x<<13;x^=x>>17;x^=x<<5;*v=x as u8;}
    // Every valid MCC1 length domain and every offset mod8. Independent
    // bitwise oracle (slow; optimized build).
    for off in 0..8{for len in 0..=8252{
        let b=&buf[off..off+len];let want=portable::bitwise(b);
        assert_eq!(portable::byte(b),want);assert_eq!(portable::four(b),want);assert_eq!(portable::eight(b),want);
        assert_eq!(arm::checked(b,portable::byte),want);
    }}
}
#[test]fn arbitrary_patterns_and_unaligned_crc_residue(){
    for pattern in [0u8,1,0x55,0xaa,0xff]{
        let b=vec![pattern;8260];
        for off in 0..8{for n in [0usize,1,2,3,4,5,7,8,9,15,16,17,31,32,33,59,60,61,62,512,1024,2048,4096,8248,8252]{
            let x=&b[off..off+n];let c=portable::bitwise(x);
            let mut v=x.to_vec();v.extend_from_slice(&c.to_le_bytes());
            // Reflected IEEE CRC of data+little-endian CRC is fixed residue.
            assert_eq!(portable::byte(&v),0x2144df1c);
            assert_eq!(portable::four(&v),0x2144df1c);
            assert_eq!(portable::eight(&v),0x2144df1c);
            assert_eq!(arm::checked(&v,portable::four),0x2144df1c);
        }}
    }
}
