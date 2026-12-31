// SPDX-License-Identifier: Apache-2.0
//! Hardware IEEE CRC32 (not CRC32C), private target-feature boundary.
#[cfg(target_arch="aarch64")]
#[target_feature(enable="crc")]
#[inline(never)]
unsafe fn hardware(b:&[u8])->u32{
    use std::arch::aarch64::{__crc32d,__crc32w,__crc32h,__crc32b};
    let mut s=!0u32;let mut c=b.chunks_exact(8);
    for x in &mut c{s=__crc32d(s,u64::from_le_bytes(x.try_into().unwrap()));}
    let r=c.remainder();let mut i=0;
    if r.len()>=4{s=__crc32w(s,u32::from_le_bytes(r[..4].try_into().unwrap()));i+=4;}
    if r.len()-i>=2{s=__crc32h(s,u16::from_le_bytes(r[i..i+2].try_into().unwrap()));i+=2;}
    if r.len()!=i{s=__crc32b(s,r[i]);}
    !s
}
pub fn checked(b:&[u8],fallback:fn(&[u8])->u32)->u32{
    #[cfg(target_arch="aarch64")]
    if std::arch::is_aarch64_feature_detected!("crc"){
        // SAFETY: local runtime check, only hardware routine compiled with
        // feature, all loads from bounded slices in explicit little-endian.
        return unsafe{hardware(b)}
    }
    fallback(b)
}
