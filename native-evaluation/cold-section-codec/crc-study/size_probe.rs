#![allow(dead_code)]
#[path="portable.rs"]mod portable;
#[unsafe(no_mangle)]
pub extern "C" fn portable_crc_size_probe(n:u32)->u32{
 let b=[n as u8;64];let b=std::hint::black_box(&b);
 #[cfg(crc4)]{return portable::four(b)}
 #[cfg(crc8)]{return portable::eight(b)}
 #[cfg(not(any(crc4,crc8)))]{portable::byte(b)}
}
