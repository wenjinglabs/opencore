// SPDX-License-Identifier: Apache-2.0
//! Exact signed original terrain identity and sparse overlay, no external state.
use crate::{delta::{self,Identity,Limits},owner::{Registry,Key,HOT_CELLS},adapter::ORIGINAL};
include!("generator_hash.rs");
pub fn identity(reg:&Registry,seed:i32,world:[u8;16])->Result<Identity,delta::Error>{
 let mut lines=ORIGINAL.to_vec();lines.push(crate::materials::UNSUPPORTED);
 let canonical=Registry::new(&lines).map_err(|_|delta::Error::Identity)?;
 if canonical.fingerprint()!=reg.fingerprint()||world==[0;16]{return Err(delta::Error::Identity)}
 Ok(Identity{seed,generator:GENERATOR_FINGERPRINT,registry:reg.fingerprint(),world})
}
pub fn base(id:Identity,k:delta::Key)->u8{
 if id.generator!=GENERATOR_FINGERPRINT||!(-1_875_000..=1_875_000).contains(&k.x)||!(-64..=63).contains(&k.y)||!(-1_875_000..=1_875_000).contains(&k.z)||k.cell as usize>=HOT_CELLS{return 255}
 let i=k.cell as usize;
 crate::original::terrain_material(id.seed as u32,k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)
}
pub fn materialized(d:&delta::Delta,k:Key,ids:&[u16;8],out:&mut[u16;HOT_CELLS])->Result<(),delta::Error>{
 let cell=d.materialize(k.x,k.y,k.z,&base)?;
 for(i,v)in cell.into_iter().enumerate(){out[i]=ids[v as usize];}Ok(())
}
pub const MAX_SAVE_WIRE:usize=108+16*delta::MAX_ENTRIES;
pub fn limits(entries:usize)->Result<Limits,delta::Error>{
 if entries>delta::MAX_ENTRIES{return Err(delta::Error::Budget)}
 let backing=entries.checked_mul(std::mem::size_of::<delta::Entry>()).ok_or(delta::Error::Budget)?;
 let wire=108+16*entries;Ok(Limits{entries,peak_backing:(backing*2).max(backing+wire)})
}
pub fn check_limits(l:Limits)->Result<(),delta::Error>{if l.peak_backing<limits(l.entries)?.peak_backing{Err(delta::Error::Budget)}else{Ok(())}}
