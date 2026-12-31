#![allow(dead_code)]
#[path="../crc.rs"]mod crc;
#[unsafe(no_mangle)]
pub extern "C" fn selected_crc_link_probe(n:u32)->u32{
    let b=[n as u8;64];crc::checksum(std::hint::black_box(&b))
}
