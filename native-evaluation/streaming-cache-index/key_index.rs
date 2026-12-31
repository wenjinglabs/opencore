// SPDX-License-Identifier: Apache-2.0
//! Exact bounded signed cache key->slot index for the original renderer.
//! No hash collision possible within any validated contiguous <=7x7 window.
use crate::{owner::Key,mesh::Signature,section_play::Frame};
pub const CAP:usize=49;
pub trait SigEntry{fn signature(&self)->&Signature;}
impl SigEntry for Signature{fn signature(&self)->&Signature{self}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Frame,Owner,Bounds,Collision,Stale}
type R<T>=Result<T,Error>;
pub struct KeyIndex{
    // 0 empty, 1..=49 exact current Vec position+1.
    slots:[u8;CAP],
    window:u64,
    frame:Option<Frame>,
    radius:u8,
}
#[inline]fn bucket(k:Key)->usize{
    k.x.rem_euclid(7)as usize*7+k.z.rem_euclid(7)as usize
}
fn frame_ok(f:Frame,r:i32)->bool{
    if !(0..=3).contains(&r){return false}
    let c=f.center();
    // Exact radius check, not trusting inconsistent caller extent.
    f.contains(Key{x:c.x-r,z:c.z-r})&&f.contains(Key{x:c.x+r,z:c.z+r})&&
        !f.contains(Key{x:c.x-r-1,z:c.z})&&!f.contains(Key{x:c.x+r+1,z:c.z})&&
        !f.contains(Key{x:c.x,z:c.z-r-1})&&!f.contains(Key{x:c.x,z:c.z+r+1})
}
impl KeyIndex{
    pub fn new()->Self{Self{slots:[0;CAP],window:0,frame:None,radius:0}}
    pub fn bytes(&self)->usize{size_of::<Self>()}
    /// After old entries have been pruned to the actual current frame and
    /// owner, rebuild/revalidate bounded index on any frame/owner/radius
    /// transition. New binding published only after complete success.
    /// Same binding is stable hot path (private cache mutations maintain it).
    pub fn bind<E:SigEntry>(&mut self,f:Frame,r:i32,window:u64,entries:&[E])->R<()>{
        if window==0{return Err(Error::Owner)}
        if !frame_ok(f,r)||entries.len()>(2*r as usize+1).pow(2)||entries.len()>CAP{return Err(Error::Frame)}
        if self.window==window&&self.frame==Some(f)&&usize::from(self.radius)==r as usize{return Ok(())}
        let mut next=[0u8;CAP];
        for(i,e)in entries.iter().enumerate(){
            let s=e.signature();
            if s.center.window!=window{return Err(Error::Owner)}
            if !f.contains(s.center.key){return Err(Error::Frame)}
            let b=bucket(s.center.key);
            if next[b]!=0{return Err(Error::Collision)}
            next[b]=i as u8+1;
        }
        self.slots=next;self.window=window;self.frame=Some(f);self.radius=r as u8;Ok(())
    }
    #[inline]fn check_frame(&self,f:Frame,r:i32,s:&Signature)->R<()>{
        if self.window==0||s.center.window!=self.window{return Err(Error::Owner)}
        if r!=i32::from(self.radius)||self.frame!=Some(f)||!f.contains(s.center.key){return Err(Error::Frame)}
        Ok(())
    }
    /// O(1) grid index, then full exact key/stamp/neighbor/policy signature
    /// check. Stale/colliding slot fails closed, not wrong cache reuse.
    #[inline]pub fn lookup<E:SigEntry>(&self,f:Frame,r:i32,s:&Signature,entries:&[E])->R<Option<usize>>{
        self.check_frame(f,r,s)?;
        let encoded=self.slots[bucket(s.center.key)];
        if encoded==0{return Ok(None)}
        let i=usize::from(encoded-1);
        let e=entries.get(i).ok_or(Error::Stale)?;
        if e.signature().center.key!=s.center.key{return Err(Error::Collision)}
        if e.signature()!=s{return Err(Error::Stale)}
        Ok(Some(i))
    }
    /// Check before caller appends a reserved cache entry; index updated
    /// synchronously with its subsequent infallible Vec push.
    pub fn insert(&mut self,f:Frame,r:i32,s:&Signature,len:usize)->R<()>{
        self.check_frame(f,r,s)?;
        if len>=CAP||len>=(2*r as usize+1).pow(2){return Err(Error::Bounds)}
        let b=bucket(s.center.key);if self.slots[b]!=0{return Err(Error::Collision)}
        self.slots[b]=len as u8+1;Ok(())
    }
    /// Check both entries before mutating either grid slot. Caller then
    /// swap_remove(i) from same Vec, no intervening fallible operation.
    pub fn remove<E:SigEntry>(&mut self,i:usize,entries:&[E])->R<()>{
        let last=entries.len().checked_sub(1).ok_or(Error::Bounds)?;
        let old=entries.get(i).ok_or(Error::Bounds)?.signature();
        let moved=entries.get(last).ok_or(Error::Bounds)?.signature();
        if last>=CAP||old.center.window!=self.window||moved.center.window!=self.window{return Err(Error::Owner)}
        let a=bucket(old.center.key);let b=bucket(moved.center.key);
        if self.slots[a]!=i as u8+1||self.slots[b]!=last as u8+1||i!=last&&a==b{return Err(Error::Stale)}
        self.slots[a]=0;if i!=last{self.slots[b]=i as u8+1;}Ok(())
    }
    pub fn reset(&mut self){*self=Self::new();}
    /// Test-only full exact index rebuild/compare (not timed draw path).
    #[cfg(index_oracle)]
    pub fn verify<E:SigEntry>(&self,f:Frame,r:i32,window:u64,entries:&[E])->R<()>{
        let mut expected=Self::new();expected.bind(f,r,window,entries)?;
        if self.slots!=expected.slots||self.window!=expected.window||self.frame!=expected.frame||self.radius!=expected.radius{return Err(Error::Stale)}
        for(i,e)in entries.iter().enumerate(){if self.lookup(f,r,e.signature(),entries)?!=Some(i){return Err(Error::Stale)}}
        Ok(())
    }
}
