#![allow(dead_code)]
include!("modules.rs");
#[unsafe(no_mangle)]#[inline(never)]
pub fn mcc1_encode(r:&Registry,cells:&[u16;HOT_CELLS])->Result<ColdSection,owner::codec::Error>{
 ColdSection::encode(r,r.fingerprint(),[-30_000_000,-1024,30_000_000],cells)
}
#[unsafe(no_mangle)]#[inline(never)]
pub fn mcc1_reopen(r:&Registry,b:&[u8],out:&mut [u16;HOT_CELLS])->Result<(),owner::codec::Error>{
 #[cfg(not(borrowed))]let x=ColdSection::parse(r,b)?;
 #[cfg(borrowed)]let x=owner::codec::CheckedSection::parse(r,b)?;
 x.decode_into(r,out,DecodePath::Adaptive)
}
#[unsafe(no_mangle)]#[inline(never)]
pub fn mcc1_session(seed:u32)->u64{
 let r=registry(true);let c=CASES[0];let mut s=original::OriginalSession::new(&r,seed,center(c.center),spawn(c.center),PAYLOAD).unwrap();
 let t=s.begin_shift(shift(c.shift)).unwrap();while s.stage_next(t).unwrap(){}s.commit(t).unwrap();digest_session(&s)
}
