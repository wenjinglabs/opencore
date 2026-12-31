// SPDX-License-Identifier: Apache-2.0
//! Immutable cold-only 16^3 typed u16 section codec. No hot packed writes,
//! save-format replacement, game assets or foreign code.
#[allow(dead_code)]#[path="../state-registry-v2/registry.rs"]pub mod registry;
use registry::{Registry,Section,EXTENSION_START,MAX_EXTENSIONS,REGISTRY_VERSION};
pub const CELLS:usize=4096;
pub const HEADER:usize=56;
pub const MAX_BYTES:usize=HEADER+CELLS*2+4;
const DOMAIN:usize=EXTENSION_START as usize+MAX_EXTENSIONS;
const WORDS:usize=DOMAIN.div_ceil(64);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Length,Header,Origin,RegistryMismatch,Checksum,UnknownCode,Palette,Index,NonCanonical}
type R<T>=Result<T,Error>;
fn origin_ok(o:[i32;3])->bool{o.iter().all(|&v|(-30_000_000..=30_000_000).contains(&v)&&v%16==0)}
fn mode(n:usize)->u8{match n{1=>0,2=>1,3..=4=>2,5..=16=>4,17..=256=>8,_=>16}}
fn exact_size(w:u8,n:usize)->Option<usize>{
    let valid=match w{0=>n==1,1=>n==2,2=>matches!(n,3..=4),4=>matches!(n,5..=16),8=>matches!(n,17..=256),16=>n==0,_=>false};
    valid.then_some(HEADER+2*n+CELLS*w as usize/8+4)
}
fn code(p:&[u8])->u16{u16::from_le_bytes([p[0],p[1]])}
fn insert(bits:&mut [u64;WORDS],raw:u16)->bool{
    let n=raw as usize;let mask=1u64<<(n%64);let was=bits[n/64]&mask!=0;bits[n/64]|=mask;!was
}
const fn make_crc()->[u32;256]{
    let mut a=[0;256];let mut i=0;
    while i<256{let mut s=i as u32;let mut k=0;while k<8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1));k+=1}a[i]=s;i+=1}a
}
static CRC:[u32;256]=make_crc();
pub(crate) fn crc32(b:&[u8])->u32{let mut s=!0u32;for &v in b{s=(s>>8)^CRC[((s as u8)^v)as usize]}!s}
/// Prefer fill + patch only when a repeated lane byte covers >=7/8 packed
/// bytes and >=7/8 full 8-byte words. Palette order remains sorted stable
/// raw IDs; dominant may be nonzero.
fn dominant(w:u8,data:&[u8])->Option<u8>{
    if !matches!(w,1|2|4|8){return None}
    let mut counts=[0u16;256];for &b in data{counts[b as usize]+=1}
    let lanes=8/w;
    let mut best=None;
    for i in 0..(1usize<<w){
        let mut b=0u8;for k in 0..lanes{b|=(i as u8)<<(w*k);}
        if usize::from(counts[b as usize])*8>=data.len()*7{
            let same=u64::from_ne_bytes([b;8]);
            let words=data.chunks_exact(8).filter(|p|u64::from_ne_bytes((*p).try_into().unwrap())==same).count();
            if words*8>=data.len()/8*7{best=Some(b);break}
        }
    }
    best
}
/// Immutable exact-length encoded snapshot; only checked construction. Wire
/// contains registry fp and aligned origin. Decode has no heap allocation.
pub struct ColdSection{bytes:Box<[u8]>,dominant:Option<u8>}
impl ColdSection{
    /// Explicit registry-scoped source identity is required; raw IDs are
    /// never reinterpreted across differing registry fingerprints.
    pub fn encode(reg:&Registry,source:[u8;32],origin:[i32;3],cells:&[u16;CELLS])->R<Self>{
        if reg.fingerprint()!=source{return Err(Error::RegistryMismatch)}
        if !origin_ok(origin){return Err(Error::Origin)}
        let mut seen=[0u64;WORDS];let mut count=0;
        for &raw in cells{
            if reg.from_raw(raw).is_none(){return Err(Error::UnknownCode)}
            count+=usize::from(insert(&mut seen,raw));
        }
        let w=mode(count);let n=if w==16{0}else{count};
        let mut b=Vec::with_capacity(exact_size(w,n).unwrap());
        b.extend_from_slice(b"MCC1");b.extend_from_slice(&[1,REGISTRY_VERSION,w,0]);
        b.extend_from_slice(&source);for x in origin{b.extend_from_slice(&x.to_le_bytes())}
        b.extend_from_slice(&(n as u16).to_le_bytes());b.extend_from_slice(&[0,0]);
        if w==16{
            for &raw in cells{b.extend_from_slice(&raw.to_le_bytes())}
        }else{
            // Direct bounded raw->local index, sorted canonical palette. No
            // quadratic palette search and no large untrusted allocation.
            let mut local=[0u8;DOMAIN];let mut next=0;
            for (word,&bits) in seen.iter().enumerate(){
                let mut x=bits;
                while x!=0{let bit=x.trailing_zeros()as usize;x&=x-1;let raw=word*64+bit;
                    local[raw]=next as u8;next+=1;b.extend_from_slice(&(raw as u16).to_le_bytes());
                }
            }
            if w!=0{
                let lanes=8/w as usize;
                for chunk in cells.chunks_exact(lanes){
                    let mut byte=0;for (i,&raw) in chunk.iter().enumerate(){byte|=local[raw as usize]<<(i*w as usize)}
                    b.push(byte);
                }
            }
        }
        let dom=dominant(w,&b[HEADER+2*n..]);
        let crc=crc32(&b);b.extend_from_slice(&crc.to_le_bytes());
        Ok(Self{bytes:b.into_boxed_slice(),dominant:dom})
    }
    pub fn from_section(reg:&Registry,s:&Section)->R<Self>{
        if s.fingerprint()!=reg.fingerprint(){return Err(Error::RegistryMismatch)}
        let raw=std::array::from_fn(|i|s.cells()[i].raw());
        Self::encode(reg,s.fingerprint(),s.origin(),&raw)
    }
    /// Validate everything before allocating retained bytes. Canonical width,
    /// increasing unique used-only palette, valid local indexes, exact shape.
    pub fn parse(reg:&Registry,b:&[u8])->R<Self>{
        if b.len()<HEADER+4||b.len()>MAX_BYTES{return Err(Error::Length)}
        if &b[..6]!=b"MCC1\x01\x02"||b[7]!=0||b[54..56]!=[0,0]{return Err(Error::Header)}
        let w=b[6];let n=code(&b[52..54])as usize;
        let expected=exact_size(w,n).ok_or(Error::NonCanonical)?;
        if b.len()!=expected{return Err(Error::Length)}
        if b[8..40]!=reg.fingerprint(){return Err(Error::RegistryMismatch)}
        let origin=std::array::from_fn(|i|i32::from_le_bytes(b[40+i*4..44+i*4].try_into().unwrap()));
        if !origin_ok(origin){return Err(Error::Origin)}
        let end=b.len()-4;
        if crc32(&b[..end])!=u32::from_le_bytes(b[end..].try_into().unwrap()){return Err(Error::Checksum)}
        let palette=&b[HEADER..HEADER+2*n];let data=&b[HEADER+2*n..end];
        if w==16{
            let mut seen=[0u64;WORDS];let mut count=0;
            for pair in data.chunks_exact(2){let raw=code(pair);if reg.from_raw(raw).is_none(){return Err(Error::UnknownCode)}count+=usize::from(insert(&mut seen,raw));}
            if count<=256{return Err(Error::NonCanonical)}
        }else{
            let mut prev=None;
            for p in palette.chunks_exact(2){
                let raw=code(p);if reg.from_raw(raw).is_none(){return Err(Error::UnknownCode)}
                if prev.is_some_and(|v|v>=raw){return Err(Error::Palette)}prev=Some(raw);
            }
            if w!=0{
                let mut used=[0u64;4];let mask=(1u16<<w)-1;
                for &byte in data{for lane in 0..8/w{
                    let i=((u16::from(byte)>>(lane*w))&mask)as usize;
                    if i>=n{return Err(Error::Index)}used[i/64]|=1u64<<(i%64);
                }}
                if used.iter().map(|v|v.count_ones()as usize).sum::<usize>()!=n{return Err(Error::NonCanonical)}
            }
        }
        Ok(Self{bytes:b.into(),dominant:dominant(w,data)})
    }
    pub fn bytes(&self)->&[u8]{&self.bytes}
    pub fn backing_bytes(&self)->usize{self.bytes.len()}
    pub fn width(&self)->u8{self.bytes[6]}
    pub fn palette_count(&self)->usize{code(&self.bytes[52..54])as usize}
    pub fn origin(&self)->[i32;3]{std::array::from_fn(|i|i32::from_le_bytes(self.bytes[40+i*4..44+i*4].try_into().unwrap()))}
    pub fn fingerprint(&self)->[u8;32]{self.bytes[8..40].try_into().unwrap()}
    pub fn repeated_byte(&self)->Option<u8>{self.dominant}
    pub fn decode_into(&self,reg:&Registry,out:&mut [u16;CELLS],path:DecodePath)->R<()>{
        if reg.fingerprint()!=self.fingerprint(){return Err(Error::RegistryMismatch)}
        let w=self.width();let n=self.palette_count();let start=HEADER+2*n;
        let b=&self.bytes[start..self.bytes.len()-4];
        if w==16{for(dst,p)in out.iter_mut().zip(b.chunks_exact(2)){*dst=code(p)}return Ok(())}
        let mut p=[0u16;256];
        for(dst,v)in p.iter_mut().zip(self.bytes[HEADER..start].chunks_exact(2)){*dst=code(v)}
        if w==0{out.fill(p[0]);return Ok(())}
        // Palette array full size makes all width-limited indexes safe. Parse
        // and encode already guarantee that every referenced index is valid.
        if path==DecodePath::Adaptive{
            if let Some(d)=self.dominant{
                let mask=(1u16<<w)-1;let lanes=8/w as usize;
                out.fill(p[(u16::from(d)&mask)as usize]);
                let same=u64::from_ne_bytes([d;8]);
                for(chunk,word)in out.chunks_exact_mut(8*lanes).zip(b.chunks_exact(8)){
                    if u64::from_ne_bytes(word.try_into().unwrap())==same{continue}
                    for(dst,&byte)in chunk.chunks_exact_mut(lanes).zip(word){
                        if byte!=d{for(i,x)in dst.iter_mut().enumerate(){*x=p[((u16::from(byte)>>(i*w as usize))&mask)as usize]}}
                    }
                }
                return Ok(())
            }
        }
        match (path,w){
            (DecodePath::Scalar,_)=>{
                let mask=(1u16<<w)-1;let lanes=8/w as usize;
                for(chunk,&byte)in out.chunks_exact_mut(lanes).zip(b){
                    for(i,x)in chunk.iter_mut().enumerate(){*x=p[((u16::from(byte)>>(i*w as usize))&mask)as usize]}
                }
            }
            (_,1)=>{
                let table:[[u16;4];16]=std::array::from_fn(|i|std::array::from_fn(|j|p[(i>>j)&1]));
                for(chunk,&byte)in out.chunks_exact_mut(8).zip(b){
                    chunk[..4].copy_from_slice(&table[(byte&15)as usize]);chunk[4..].copy_from_slice(&table[(byte>>4)as usize]);
                }
            }
            (_,2)=>{
                let table:[[u16;2];16]=std::array::from_fn(|i|[p[i&3],p[i>>2]]);
                for(chunk,&byte)in out.chunks_exact_mut(4).zip(b){
                    chunk[..2].copy_from_slice(&table[(byte&15)as usize]);chunk[2..].copy_from_slice(&table[(byte>>4)as usize]);
                }
            }
            (_,4)=>{for(chunk,&byte)in out.chunks_exact_mut(2).zip(b){chunk[0]=p[(byte&15)as usize];chunk[1]=p[(byte>>4)as usize]}}
            (_,8)=>{for(x,&byte)in out.iter_mut().zip(b){*x=p[byte as usize]}}
            _=>unreachable!(),
        }
        Ok(())
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DecodePath{Scalar,Table,Adaptive}
