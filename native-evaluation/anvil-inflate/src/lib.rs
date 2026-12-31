//! Bounded strict single-stream decompression of validated Anvil payloads.
//! zlib and gzip via installed zlib C ABI shim; plain payload borrows input.
//! No NBT interpretation, world import, custom codec, game execution or I/O.
use anvil_container::{ChunkRecord, Codec};
use std::{borrow::Cow, ffi::{c_int,c_void}, marker::PhantomData, ptr::NonNull};

pub const MAX_INPUT_BYTES: usize = 255 * 4096 - 5;
pub const MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
const STEP_BYTES: usize = 16 * 1024;
const OPEN_OK:c_int=0;
const MORE:c_int=1;
const DONE:c_int=2;

unsafe extern "C" {
    fn ai_open(codec:u32,input:*const u8,len:usize,limit:usize,state:*mut *mut c_void)->c_int;
    fn ai_step(state:*mut c_void,output:*mut u8,cap:usize,written:*mut usize)->c_int;
    fn ai_close(state:*mut c_void);
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error {
    EmptyInput, InputLimit, InvalidOutputLimit, OutputLimit, UnsupportedCodec,
    Allocation, Initialization, InvalidStream, Truncated, TrailingBytes,
    Dictionary, Boundary,
}
impl core::fmt::Display for Error {
    fn fmt(&self,f:&mut core::fmt::Formatter<'_>)->core::fmt::Result {write!(f,"{self:?}")}
}
impl std::error::Error for Error {}
fn status_error(rc:c_int)->Error {match rc {
    -1=>Error::EmptyInput, -2=>Error::InputLimit,-3=>Error::OutputLimit,
    -4=>Error::UnsupportedCodec,-5=>Error::Allocation,-6=>Error::Initialization,
    -7=>Error::InvalidStream,-8=>Error::Truncated,-9=>Error::TrailingBytes,
    -10=>Error::Dictionary,_=>Error::Boundary,
}}

// Private RAII owner of exactly one initialized C z_stream. Binding the
// input reference lifetime ensures C cannot access it after it is dropped
// or reallocated; this type is not exposed as a raw handle.
struct Inflater<'a> {state:NonNull<c_void>, _input:PhantomData<&'a [u8]>}
impl<'a> Inflater<'a> {
    fn new(codec:Codec,input:&'a [u8],limit:usize)->Result<Self,Error> {
        let mut state=core::ptr::null_mut();
        // SAFETY: input is a nonempty, bounded live immutable slice; state
        // out-param is writable, C only borrows input until ai_close.
        let rc=unsafe{ai_open(u32::from(codec.id()),input.as_ptr(),input.len(),limit,&mut state)};
        if rc!=OPEN_OK {
            // Defensive cleanup if an unexpected C implementation returned
            // a handle alongside failure. Our shim keeps it null on failure.
            if let Some(v)=NonNull::new(state){unsafe{ai_close(v.as_ptr())};}
            return Err(status_error(rc));
        }
        let state=NonNull::new(state).ok_or(Error::Boundary)?;
        Ok(Self{state,_input:PhantomData})
    }
    fn step(&mut self,scratch:&mut [u8])->Result<(usize,bool),Error> {
        let mut written=0usize;
        // SAFETY: sole owner state, initialized mutable writable scratch for
        // this call only, writable written out-param. C clears next_out
        // before returning and never retains our scratch pointer.
        let rc=unsafe{ai_step(self.state.as_ptr(),scratch.as_mut_ptr(),scratch.len(),&mut written)};
        if rc!=MORE&&rc!=DONE{return Err(status_error(rc));}
        if written>scratch.len(){return Err(Error::Boundary);}
        Ok((written,rc==DONE))
    }
}
impl Drop for Inflater<'_> {
    fn drop(&mut self) {
        // SAFETY: only this non-cloneable Rust owner can close its initialized
        // C state, input remains borrowed throughout the owning scope.
        unsafe{ai_close(self.state.as_ptr())};
    }
}

/// Decode a validated borrowed Anvil record with a caller-selected output cap
/// (0..=8 MiB). `Codec::Uncompressed` returns the original borrowed payload.
/// Supports one complete zlib or gzip member; rejects any trailing bytes,
/// concatenated gzip, malformed checksum, dictionary requirement, truncation,
/// and output beyond the cap. No partial data returned on errors.
pub fn decode_record<'a>(record:&ChunkRecord<'a>,limit:usize)->Result<Cow<'a,[u8]>,Error>{
    decode_payload(record.codec,record.payload,limit)
}

