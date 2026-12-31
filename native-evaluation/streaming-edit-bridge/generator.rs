// SPDX-License-Identifier: Apache-2.0
//! Exact immutable original generated-world identity and bounded hot materialization.
include!("generator_exact.rs");
use crate::{delta,owner::{Registry,Key,codec::{ColdSection,MAX_BYTES},CELLS},section_play::{self,Frame,Error,ORIGINAL}};
type R<T>=Result<T,Error>;
pub fn identity(reg:&Registry,seed:i32,world:[u8;16])->R<delta::Identity>{
    let canonical=Registry::new(&ORIGINAL)?;
    if canonical.fingerprint()!=reg.fingerprint()||world==[0;16]{return Err(Error::Delta(delta::Error::Identity))}
    Ok(delta::Identity{seed,generator:GENERATOR_FINGERPRINT,registry:reg.fingerprint(),world})
}
pub fn check_identity(reg:&Registry,id:delta::Identity)->R<()>{
    if identity(reg,id.seed,id.world)?!=id{return Err(Error::Delta(delta::Error::Identity))}
    Ok(())
}
/// Sufficient conservative peak backing for any allowed edit growth,
/// canonical encoding and reopening. Caller-owned plan/readback buffers
/// are separately bounded, not charged as free retained Delta memory.
pub fn saveable_limits(entries:usize)->R<delta::Limits>{
    if entries>delta::MAX_ENTRIES{return Err(Error::Delta(delta::Error::Budget))}
    let backing=entries.checked_mul(std::mem::size_of::<delta::Entry>()).ok_or(Error::Budget)?;
    let wire=108usize.checked_add(entries.checked_mul(12).ok_or(Error::Budget)?).ok_or(Error::Budget)?;
    Ok(delta::Limits{entries,peak_backing:backing.checked_add(wire).ok_or(Error::Budget)?.max(backing.checked_mul(2).ok_or(Error::Budget)?)})
}
pub fn check_limits(l:delta::Limits)->R<()>{
    if l.peak_backing<saveable_limits(l.entries)?.peak_backing{return Err(Error::Delta(delta::Error::Budget))}
    Ok(())
}
/// Root SWD1 callback; bound exact original generator, x-fastest then z/y,
/// fixed Y layer0. Invalid compatibility or coordinates return non-approved
/// value and fail root delta validation (never fabricated air).
pub fn base(id:delta::Identity,k:delta::Key)->u8{
    if id.generator!=GENERATOR_FINGERPRINT||k.cell as usize>=CELLS||!(-1_875_000..=1_875_000).contains(&k.x)||!(-1_875_000..=1_875_000).contains(&k.z){return 255}
    let i=k.cell as usize;let x=k.x*16+(i%16)as i32;let y=(i/256)as i32;let z=k.z*16+((i/16)%16)as i32;
    generated_id(id.seed,x,y,z)as u8
}
pub struct Prepared{sections:Vec<(Key,ColdSection)>,bytes:usize}
impl Prepared{
    pub fn refs(&self)->Vec<(Key,&[u8])>{self.sections.iter().map(|(k,v)|(*k,v.bytes())).collect()}
    pub fn count(&self)->usize{self.sections.len()}
    pub fn bytes(&self)->usize{self.bytes}
}
pub fn prepare(reg:&Registry,d:&delta::Delta,old:Option<Frame>,target:Frame,radius:u8)->R<Prepared>{
    if target.layer()!=0||radius!=target.radius()||radius>3||d.identity().registry!=reg.fingerprint()||d.identity().generator!=GENERATOR_FINGERPRINT{return Err(Error::Coordinate)}
    let area=(usize::from(radius)*2+1).pow(2);
    let mut sections=Vec::new();sections.try_reserve_exact(area).map_err(|_|Error::Budget)?;
    let mut ids=[0;8];for (i,line) in ORIGINAL.iter().enumerate(){ids[i]=reg.parse_line(line)?.raw();}
    let c=target.center();let r=i32::from(radius);let mut total=0usize;
    for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{
        let key=Key{x,z};
        if !target.contains(key){return Err(Error::Coordinate)}
        if old.is_some_and(|f|f.contains(key)){continue}
        let material=d.materialize(x,z,&base)?;
        let raw:[u16;CELLS]=std::array::from_fn(|i|ids[material[i]as usize]);
        let o=[x.checked_mul(16).ok_or(Error::Coordinate)?,0,z.checked_mul(16).ok_or(Error::Coordinate)?];
        let enc=ColdSection::encode(reg,reg.fingerprint(),o,&raw)?;
        total=total.checked_add(enc.bytes().len()).ok_or(Error::Budget)?;
        if total>area*MAX_BYTES{return Err(Error::Budget)}
        sections.push((key,enc));
    }}
    Ok(Prepared{sections,bytes:total})
}
