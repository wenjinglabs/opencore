// SPDX-License-Identifier: Apache-2.0
//! IEEE CRC-32/ISO-HDLC only; never SSE4.2/CRC32C. Portable slicing-by-four
//! selected by full cold encode/reopen host A/B, optional AArch64 CRC guarded
//! at runtime. Not integrated into the active world engine.
const fn make()->[[u32;256];4]{
    let mut t=[[0;256];4];let mut i=0;
    while i<256{
        let mut s=i as u32;let mut k=0;while k<8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1));k+=1}
        t[0][i]=s;i+=1;
    }
    let mut row=1;
    while row<4{i=0;while i<256{let s=t[row-1][i];t[row][i]=(s>>8)^t[0][(s&255)as usize];i+=1}row+=1}
    t
}
static TABLE:[[u32;256];4]=make();
pub(crate) fn portable(b:&[u8])->u32{
    let mut s=!0u32;let mut chunks=b.chunks_exact(4);
    for x in &mut chunks{
        let v=s^u32::from_le_bytes(x.try_into().unwrap());
        s=TABLE[3][(v&255)as usize]^TABLE[2][((v>>8)&255)as usize]^TABLE[1][((v>>16)&255)as usize]^TABLE[0][(v>>24)as usize];
    }
    for &v in chunks.remainder(){s=(s>>8)^TABLE[0][((s as u8)^v)as usize]}
    !s
}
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
pub(crate) fn checksum(b:&[u8])->u32{
    #[cfg(target_arch="aarch64")]
    if std::arch::is_aarch64_feature_detected!("crc"){
        // SAFETY: this specific feature is detected on the running CPU;
        // no crate/global target feature, all reads use bounded slices.
        // Explicit LE integer conversion matches least-significant-byte-first
        // reflected IEEE instruction semantics on every input alignment.
        return unsafe{hardware(b)}
    }
    portable(b)
}
#[cfg(test)]
mod tests{
    use super::*;
    fn oracle(b:&[u8])->u32{let mut s=!0u32;for &v in b{s^=u32::from(v);for _ in 0..8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1))}}!s}
    #[test]fn selected_known_all_lengths_alignment_and_fallback(){
        let mut x=0x1234_5678u32;let mut buf=vec![0;8260];
        for b in &mut buf{x^=x<<13;x^=x>>17;x^=x<<5;*b=x as u8;}
        assert_eq!(checksum(b"123456789"),0xcbf43926);
        for off in 0..8{for n in 0..=8252{
            let b=&buf[off..off+n];let c=oracle(b);
            assert_eq!(portable(b),c);assert_eq!(checksum(b),c);
        }}
    }
}
