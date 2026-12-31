// SPDX-License-Identifier: Apache-2.0
//! Isolated optional hot uniform-or-dense u16 payload. No residency mutation.
#[path="../cold-section-codec/codec.rs"]pub mod codec;
pub use codec::registry::Registry;
use codec::{ColdSection,DecodePath,CELLS,HEADER};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Foreign,Bounds,Unknown,Budget,Revision,Codec}
#[derive(Clone,Copy)]pub struct Code<'r>{registry:&'r Registry,raw:u16}
impl<'r> Code<'r>{pub fn from(registry:&'r Registry,raw:u16)->Result<Self,Error>{
    registry.from_raw(raw).ok_or(Error::Unknown)?;Ok(Self{registry,raw})
}}
enum Cells{Uniform(u16),Dense(Box<[u16;CELLS]>)}
pub enum View<'a>{Uniform(u16),Dense(&'a [u16;CELLS])}
pub struct Hot<'r>{registry:&'r Registry,cells:Cells,revision:u64}
pub struct Dense<'r>{registry:&'r Registry,cells:Box<[u16;CELLS]>,revision:u64}
pub const DENSE_BYTES:usize=CELLS*2;

impl<'r> Hot<'r>{
    pub fn load(registry:&'r Registry,source:&ColdSection)->Result<Self,Error>{
        if registry.fingerprint()!=source.fingerprint(){return Err(Error::Foreign)}
        let cells=if source.width()==0{
            // ColdSection is already fully checked. Width0 canonical format
            // contains exactly one validated u16 at the start of its palette.
            let raw=u16::from_le_bytes(source.bytes()[HEADER..HEADER+2].try_into().map_err(|_|Error::Codec)?);
            registry.from_raw(raw).ok_or(Error::Unknown)?;Cells::Uniform(raw)
        }else{
            let mut out=Box::new([0u16;CELLS]);source.decode_into(registry,&mut out,DecodePath::Adaptive).map_err(|_|Error::Codec)?;
            Cells::Dense(out)
        };
        Ok(Self{registry,cells,revision:1})
    }
    pub fn view(&self)->View<'_>{match &self.cells{Cells::Uniform(x)=>View::Uniform(*x),Cells::Dense(v)=>View::Dense(v)}}
    pub fn backing(&self)->usize{match self.cells{Cells::Uniform(_)=>0,Cells::Dense(_)=>DENSE_BYTES}}
    pub fn revision(&self)->u64{self.revision}
    #[inline]pub fn get(&self,i:usize)->Option<u16>{
        if i>=CELLS{return None}
        Some(match &self.cells{Cells::Uniform(x)=>*x,Cells::Dense(v)=>v[i]})
    }
    pub fn copy_into(&self,out:&mut[u16;CELLS]){match &self.cells{Cells::Uniform(x)=>out.fill(*x),Cells::Dense(v)=>out.copy_from_slice(v.as_ref())}}
    // Byte budget provided by owner. Promotion is atomic; no-op never
    // allocates/increments. No automatic compaction while hot.
    pub fn edit(&mut self,i:usize,code:Code<'r>,promotion_budget:usize)->Result<bool,Error>{
        if !std::ptr::eq(self.registry,code.registry){return Err(Error::Foreign)}
        let old=self.get(i).ok_or(Error::Bounds)?;
        if old==code.raw{return Ok(false)}
        let revision=self.revision.checked_add(1).ok_or(Error::Revision)?;
        match &mut self.cells{
            Cells::Uniform(x)=>{
                if promotion_budget<DENSE_BYTES{return Err(Error::Budget)}
                let mut a=Box::new([*x;CELLS]);a[i]=code.raw;self.cells=Cells::Dense(a);
            },
            Cells::Dense(v)=>v[i]=code.raw,
        }
        self.revision=revision;Ok(true)
    }
    // Explicit cold-boundary action. Representation only, no logical
    // revision or save format change. Dense edits are never implicitly compacted.
    pub fn compact(&mut self)->bool{
        if let Cells::Dense(v)=&self.cells{
            let first=v[0];if v.iter().all(|&x|x==first){self.cells=Cells::Uniform(first);return true}
        }false
    }
}
impl<'r> Dense<'r>{
    pub fn load(registry:&'r Registry,source:&ColdSection)->Result<Self,Error>{
        let mut cells=Box::new([0u16;CELLS]);
        source.decode_into(registry,&mut cells,DecodePath::Adaptive).map_err(|_|Error::Codec)?;
        Ok(Self{registry,cells,revision:1})
    }
    pub fn view(&self)->&[u16;CELLS]{&self.cells}
    pub fn backing(&self)->usize{DENSE_BYTES}
    pub fn revision(&self)->u64{self.revision}
    #[inline]pub fn get(&self,i:usize)->Option<u16>{self.cells.get(i).copied()}
    pub fn copy_into(&self,out:&mut[u16;CELLS]){out.copy_from_slice(self.cells.as_ref())}
    pub fn edit(&mut self,i:usize,code:Code<'r>)->Result<bool,Error>{
        if !std::ptr::eq(self.registry,code.registry){return Err(Error::Foreign)}
        let old=self.cells.get_mut(i).ok_or(Error::Bounds)?;
        if *old==code.raw{return Ok(false)}
        let revision=self.revision.checked_add(1).ok_or(Error::Revision)?;
        *old=code.raw;self.revision=revision;Ok(true)
    }
}
