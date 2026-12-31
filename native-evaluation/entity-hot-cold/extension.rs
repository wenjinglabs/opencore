// SPDX-License-Identifier: Apache-2.0
// Appended to frozen original synthetic entity-layout source.
#[repr(C)]#[derive(Clone,Copy)]
struct Hot {x:i32,y:i32,z:i32,vx:i32,vy:i32,vz:i32,age:u32,grounded:u8}
pub struct HotCold{hot:Vec<Hot>,cold:Vec<Cold>}
impl HotCold{
    pub fn from_entities(data:&[Entity])->Result<Self,&'static str>{
        check(data)?;let hot=data.iter().map(|e|Hot{x:e.x,y:e.y,z:e.z,vx:e.vx,vy:e.vy,vz:e.vz,age:e.age,grounded:e.grounded}).collect();
        let cold=data.iter().map(|e|e.cold).collect();Ok(Self{hot,cold})
    }
    pub fn len(&self)->usize{self.hot.len()}
    pub fn entity(&self,i:usize)->Option<Entity>{let e=self.hot.get(i)?;Some(Entity{x:e.x,y:e.y,z:e.z,vx:e.vx,vy:e.vy,vz:e.vz,age:e.age,grounded:e.grounded,cold:self.cold[i]})}
    pub fn cold(&self,i:usize)->Option<Cold>{self.cold.get(i).copied()}
    pub fn reset(&mut self,base:&Self)->Result<(),&'static str>{if self.len()!=base.len(){return Err("entity_count")}self.hot.copy_from_slice(&base.hot);self.cold.copy_from_slice(&base.cold);Ok(())}
    pub fn payloads(&self)->(usize,usize){(self.hot.capacity()*size_of::<Hot>(),self.cold.capacity()*size_of::<Cold>())}
    #[inline(never)]pub fn step(&mut self){for e in &mut self.hot{let g=e.grounded;horizontal(&mut e.x,&mut e.vx,g);horizontal(&mut e.z,&mut e.vz,g);vertical(&mut e.y,&mut e.vy,&mut e.grounded);e.age=e.age.saturating_add(1);}}
}
