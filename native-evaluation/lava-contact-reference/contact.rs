// SPDX-License-Identifier: Apache-2.0
//! Narrow original sealed horizontal contact kernel. NOT general fluid physics.
#[repr(u8)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Cell { Air, Stone, WaterSource, Obsidian, Cobblestone, Unknown }
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Lava { Source, Level1 }
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub struct Place{pub at:usize,pub lava:Lava}
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Fault{Shape,Count,Order,Outside,State,Unsupported,Conflict}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)] pub struct Products{pub obsidian:usize,pub cobblestone:usize}
/// Row-major X fastest, then Z, then Y. Full grid supplied by caller, no
/// implicit cells or loads. Each dimension 3..64; at most 4,096 operations.
#[derive(Clone,Copy)]pub struct Shape{w:usize,h:usize,d:usize}
impl Shape{
    pub fn new(w:usize,h:usize,d:usize)->Result<Self,Fault>{
        if !(3..=64).contains(&w)||!(3..=64).contains(&h)||!(3..=64).contains(&d){return Err(Fault::Shape)}
        Ok(Self{w,h,d})
    }
    pub fn count(self)->usize{self.w*self.h*self.d}
    pub fn index(self,x:usize,y:usize,z:usize)->Option<usize>{
        if x<self.w&&y<self.h&&z<self.d{Some(x+self.w*z+self.w*self.d*y)}else{None}
    }
    /// Exactly the fixture's two-cell east-facing basin and all ten stone
    /// contacts around it (floor/ceiling for both, west/east ends, north/south).
    fn neighbors(self,i:usize)->Result<(usize,[usize;10]),Fault>{
        if i>=self.count(){return Err(Fault::Outside)}
        let x=i%self.w;let y=i/(self.w*self.d);let z=i/self.w%self.d;
        if x==0||x+2>=self.w||y==0||y+1>=self.h||z==0||z+1>=self.d{return Err(Fault::Outside)}
        let layer=self.w*self.d;let row=self.w;let water=i+1;
        Ok((water,[i-1,water+1,i-layer,i+layer,water-layer,water+layer,i-row,i+row,water-row,water+row]))
    }
}
/// Explicit sorted unique placement operations. A batch is admissible only
/// when each sealed fixture is independent: no target serves as a wall of
/// any other operation. No allocations, queued events or partial commits.
/// Existing target must be stone, east must be exact water source, every
/// other contact exact stone; unsupported states are refused, never Air.
pub fn apply(shape:Shape,cells:&mut[Cell],places:&[Place])->Result<Products,Fault>{
    if cells.len()!=shape.count(){return Err(Fault::Shape)}
    if places.len()>4096{return Err(Fault::Count)}
    if places.windows(2).any(|p|p[0].at>=p[1].at){return Err(Fault::Order)}
    for p in places{
        let (water,walls)=shape.neighbors(p.at)?;
        if cells[p.at]!=Cell::Stone{return Err(Fault::State)}
        if cells[water]!=Cell::WaterSource||walls.iter().any(|&i|cells[i]!=Cell::Stone){return Err(Fault::Unsupported)}
        if walls.iter().any(|&i|places.binary_search_by_key(&i,|q|q.at).is_ok()){return Err(Fault::Conflict)}
    }
    let mut products=Products::default();
    for p in places{
        cells[p.at]=match p.lava{Lava::Source=>{products.obsidian+=1;Cell::Obsidian},Lava::Level1=>{products.cobblestone+=1;Cell::Cobblestone}};
    }
    Ok(products)
}
