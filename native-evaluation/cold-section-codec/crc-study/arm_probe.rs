#![allow(dead_code)]
#[path="portable.rs"]mod portable;
#[path="arm.rs"]mod arm;
#[unsafe(no_mangle)]
pub extern "C" fn crc_study_link_probe(n:u32)->u32{
    // Only local buffer: keeps guarded feature path and fallback reachable.
    let b=[n as u8;64];arm::checked(std::hint::black_box(&b),portable::four)
}