/// Same bounded decoding policy for an already framed codec/payload.
/// External/unknown codec flags must be rejected by the region parser; Codec
/// is a closed enum. This function independently enforces input size.
pub fn decode_payload<'a>(codec:Codec,input:&'a[u8],limit:usize)->Result<Cow<'a,[u8]>,Error>{
    if limit>MAX_OUTPUT_BYTES{return Err(Error::InvalidOutputLimit);}
    if input.is_empty(){return Err(Error::EmptyInput);}
    if input.len()>MAX_INPUT_BYTES{return Err(Error::InputLimit);}
    if codec==Codec::Uncompressed{
        if input.len()>limit{return Err(Error::OutputLimit);}
        return Ok(Cow::Borrowed(input));
    }
    let mut inflater=Inflater::new(codec,input,limit)?;
    let mut output=Vec::<u8>::new();
    // Fixed stack scratch; no eager 8MiB allocation. Reserve output in
    // bounded geometric requested increments. Allocator/zlib workspace
    // overhead is separate from the maximum returned output size.
    let mut scratch=[0u8;STEP_BYTES];
    // Each MORE must consume input or produce output (C guard), with an
    // additional Rust-side finite step bound if that contract is violated.
    let mut steps_left=input.len()+limit+1;
    loop {
        if steps_left==0{return Err(Error::Boundary);}
        steps_left-=1;
        let remaining=limit.checked_sub(output.len()).ok_or(Error::Boundary)?;
        let cap=STEP_BYTES.min(remaining+1); // one over-limit detection byte
        let (n,done)=inflater.step(&mut scratch[..cap])?;
        let needed=output.len().checked_add(n).ok_or(Error::OutputLimit)?;
        if needed>limit{return Err(Error::OutputLimit);}
        if needed>output.capacity(){
            let request=limit.min(output.capacity().saturating_mul(2).max(STEP_BYTES).max(needed));
            output.try_reserve_exact(request-output.len()).map_err(|_|Error::Allocation)?;
        }
        output.extend_from_slice(&scratch[..n]);
        if done{return Ok(Cow::Owned(output));}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TEXT: &[u8] = b"anvil framing QA original sample\nanvil framing QA original sample\nanvil framing QA original sample\n";
    const ZLIB: &[u8] = &[120,156,75,204,43,203,204,81,72,43,74,204,205,204,75,87,8,116,84,200,47,202,76,207,204,75,204,81,40,78,204,45,200,73,229,74,164,88,1,0,13,25,35,212];
    const GZIP: &[u8] = &[31,139,8,0,0,0,0,0,2,3,75,204,43,203,204,81,72,43,74,204,205,204,75,87,8,116,84,200,47,202,76,207,204,75,204,81,40,78,204,45,200,73,229,74,164,88,1,0,228,123,218,164,99,0,0,0];
    const EMPTY: &[u8] = &[120,156,3,0,0,0,0,1];
    const DICTIONARY: &[u8] = &[120,187,127,197,9,230,75,196,37,161,80,148,90,144,154,88,146,154,2,0,232,245,13,80];
    #[test] fn exact_stream_and_plain_borrowed(){
        let v=decode_payload(Codec::Zlib,ZLIB,TEXT.len()).unwrap();assert_eq!(&*v,TEXT);assert!(matches!(v,Cow::Owned(_)));
        let v=decode_payload(Codec::Gzip,GZIP,TEXT.len()).unwrap();assert_eq!(&*v,TEXT);
        let v=decode_payload(Codec::Uncompressed,TEXT,TEXT.len()).unwrap();assert_eq!(v.as_ptr(),TEXT.as_ptr());assert!(matches!(v,Cow::Borrowed(_)));
        assert_eq!(&*decode_payload(Codec::Zlib,EMPTY,0).unwrap(),b"" );
    }
    #[test] fn limits_and_truncations(){
        assert_eq!(decode_payload(Codec::Zlib,ZLIB,TEXT.len()-1),Err(Error::OutputLimit));
        assert_eq!(decode_payload(Codec::Gzip,GZIP,0),Err(Error::OutputLimit));
        assert_eq!(decode_payload(Codec::Uncompressed,TEXT,1),Err(Error::OutputLimit));
        assert_eq!(decode_payload(Codec::Zlib,ZLIB,MAX_OUTPUT_BYTES+1),Err(Error::InvalidOutputLimit));
        let huge=vec![0;MAX_INPUT_BYTES+1];assert_eq!(decode_payload(Codec::Zlib,&huge,32),Err(Error::InputLimit));
        for stream in [ZLIB,GZIP]{let codec=if stream==ZLIB{Codec::Zlib}else{Codec::Gzip};for i in 0..stream.len(){assert!(decode_payload(codec,&stream[..i],4096).is_err());}}
    }
    #[test] fn trailing_concat_checksum_dictionary_wrong_codec(){
        let mut z=ZLIB.to_vec();z.push(0);assert_eq!(decode_payload(Codec::Zlib,&z,1024),Err(Error::TrailingBytes));
        let mut g=GZIP.to_vec();g.extend_from_slice(GZIP);assert_eq!(decode_payload(Codec::Gzip,&g,1024),Err(Error::TrailingBytes));
        let mut z=ZLIB.to_vec();let i=z.len()-1;z[i]^=1;assert_eq!(decode_payload(Codec::Zlib,&z,1024),Err(Error::InvalidStream));
        let mut g=GZIP.to_vec();let i=g.len()-8;g[i]^=1;assert_eq!(decode_payload(Codec::Gzip,&g,1024),Err(Error::InvalidStream));
        assert_eq!(decode_payload(Codec::Zlib,DICTIONARY,1024),Err(Error::Dictionary));
        assert!(decode_payload(Codec::Zlib,GZIP,1024).is_err());assert!(decode_payload(Codec::Gzip,ZLIB,1024).is_err());
    }
    #[test] fn validated_record_and_external_rejected_by_container(){
        let mut r=vec![0u8;3*4096];r[..4].copy_from_slice(&((2u32<<8)|1).to_be_bytes());
        r[8192..8196].copy_from_slice(&((ZLIB.len()+1)as u32).to_be_bytes());r[8196]=2;r[8197..8197+ZLIB.len()].copy_from_slice(ZLIB);
        let reg=anvil_container::Region::parse(&r,0,0).unwrap();let rec=reg.chunk(0,0).unwrap();assert_eq!(&*decode_record(&rec,TEXT.len()).unwrap(),TEXT);
        r[8196]=0x82;assert!(matches!(anvil_container::Region::parse(&r,0,0),Err(anvil_container::Error::ExternalChunk{..})));
        r[8196]=4;assert!(matches!(anvil_container::Region::parse(&r,0,0),Err(anvil_container::Error::UnsupportedCodec{..})));
    }
}
