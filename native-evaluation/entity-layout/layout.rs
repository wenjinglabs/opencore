//! Original synthetic fixed-step entity layout experiment, not Minecraft
//! physics. Integer per-tick units; every test/update uses the same rules.
pub const MAX_ENTITIES:usize=262_144;
pub const TICKS:usize=20;
const BOUND:i32=1_000_000;
const SPEED:i32=2048;
const GRAVITY:i32=8;
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Cold{
    pub id:u32,pub owner:u32,pub kind:u16,pub variant:u16,pub flags:u32,pub tag:u64,
}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Entity{
    pub x:i32,pub y:i32,pub z:i32,pub vx:i32,pub vy:i32,pub vz:i32,
    pub age:u32,pub grounded:u8,pub cold:Cold,
}
fn valid(e:&Entity)->bool{
    (-BOUND..=BOUND).contains(&e.x)&&(0..=BOUND).contains(&e.y)&&(-BOUND..=BOUND).contains(&e.z)
        &&[e.vx,e.vy,e.vz].iter().all(|v|(-SPEED..=SPEED).contains(v))&&e.grounded<=1
        &&(e.grounded==0||(e.y==0&&e.vy==0))
}
fn check(data:&[Entity])->Result<(),&'static str>{
    if data.len()>MAX_ENTITIES{return Err("entity_count")}
    if data.iter().any(|e|!valid(e)){return Err("invalid_entity")}
    Ok(())
}
#[inline]fn horizontal(p:&mut i32,v:&mut i32,grounded:u8){
    // Fixed rational drag, truncation toward zero; value products bounded.
    let drag=if grounded!=0{224}else{250};
    *v=(*v*drag)/256;
    let next=*p+*v;
    *p=next.clamp(-BOUND,BOUND);
    if next!=*p{*v=0;}
}
#[inline]fn vertical(y:&mut i32,vy:&mut i32,grounded:&mut u8){
    if *grounded!=0{*vy=0;return;}
    *vy=(*vy-GRAVITY).max(-SPEED);
    let next=*y+*vy;
    if next<=0{*y=0;*vy=0;*grounded=1;}
    else if next>BOUND{*y=BOUND;*vy=0;*grounded=0;}
    else{*y=next;*grounded=0;}
}
pub struct AoS{data:Vec<Entity>}
impl AoS{
    pub fn from_entities(data:&[Entity])->Result<Self,&'static str>{check(data)?;Ok(Self{data:data.to_vec()})}
    pub fn entities(&self)->&[Entity]{&self.data}
    pub fn reset(&mut self,base:&Self)->Result<(),&'static str>{if self.data.len()!=base.data.len(){return Err("entity_count")};self.data.copy_from_slice(&base.data);Ok(())}
    pub fn capacity_bytes(&self)->usize{self.data.capacity()*size_of::<Entity>()}
    #[inline(never)]pub fn step(&mut self){
        for e in &mut self.data{
            let g=e.grounded;
            horizontal(&mut e.x,&mut e.vx,g);horizontal(&mut e.z,&mut e.vz,g);
            vertical(&mut e.y,&mut e.vy,&mut e.grounded);e.age=e.age.saturating_add(1);
        }
    }
}
pub struct SoA{
    x:Vec<i32>,y:Vec<i32>,z:Vec<i32>,vx:Vec<i32>,vy:Vec<i32>,vz:Vec<i32>,
    age:Vec<u32>,grounded:Vec<u8>,cold:Vec<Cold>,
}
impl SoA{
    pub fn from_entities(data:&[Entity])->Result<Self,&'static str>{
        check(data)?;
        Ok(Self{x:data.iter().map(|e|e.x).collect(),y:data.iter().map(|e|e.y).collect(),z:data.iter().map(|e|e.z).collect(),
            vx:data.iter().map(|e|e.vx).collect(),vy:data.iter().map(|e|e.vy).collect(),vz:data.iter().map(|e|e.vz).collect(),
            age:data.iter().map(|e|e.age).collect(),grounded:data.iter().map(|e|e.grounded).collect(),cold:data.iter().map(|e|e.cold).collect()})
    }
    pub fn len(&self)->usize{self.x.len()}
    pub fn entity(&self,i:usize)->Option<Entity>{
        if i>=self.len(){return None}
        Some(Entity{x:self.x[i],y:self.y[i],z:self.z[i],vx:self.vx[i],vy:self.vy[i],vz:self.vz[i],age:self.age[i],grounded:self.grounded[i],cold:self.cold[i]})
    }
    pub fn reset(&mut self,b:&Self)->Result<(),&'static str>{
        if self.len()!=b.len(){return Err("entity_count")}
        self.x.copy_from_slice(&b.x);self.y.copy_from_slice(&b.y);self.z.copy_from_slice(&b.z);
        self.vx.copy_from_slice(&b.vx);self.vy.copy_from_slice(&b.vy);self.vz.copy_from_slice(&b.vz);
        self.age.copy_from_slice(&b.age);self.grounded.copy_from_slice(&b.grounded);self.cold.copy_from_slice(&b.cold);Ok(())
    }
    pub fn capacity_bytes(&self)->usize{
        (self.x.capacity()+self.y.capacity()+self.z.capacity()+self.vx.capacity()+self.vy.capacity()+self.vz.capacity())*size_of::<i32>()
            +self.age.capacity()*size_of::<u32>()+self.grounded.capacity()*size_of::<u8>()+self.cold.capacity()*size_of::<Cold>()
    }
    #[inline(never)]pub fn step_fused(&mut self){
        for i in 0..self.x.len(){
            let g=self.grounded[i];
            horizontal(&mut self.x[i],&mut self.vx[i],g);horizontal(&mut self.z[i],&mut self.vz[i],g);
            vertical(&mut self.y[i],&mut self.vy[i],&mut self.grounded[i]);
            self.age[i]=self.age[i].saturating_add(1);
        }
    }
    #[inline(never)]pub fn step_split(&mut self){
        // Both horizontal passes consume the old grounded flag, before
        // vertical motion changes it. Preserve exact fused step semantics.
        for ((p,v),&g) in self.x.iter_mut().zip(&mut self.vx).zip(&self.grounded){horizontal(p,v,g);}
        for ((p,v),&g) in self.z.iter_mut().zip(&mut self.vz).zip(&self.grounded){horizontal(p,v,g);}
        for ((p,v),g) in self.y.iter_mut().zip(&mut self.vy).zip(&mut self.grounded){vertical(p,v,g);}
        for a in &mut self.age{*a=a.saturating_add(1);}
    }
}
/// Deterministic synthetic inputs. kind: 0 airborne, 1 mixed, 2 grounded.
/// No data from game files, runtime constants, or proprietary assets.
pub fn fixture(n:usize,kind:u8,seed:u64)->Vec<Entity>{
    assert!(n<=MAX_ENTITIES&&kind<=2);
    let mut r=seed|1;
    let mut rand=||{r^=r<<13;r^=r>>7;r^=r<<17;r};
    (0..n).map(|i|{
        let u=rand();let v=rand();let g=kind==2||(kind==1&&i%3==0);
        let y=if g{0}else if kind==1&&i%3==1{1+(u%200)as i32}else{50_000+(u%50_000)as i32};
        Entity{x:(u%200001)as i32-100000,y,z:(v%200001)as i32-100000,
            vx:((u>>18)%513)as i32-256,vy:if g{0}else{((v>>20)%257)as i32-128},vz:((v>>30)%513)as i32-256,
            age:(u>>32)as u32,grounded:u8::from(g),cold:Cold{id:i as u32,owner:u as u32,kind:(v&7)as u16,variant:(v>>8)as u16,flags:(v>>16)as u32,tag:v}}
    }).collect()
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_every_step(){
        for n in [0,1,17,257,4096]{
            for kind in 0..=2{
                let f=fixture(n,kind,331);let mut a=AoS::from_entities(&f).unwrap();let mut b=SoA::from_entities(&f).unwrap();let mut c=SoA::from_entities(&f).unwrap();
                for _ in 0..TICKS{
                    a.step();b.step_fused();c.step_split();
                    for (i,&e) in a.entities().iter().enumerate(){assert_eq!(Some(e),b.entity(i));assert_eq!(Some(e),c.entity(i));assert_eq!(e.cold,f[i].cold);assert!(valid(&e));}
                }
            }
        }
    }
    #[test]fn boundaries_grounded_and_age(){
        let mut f=fixture(4,0,1);f[0].x=BOUND-1;f[0].vx=SPEED;f[0].z=-BOUND+1;f[0].vz=-SPEED;
        f[0].y=1;f[0].vy=-SPEED;f[0].age=u32::MAX;
        f[1].y=BOUND-1;f[1].vy=SPEED;f[2].y=0;f[2].vy=5;
        let mut a=AoS::from_entities(&f).unwrap();let mut b=SoA::from_entities(&f).unwrap();
        a.step();b.step_split();for (i,&e) in a.entities().iter().enumerate(){assert_eq!(Some(e),b.entity(i));}
        let e=a.entities()[0];assert_eq!((e.x,e.vx,e.z,e.vz,e.y,e.vy,e.grounded,e.age),(BOUND,0,-BOUND,0,0,0,1,u32::MAX));
        assert_eq!(a.entities()[1].y,BOUND);assert_eq!(a.entities()[1].vy,0);
    }
    #[test]fn bounded_reset_and_access(){
        let a=AoS::from_entities(&fixture(2,0,1)).unwrap();let b=SoA::from_entities(a.entities()).unwrap();
        let mut aa=AoS::from_entities(&fixture(1,0,2)).unwrap();let mut bb=SoA::from_entities(aa.entities()).unwrap();
        let before=aa.entities()[0];assert_eq!(aa.reset(&a),Err("entity_count"));assert_eq!(bb.reset(&b),Err("entity_count"));
        assert_eq!(aa.entities()[0],before);assert_eq!(bb.entity(0),Some(before));assert_eq!(bb.entity(1),None);
    }
    #[test]fn malformed_inputs_reject(){
        let mut f=fixture(1,0,1);f[0].vx=i32::MAX;assert!(AoS::from_entities(&f).is_err());assert!(SoA::from_entities(&f).is_err());
        f[0].vx=0;f[0].grounded=2;assert!(AoS::from_entities(&f).is_err());assert!(SoA::from_entities(&f).is_err());
    }
}
