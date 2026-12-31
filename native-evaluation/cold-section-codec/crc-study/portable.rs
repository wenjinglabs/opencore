// SPDX-License-Identifier: Apache-2.0
//! Portable slicing-by-N candidates for the existing IEEE CRC32.
const fn make<const N:usize>()->[[u32;256];N]{
    let mut t=[[0;256];N];let mut i=0;
    while i<256{
        let mut s=i as u32;let mut k=0;while k<8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1));k+=1}
        t[0][i]=s;i+=1;
    }
    let mut row=1;
    while row<N{i=0;while i<256{let s=t[row-1][i];t[row][i]=(s>>8)^t[0][(s&255)as usize];i+=1}row+=1}
    t
}
static ONE:[[u32;256];1]=make();
static FOUR:[[u32;256];4]=make();
static EIGHT:[[u32;256];8]=make();
#[inline(always)]fn tail(mut s:u32,b:&[u8],t:&[u32;256])->u32{for &v in b{s=(s>>8)^t[((s as u8)^v)as usize]}!s}
pub fn byte(b:&[u8])->u32{tail(!0,b,&ONE[0])}
pub fn four(b:&[u8])->u32{
 let mut s=!0u32;let mut chunks=b.chunks_exact(4);
 for x in &mut chunks{
  let v=s^u32::from_le_bytes(x.try_into().unwrap());
  s=FOUR[3][(v&255)as usize]^FOUR[2][((v>>8)&255)as usize]^FOUR[1][((v>>16)&255)as usize]^FOUR[0][(v>>24)as usize];
 }
 tail(s,chunks.remainder(),&FOUR[0])
}
pub fn eight(b:&[u8])->u32{
 let mut s=!0u32;let mut chunks=b.chunks_exact(8);
 for x in &mut chunks{
  let v=u64::from_le_bytes(x.try_into().unwrap())^u64::from(s);
  s=EIGHT[7][(v&255)as usize]^EIGHT[6][((v>>8)&255)as usize]^EIGHT[5][((v>>16)&255)as usize]^EIGHT[4][((v>>24)&255)as usize]^
    EIGHT[3][((v>>32)&255)as usize]^EIGHT[2][((v>>40)&255)as usize]^EIGHT[1][((v>>48)&255)as usize]^EIGHT[0][(v>>56)as usize];
 }
 tail(s,chunks.remainder(),&EIGHT[0])
}
/// Independent bitwise IEEE oracle, intentionally not the candidate path.
#[cfg(test)]pub fn bitwise(b:&[u8])->u32{let mut s=!0u32;for &v in b{s^=u32::from(v);for _ in 0..8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1));}}!s}
