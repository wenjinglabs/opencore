//! Canonical bounded section exchange, not a world-file writer or gameplay
//! codec. ImportedSection remains read-only; unsupported states are exact.
use super::{Builtins,ImportedSection,Record,Memory,Coverage,UNKNOWN,LIMIT,CELLS,MAX_KEY_BYTES,
    bits_for,pack_get,fingerprints,registry};
use core::fmt;
pub const MAGIC:[u8;4]=*b"ATIS";
pub const VERSION:u8=1;
pub const HEADER_BYTES:usize=64;
pub const MAX_ENCODED_BYTES:usize=HEADER_BYTES+MAX_KEY_BYTES+6*CELLS+12*CELLS/8+4;
const MAX_TEXT:usize=anvil_nbt::MAX_CANONICAL_STRING;
const MAX_PROPS:usize=anvil_nbt::MAX_PROPERTIES;
const MAX_ONE_KEY:usize=4+MAX_TEXT+MAX_PROPS*(4+2*MAX_TEXT);
const CLAIMS:u8=1;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Length,Magic,Version,Flags,RegistryMismatch,Origin,Checksum,Key,PaletteOrder,ClaimMismatch,Index,Allocation}
impl fmt::Display for Error{fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{write!(f,"{self:?}")}}
impl std::error::Error for Error{}
pub struct Decoded{section:ImportedSection,claims:bool}
impl Decoded{
    pub fn section(&self)->&ImportedSection{&self.section}
    pub fn into_section(self)->ImportedSection{self.section}
    pub const fn claims_included(&self)->bool{self.claims}
}
impl fmt::Debug for Decoded{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.debug_struct("Decoded").field("claims",&self.claims).field("section",&self.section).finish()}
}
struct Cursor<'a>{data:&'a[u8],pos:usize}
impl<'a> Cursor<'a>{
    fn new(data:&'a[u8])->Self{Self{data,pos:0}}
    fn take(&mut self,n:usize)->Result<&'a[u8],Error>{
        let end=self.pos.checked_add(n).ok_or(Error::Length)?;
        let out=self.data.get(self.pos..end).ok_or(Error::Length)?;self.pos=end;Ok(out)
    }
    fn byte(&mut self)->Result<u8,Error>{Ok(self.take(1)?[0])}
    fn u16(&mut self)->Result<u16,Error>{Ok(u16::from_be_bytes(self.take(2)?.try_into().map_err(|_|Error::Length)?))}
    fn u32(&mut self)->Result<u32,Error>{Ok(u32::from_be_bytes(self.take(4)?.try_into().map_err(|_|Error::Length)?))}
    fn i32(&mut self)->Result<i32,Error>{Ok(i32::from_be_bytes(self.take(4)?.try_into().map_err(|_|Error::Length)?))}
    fn text(&mut self)->Result<&'a[u8],Error>{let n=self.u16()?as usize;self.take(n)}
    fn end(&self)->Result<(),Error>{if self.pos==self.data.len(){Ok(())}else{Err(Error::Length)}}
}
fn valid_origin(origin:[i32;3])->bool{origin.iter().all(|&v|v%16==0&&v>=-LIMIT&&v<=LIMIT-15)}
fn resource(s:&[u8])->bool{
    if s.is_empty()||s.len()>MAX_TEXT{return false}
    let Some(pos)=s.iter().position(|&v|v==b':')else{return false};
    let part=|v:u8|v.is_ascii_lowercase()||v.is_ascii_digit()||matches!(v,b'.'|b'_'|b'-');
    pos>0&&pos+1<s.len()&&s[..pos].iter().copied().all(part)&&s[pos+1..].iter().copied().all(|v|part(v)||v==b'/')
}
fn printable(v:&[u8])->bool{v.len()<=MAX_TEXT&&v.iter().all(|b|(0x20..=0x7e).contains(b))}
/// Validate an imported-state key without source NBT or a registry lookup.
/// Length framing permits printable delimiter characters in unknown values;
/// strict property order/uniqueness prevents alternate encodings.
fn validate_key(key:&[u8])->Result<(),Error>{
    if !(4..=MAX_ONE_KEY).contains(&key.len()){return Err(Error::Key)}
    let mut c=Cursor::new(key);
    let name=c.text().map_err(|_|Error::Key)?;
    if !resource(name){return Err(Error::Key)}
    let count=c.u16().map_err(|_|Error::Key)?as usize;
    if count>MAX_PROPS{return Err(Error::Key)}
    let mut prev:Option<&[u8]>=None;
    for _ in 0..count{
        let k=c.text().map_err(|_|Error::Key)?;let v=c.text().map_err(|_|Error::Key)?;
        if k.is_empty()||!printable(k)||!printable(v)||prev.is_some_and(|p|p>=k){return Err(Error::Key)}
        prev=Some(k);
    }
    c.end().map_err(|_|Error::Key)
}
fn encoded_len(n:usize,key_bytes:usize,index_bytes:usize,claims:bool)->Result<usize,Error>{
    if !(1..=CELLS).contains(&n)||key_bytes>MAX_KEY_BYTES||index_bytes>12*CELLS/8{return Err(Error::Length)}
    let per=4+2*usize::from(claims);
    HEADER_BYTES.checked_add(n.checked_mul(per).ok_or(Error::Length)?)
        .and_then(|v|v.checked_add(key_bytes)).and_then(|v|v.checked_add(index_bytes)).and_then(|v|v.checked_add(4))
        .filter(|&v|v<=MAX_ENCODED_BYTES).ok_or(Error::Length)
}
fn reserve<T>(v:&mut Vec<T>,n:usize)->Result<(),Error>{v.try_reserve_exact(n).map_err(|_|Error::Allocation)}
fn put_u16(out:&mut Vec<u8>,v:usize){out.extend_from_slice(&(v as u16).to_be_bytes())}
fn put_u32(out:&mut Vec<u8>,v:usize){out.extend_from_slice(&(v as u32).to_be_bytes())}
/// Canonical bytes. The default lean caller should pass false; true includes
/// an auditable exact mapping claim for each key. Claims are never authoritative.
/// Old source palette ordering/count is provenance, not a canonical identity,
/// and is deliberately absent. Decoding reconstructs distinct local count.
pub fn encode(section:&ImportedSection,claims:bool)->Result<Vec<u8>,Error>{
    let n=section.palette_len();let key_bytes=section.arena.len();let index_bytes=section.packed.len();
    if !valid_origin(section.origin){return Err(Error::Origin)}
    let len=encoded_len(n,key_bytes,index_bytes,claims)?;
    if section.bits!=bits_for(n)||index_bytes!=CELLS*section.bits as usize/8{return Err(Error::Length)}
    let mut out=Vec::new();reserve(&mut out,len)?;
    out.extend_from_slice(&MAGIC);out.extend_from_slice(&[VERSION,if claims{CLAIMS}else{0},section.bits,0]);
    out.extend_from_slice(&section.builtin_fingerprint);
    for v in section.origin{out.extend_from_slice(&v.to_be_bytes());}
    put_u16(&mut out,n);put_u16(&mut out,0);put_u32(&mut out,key_bytes);put_u32(&mut out,index_bytes);
    for r in &section.palette{
        let key=r.key(&section.arena);put_u32(&mut out,key.len());out.extend_from_slice(key);
        if claims{out.extend_from_slice(&r.code.to_be_bytes());}
    }
    out.extend_from_slice(&section.packed);
    if out.len()!=len-4{return Err(Error::Length)}
    out.extend_from_slice(&registry::crc32(&out).to_be_bytes());
    Ok(out)
}
/// Strict complete decode of bounded bytes. All framing, CRC, canonical keys,
/// optional claims and every cell index are verified before heap allocation.
/// Shared builtins supply the pinned fingerprint and exact lookup table.
/// This only creates an owned, read-only ImportedSection, never writes files.
pub fn decode(bytes:&[u8],builtins:&Builtins)->Result<Decoded,Error>{
    if !(HEADER_BYTES+8..=MAX_ENCODED_BYTES).contains(&bytes.len()){return Err(Error::Length)}
    let payload_end=bytes.len()-4;
    let expected_crc=u32::from_be_bytes(bytes[payload_end..].try_into().map_err(|_|Error::Length)?);
    let mut c=Cursor::new(&bytes[..payload_end]);
    if c.take(4)?!=MAGIC{return Err(Error::Magic)}
    if c.byte()?!=VERSION{return Err(Error::Version)}
    let flags=c.byte()?;if flags&!CLAIMS!=0{return Err(Error::Flags)}
    let claims=flags==CLAIMS;let bits=c.byte()?;if c.byte()?!=0{return Err(Error::Flags)}
    let builtin_fp=builtins.fingerprint();
    if c.take(32)?!=builtin_fp{return Err(Error::RegistryMismatch)}
    let origin=[c.i32()?,c.i32()?,c.i32()?];
    if !valid_origin(origin){return Err(Error::Origin)}
    let n=c.u16()?as usize;
    if c.u16()?!=0{return Err(Error::Flags)}
    let key_bytes=c.u32()?as usize;let index_bytes=c.u32()?as usize;
    if encoded_len(n,key_bytes,index_bytes,claims)?!=bytes.len(){return Err(Error::Length)}
    if bits!=bits_for(n)||index_bytes!=CELLS*bits as usize/8{return Err(Error::Length)}
    if registry::crc32(&bytes[..payload_end])!=expected_crc{return Err(Error::Checksum)}
    debug_assert_eq!(c.pos,HEADER_BYTES);
    // A fixed 512-byte bitmap suffices to classify all cells before
    // allocating. Recompute the exact codes in the second immutable key
    // pass; no 4096-entry raw-code array or caller-controlled scratch heap.
    let mut known=[0u64;CELLS/64];let mut seen_key_bytes=0usize;let mut previous:Option<&[u8]>=None;let mut known_entries=0;
    for i in 0..n{
        let length=c.u32()?as usize;
        if !(4..=MAX_ONE_KEY).contains(&length){return Err(Error::Key)}
        seen_key_bytes=seen_key_bytes.checked_add(length).filter(|&v|v<=key_bytes).ok_or(Error::Length)?;
        let key=c.take(length)?;validate_key(key)?;
        if previous.is_some_and(|v|v>=key){return Err(Error::PaletteOrder)}
        previous=Some(key);
        let recomputed=builtins.lookup(key).map_or(UNKNOWN,|id|id.raw());
        if claims&&c.u16()?!=recomputed{return Err(Error::ClaimMismatch)}
        if recomputed!=UNKNOWN{known_entries+=1;known[i/64]|=1u64<<(i%64);}
    }
    if seen_key_bytes!=key_bytes{return Err(Error::Length)}
    let packed_src=c.take(index_bytes)?;c.end()?;
    let mut known_cells=0;
    for i in 0..CELLS{
        let local=pack_get(packed_src,bits,i)as usize;
        if local>=n{return Err(Error::Index)}
        if known[local/64]&(1u64<<(local%64))!=0{known_cells+=1;}
    }
    // Entire immutable input validated. Exact requested capacities; no
    // per-property/per-cell allocation or untrusted callback.
    let mut arena=Vec::new();let mut palette=Vec::new();let mut packed=Vec::new();
    reserve(&mut arena,key_bytes)?;reserve(&mut palette,n)?;reserve(&mut packed,index_bytes)?;
    c.pos=HEADER_BYTES;
    for _ in 0..n{
        let len=c.u32()?as usize;let key=c.take(len)?;
        if claims{c.u16()?;}
        let code=builtins.lookup(key).map_or(UNKNOWN,|id|id.raw());
        let start=arena.len()as u32;arena.extend_from_slice(key);
        palette.push(Record{start,end:arena.len()as u32,code});
    }
    packed.extend_from_slice(packed_src);
    let (palette_fingerprint,section_fingerprint)=fingerprints(origin,&palette,&arena,bits,&packed);
    let mut memory=Memory{canonical_bytes:arena.len(),canonical_capacity:arena.capacity(),
        palette_capacity_bytes:palette.capacity()*size_of::<Record>(),packed_bytes:packed.len(),packed_capacity:packed.capacity(),
        scratch_capacity_bytes:0,build_peak_capacity_bytes:0};
    memory.build_peak_capacity_bytes=memory.retained_capacity_bytes();
    let section=ImportedSection{origin,palette,arena,packed,bits,source_entries:n,builtin_fingerprint:builtin_fp,palette_fingerprint,section_fingerprint,
        coverage:Coverage{exact_builtin_cells:known_cells,unsupported_cells:CELLS-known_cells,exact_builtin_entries:known_entries,unsupported_entries:n-known_entries},memory};
    Ok(Decoded{section,claims})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{Mapping,pack_set};
    fn key(name:&[u8],props:&[(&[u8],&[u8])])->Vec<u8>{
        let mut out=Vec::new();put_u16(&mut out,name.len());out.extend_from_slice(name);put_u16(&mut out,props.len());
        for(k,v)in props{put_u16(&mut out,k.len());out.extend_from_slice(k);put_u16(&mut out,v.len());out.extend_from_slice(v);}out
    }
    fn crc(mut b:Vec<u8>)->Vec<u8>{let v=registry::crc32(&b);b.extend_from_slice(&v.to_be_bytes());b}
    fn make(origin:[i32;3],keys:&[Vec<u8>],indices:&[u16],claims:Option<Vec<u16>>,builtins:&Builtins)->Vec<u8>{
        let bits=bits_for(keys.len());let mut packed=vec![0;CELLS*bits as usize/8];
        for(i,v)in indices.iter().enumerate(){pack_set(&mut packed,bits,i,*v);}
        let mut out=Vec::new();out.extend_from_slice(&MAGIC);out.extend_from_slice(&[VERSION,u8::from(claims.is_some()),bits,0]);
        out.extend_from_slice(&builtins.fingerprint());for v in origin{out.extend_from_slice(&v.to_be_bytes());}
        put_u16(&mut out,keys.len());put_u16(&mut out,0);put_u32(&mut out,keys.iter().map(Vec::len).sum());put_u32(&mut out,packed.len());
        for(i,k)in keys.iter().enumerate(){put_u32(&mut out,k.len());out.extend_from_slice(k);if let Some(c)=&claims{put_u16(&mut out,c[i]as usize);}}
        out.extend_from_slice(&packed);crc(out)
    }
    fn repaired(frame:&[u8],at:usize,value:&[u8])->Vec<u8>{let mut b=frame[..frame.len()-4].to_vec();b[at..at+value.len()].copy_from_slice(value);crc(b)}
    #[test]fn exact_generic_lean_and_claimed_storage(){
        let b=Builtins::new().unwrap();let mut keys=vec![key(b"minecraft:air",&[]),key(b"example:air",&[]),key(b"minecraft:air",&[(b"a=b",b"c")]),key(b"minecraft:air",&[(b"a",b"b=c")])];keys.sort();
        let i=(0..CELLS).map(|i|(i%keys.len())as u16).collect::<Vec<_>>();
        let claims=keys.iter().map(|k|b.lookup(k).map_or(UNKNOWN,|v|v.raw())).collect::<Vec<_>>();
        let origin=[-30_000_000,29_999_984,0];let lean=make(origin,&keys,&i,None,&b);let with=make(origin,&keys,&i,Some(claims.clone()),&b);
        assert_eq!(with.len()-lean.len(),2*keys.len());
        let a=decode(&lean,&b).unwrap();let q=decode(&with,&b).unwrap();
        for(d,claimed,raw)in [(&a,false,&lean),(&q,true,&with)]{
            assert_eq!(d.claims_included(),claimed);let s=d.section();assert_eq!(s.origin(),origin);
            for j in 0..CELLS{let state=s.at(j).unwrap();assert_eq!(state.identity_key(),&keys[i[j]as usize]);if claims[i[j]as usize]==UNKNOWN{assert_eq!(state.mapping(),Mapping::Unsupported)}else{assert!(matches!(state.mapping(),Mapping::ExactBuiltin(id) if id.raw()==0));}}
            assert_eq!(s.memory().scratch_capacity_bytes,0);assert_eq!(s.memory().build_peak_capacity_bytes,s.memory().retained_capacity_bytes());
            assert_eq!(s.coverage().unsupported_cells,3072);assert_eq!(encode(s,claimed).unwrap(),*raw);
        }
        assert_eq!(a.section().section_fingerprint(),q.section().section_fingerprint());
        assert_eq!(a.section().palette_fingerprint(),q.section().palette_fingerprint());
    }
    #[test]fn repaired_crc_rejects_forged_mapping_and_identity(){
        let b=Builtins::new().unwrap();let k=key(b"minecraft:air",&[]);let u=key(b"minecraft:future",&[]);
        let mut keys=vec![k.clone(),u.clone()];keys.sort();let i=vec![0;CELLS];let claims=keys.iter().map(|k|b.lookup(k).map_or(UNKNOWN,|id|id.raw())).collect::<Vec<_>>();
        let raw=make([0;3],&keys,&i,Some(claims.clone()),&b);
        let mut wrong=claims.clone();wrong[keys.iter().position(|v|v==&u).unwrap()]=0;
        assert_eq!(decode(&make([0;3],&keys,&i,Some(wrong),&b),&b).unwrap_err(),Error::ClaimMismatch);
        let mut wrong=claims;wrong[keys.iter().position(|v|v==&k).unwrap()]=UNKNOWN;
        assert_eq!(decode(&make([0;3],&keys,&i,Some(wrong),&b),&b).unwrap_err(),Error::ClaimMismatch);
        assert_eq!(decode(&make([0;3],&[k.clone(),k.clone()],&i,None,&b),&b).unwrap_err(),Error::PaletteOrder);
        keys.reverse();assert_eq!(decode(&make([0;3],&keys,&i,None,&b),&b).unwrap_err(),Error::PaletteOrder);
        for bad in [key(b"Bad:x",&[]),key(b"example:x",&[(b"x",b"1"),(b"x",b"2")]),key(b"example:x",&[(b"z",b"1"),(b"a",b"2")]),key(b"example:x",&[(b"\xff",b"v")]),key(b"example:x",&[(b"",b"v")]),key(b"example:x",&[(b"x",b"\xc0\x80")])]{
            assert_eq!(decode(&make([0;3],&[bad],&i,None,&b),&b).unwrap_err(),Error::Key);
        }
        for(at,value,err)in [(4,vec![2],Error::Version),(5,vec![2],Error::Flags),(7,vec![1],Error::Flags),(8,vec![0;32],Error::RegistryMismatch),(40,1i32.to_be_bytes().to_vec(),Error::Origin),(44,30_000_000i32.to_be_bytes().to_vec(),Error::Origin),(52,vec![0,0],Error::Length),(54,vec![0,1],Error::Flags)]{
            assert_eq!(decode(&repaired(&raw,at,&value),&b).unwrap_err(),err);
        }
        let mut bad=raw.clone();bad[HEADER_BYTES+5]^=1;assert_eq!(decode(&bad,&b).unwrap_err(),Error::Checksum);
        for n in 0..raw.len(){assert!(decode(&raw[..n],&b).is_err());}
        let mut bad=raw.clone();bad.push(0);assert!(decode(&bad,&b).is_err());
    }
    #[test]fn packed_bounds_and_uniform_no_heap_index(){
        let b=Builtins::new().unwrap();
        for bits in 0..=12{
            let n=if bits==0{1}else{(1usize<<(bits-1))+1};
            let mut keys=(0..n).map(|i|key(format!("probe:k{i:04}").as_bytes(),&[])).collect::<Vec<_>>();keys.sort();
            let indices=(0..CELLS).map(|i|((i*73+7)%n)as u16).collect::<Vec<_>>();
            let raw=make([0;3],&keys,&indices,None,&b);let d=decode(&raw,&b).unwrap();let s=d.section();assert_eq!(s.bits(),bits);
            for i in 0..CELLS{assert_eq!(s.local_index(i),Some(indices[i]));}
            assert_eq!(s.packed_indices().len(),512*bits as usize);
            if bits==0{assert_eq!(s.memory().packed_capacity,0);}
        }
        let keys=vec![key(b"test:a",&[]),key(b"test:b",&[]),key(b"test:c",&[])];
        let mut i=vec![0;CELLS];i[CELLS-1]=3;
        assert_eq!(decode(&make([0;3],&keys,&i,None,&b),&b).unwrap_err(),Error::Index);
        assert_eq!(decode(&vec![0;MAX_ENCODED_BYTES+1],&b).unwrap_err(),Error::Length);
    }
}
