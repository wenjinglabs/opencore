// SPDX-License-Identifier: Apache-2.0
//! Bounded original generated-world sparse delta codec. Source only;
//! no disk/MC import/gameplay changes. Identity is exact compatibility
//! binding, not signature or authentication.
#[path="../cold-section-codec/crc.rs"]mod crc;
const HEAD:usize=104;const WIRE:usize=12;
pub const MAX_ENTRIES:usize=16384;pub const CELLS:usize=4096;
const MAX_KEY:i32=1_875_000;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Identity{pub seed:i32,pub generator:[u8;32],pub registry:[u8;32],pub world:[u8;16]}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]pub struct Key{pub x:i32,pub z:i32,pub cell:u16}
impl Key{fn valid(self)->bool{(-MAX_KEY..=MAX_KEY).contains(&self.x)&&(-MAX_KEY..=MAX_KEY).contains(&self.z)&&usize::from(self.cell)<CELLS}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Entry{pub key:Key,pub base:u8,pub value:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Bounds,Identity,State,Stale,Budget,Allocation,Revision,Format,Crc,Order,Base}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Limits{pub entries:usize,pub peak_backing:usize}
pub struct Delta{identity:Identity,revision:u64,entries:Vec<Entry>,limits:Limits}
fn known(v:u8)->bool{v<=7}
fn guard(id:Identity,limits:Limits)->Result<(),Error>{
    if id.generator==[0;32]||id.registry==[0;32]||id.world==[0;16]{return Err(Error::Identity)}
    if limits.entries>MAX_ENTRIES{return Err(Error::Budget)}Ok(())
}
fn bytes(n:usize)->Result<usize,Error>{n.checked_mul(size_of::<Entry>()).ok_or(Error::Budget)}
impl Delta{
    pub fn new(identity:Identity,limits:Limits)->Result<Self,Error>{guard(identity,limits)?;Ok(Self{identity,revision:1,entries:Vec::new(),limits})}
    pub fn identity(&self)->Identity{self.identity}
    pub fn revision(&self)->u64{self.revision}
    pub fn entries(&self)->&[Entry]{&self.entries}
    pub fn backing(&self)->usize{self.entries.capacity()*size_of::<Entry>()}
    fn search(&self,key:Key)->Result<usize,usize>{self.entries.binary_search_by_key(&key,|x|x.key)}
    fn read_base(&self,key:Key,generate:&impl Fn(Identity,Key)->u8)->Result<u8,Error>{
        if !key.valid(){return Err(Error::Bounds)}
        let base=generate(self.identity,key);if !known(base){return Err(Error::Base)}Ok(base)
    }
    pub fn get(&self,key:Key,generate:&impl Fn(Identity,Key)->u8)->Result<u8,Error>{
        let base=self.read_base(key,generate)?;
        match self.search(key){Ok(i)=>{let e=self.entries[i];if e.base!=base{return Err(Error::Base)}Ok(e.value)},Err(_)=>Ok(base)}
    }
    /// Exact expected revision/current state, no logical mutation on
    /// refusal. Returning to base removes delta; no-op no new revision.
    /// Growth preflights old+new requested backing; staged fallible
    /// allocation then actual capacity check before replacing old Vec.
    pub fn edit(&mut self,expected_rev:u64,key:Key,before:u8,value:u8,generate:&impl Fn(Identity,Key)->u8)->Result<bool,Error>{
        if self.revision!=expected_rev{return Err(Error::Stale)}
        if !known(before)||!known(value){return Err(Error::State)}
        let base=self.read_base(key,generate)?;
        let at=self.search(key);
        let current=match at{Ok(i)=>{let e=self.entries[i];if e.base!=base{return Err(Error::Base)}e.value},Err(_)=>base};
        if current!=before{return Err(Error::Stale)}if value==current{return Ok(false)}
        let next=self.revision.checked_add(1).ok_or(Error::Revision)?;
        match at{
            Ok(i)=>{if value==base{self.entries.remove(i);}else{self.entries[i].value=value;}}
            Err(i)=>{
                if self.entries.len()>=self.limits.entries{return Err(Error::Budget)}
                let e=Entry{key,base,value};
                if self.entries.capacity()==self.entries.len(){
                    let target=self.entries.capacity().max(4).saturating_mul(2).max(self.entries.len()+1).min(self.limits.entries);
                    if self.backing().checked_add(bytes(target)?).ok_or(Error::Budget)?>self.limits.peak_backing{return Err(Error::Budget)}
                    let mut v=Vec::new();v.try_reserve_exact(target).map_err(|_|Error::Allocation)?;
                    if v.capacity()>self.limits.entries||self.backing().checked_add(bytes(v.capacity())?).ok_or(Error::Budget)?>self.limits.peak_backing{return Err(Error::Budget)}
                    v.extend_from_slice(&self.entries);v.insert(i,e);self.entries=v;
                }else{self.entries.insert(i,e);}
            }
        }
        self.revision=next;Ok(true)
    }
    /// Generate all cells through bound original generator, then overlay
    /// exact per-section range. No caller-owned mutated section on error.
    pub fn materialize(&self,x:i32,z:i32,generate:&impl Fn(Identity,Key)->u8)->Result<[u8;CELLS],Error>{
        let first=Key{x,z,cell:0};if !first.valid(){return Err(Error::Bounds)}
        let mut out=[0u8;CELLS];
        for (i,v)in out.iter_mut().enumerate(){let base=generate(self.identity,Key{x,z,cell:i as u16});if !known(base){return Err(Error::Base)}*v=base}
        let at=self.entries.partition_point(|e|e.key<first);
        for &e in &self.entries[at..]{
            if (e.key.x,e.key.z)!=(x,z){break}
            let i=e.key.cell as usize;if out[i]!=e.base{return Err(Error::Base)}out[i]=e.value;
        }Ok(out)
    }
    /// Explicit empty release only, doesn't change identity or revision.
    pub fn release_empty(&mut self)->bool{if self.entries.is_empty(){self.entries=Vec::new();true}else{false}}
    /// Exact sorted wire; cap includes simultaneous live entries and
    /// caller-owned output logical bytes, but not allocator overhead.
    pub fn encode(&self,generate:&impl Fn(Identity,Key)->u8)->Result<Vec<u8>,Error>{
        for &e in &self.entries{if self.read_base(e.key,generate)?!=e.base{return Err(Error::Base)}}
        let size=HEAD+self.entries.len()*WIRE+4;
        if self.backing().checked_add(size).ok_or(Error::Budget)?>self.limits.peak_backing{return Err(Error::Budget)}
        let mut out=Vec::new();out.try_reserve_exact(size).map_err(|_|Error::Allocation)?;
        if self.backing().checked_add(out.capacity()).ok_or(Error::Budget)?>self.limits.peak_backing{return Err(Error::Budget)}
        out.extend_from_slice(b"SWD1");out.extend_from_slice(&[1,0,0,0]);
        out.extend_from_slice(&self.identity.seed.to_le_bytes());out.extend_from_slice(&self.identity.generator);out.extend_from_slice(&self.identity.registry);out.extend_from_slice(&self.identity.world);
        out.extend_from_slice(&self.revision.to_le_bytes());out.extend_from_slice(&(self.entries.len()as u32).to_le_bytes());
        debug_assert_eq!(out.len(),HEAD);
        for e in &self.entries{out.extend_from_slice(&e.key.x.to_le_bytes());out.extend_from_slice(&e.key.z.to_le_bytes());out.extend_from_slice(&e.key.cell.to_le_bytes());out.push(e.base);out.push(e.value)}
        out.extend_from_slice(&crc::checksum(&out).to_le_bytes());Ok(out)
    }
    pub fn decode(input:&[u8],identity:Identity,limits:Limits,generate:&impl Fn(Identity,Key)->u8)->Result<Self,Error>{
        guard(identity,limits)?;
        if input.len()<HEAD+4||input.len()>HEAD+MAX_ENTRIES*WIRE+4||&input[..4]!=b"SWD1"||input[4..8]!=[1,0,0,0]{return Err(Error::Format)}
        if i32::from_le_bytes(input[8..12].try_into().unwrap())!=identity.seed||input[12..44]!=identity.generator||input[44..76]!=identity.registry||input[76..92]!=identity.world{return Err(Error::Identity)}
        let revision=u64::from_le_bytes(input[92..100].try_into().unwrap());if revision==0{return Err(Error::Revision)}
        let n=u32::from_le_bytes(input[100..104].try_into().unwrap())as usize;
        if n>limits.entries||input.len()!=HEAD+n*WIRE+4{return Err(Error::Format)}
        if crc::checksum(&input[..input.len()-4])!=u32::from_le_bytes(input[input.len()-4..].try_into().unwrap()){return Err(Error::Crc)}
        let entries=&input[HEAD..input.len()-4];let mut prior=None;
        fn parse(b:&[u8])->Entry{Entry{key:Key{x:i32::from_le_bytes(b[..4].try_into().unwrap()),z:i32::from_le_bytes(b[4..8].try_into().unwrap()),cell:u16::from_le_bytes(b[8..10].try_into().unwrap())},base:b[10],value:b[11]}}
        for b in entries.chunks_exact(WIRE){
            let e=parse(b);if !e.key.valid(){return Err(Error::Bounds)}if !known(e.base)||!known(e.value)||e.base==e.value{return Err(Error::State)}
            if prior.is_some_and(|k|k>=e.key){return Err(Error::Order)}prior=Some(e.key);
            if generate(identity,e.key)!=e.base{return Err(Error::Base)}
        }
        if input.len().checked_add(bytes(n)?).ok_or(Error::Budget)?>limits.peak_backing{return Err(Error::Budget)}
        let mut out=Vec::new();out.try_reserve_exact(n).map_err(|_|Error::Allocation)?;
        if out.capacity()>limits.entries||input.len().checked_add(bytes(out.capacity())?).ok_or(Error::Budget)?>limits.peak_backing{return Err(Error::Budget)}
        out.extend(entries.chunks_exact(WIRE).map(parse));Ok(Self{identity,revision,entries:out,limits})
    }
}

#[cfg(test)]mod tests{
use super::*;use std::collections::BTreeMap;
fn id()->Identity{Identity{seed:2027,generator:[0x31;32],registry:[0x8c;32],world:[0x21;16]}}
fn lim(entries:usize)->Limits{Limits{entries,peak_backing:2*1024*1024}}
fn base(id:Identity,k:Key)->u8{(id.seed.wrapping_add(k.x.wrapping_mul(31)).wrapping_add(k.z.wrapping_mul(7)).wrapping_add(i32::from(k.cell))&7)as u8}
fn repair(b:&mut[u8]){let n=b.len();let sum=crc::checksum(&b[..n-4]);b[n-4..].copy_from_slice(&sum.to_le_bytes())}
#[test]fn exact_wire_and_negative_far(){
    let mut d=Delta::new(id(),lim(100)).unwrap();
    let keys=[Key{x:-MAX_KEY,z:MAX_KEY,cell:4095},Key{x:0,z:-1,cell:0},Key{x:-1,z:0,cell:255}];
    for k in keys{let old=base(id(),k);assert_eq!(d.edit(d.revision(),k,old,(old+1)%8,&base),Ok(true))}
    assert_eq!(d.revision(),4);assert!(d.entries().windows(2).all(|w|w[0].key<w[1].key));
    let data=d.encode(&base).unwrap();assert_eq!(data.len(),HEAD+3*WIRE+4);
    let q=Delta::decode(&data,id(),lim(100),&base).unwrap();assert_eq!(q.entries(),d.entries());assert_eq!(q.revision(),d.revision());assert_eq!(q.encode(&base).unwrap(),data);
    for k in keys{let v=q.materialize(k.x,k.z,&base).unwrap();for i in 0..CELLS{let key=Key{x:k.x,z:k.z,cell:i as u16};let old=base(id(),key);assert_eq!(v[i],if key==k{(old+1)%8}else{old})}}
}
#[test]fn refusal_and_budget_atomic(){
    let mut d=Delta::new(id(),Limits{entries:1,peak_backing:size_of::<Entry>()}).unwrap();
    let k=Key{x:-1,z:0,cell:4};let old=base(id(),k);let new=(old+1)%8;
    let rev=d.revision();assert_eq!(d.edit(rev,k,old,new,&base),Ok(true));let bytes=d.backing();
    let snap=d.entries().to_vec();assert_eq!(d.edit(rev,k,new,old,&base),Err(Error::Stale));assert_eq!(d.edit(d.revision(),k,old,new,&base),Err(Error::Stale));
    assert_eq!(d.edit(d.revision(),Key{cell:5,..k},base(id(),Key{cell:5,..k}),0,&base),Err(Error::Budget));
    assert_eq!(d.edit(d.revision(),k,new,8,&base),Err(Error::State));assert_eq!(d.edit(d.revision(),k,new,old,&|_,_|8),Err(Error::Base));
    assert_eq!(d.entries(),snap);assert_eq!(d.backing(),bytes);assert_eq!(d.revision(),rev+1);
    assert_eq!(d.edit(d.revision(),k,new,new,&base),Ok(false));assert_eq!(d.revision(),rev+1);
    assert!(matches!(d.encode(&base),Err(Error::Budget)));
    assert_eq!(d.edit(d.revision(),k,new,old,&base),Ok(true));assert!(d.entries().is_empty());assert!(d.release_empty());assert_eq!(d.backing(),0);assert_eq!(d.revision(),rev+2);
    let mut d=Delta::new(id(),Limits{entries:16,peak_backing:8*size_of::<Entry>()}).unwrap();
    for i in 0..8{let k=Key{cell:i,..k};let old=base(id(),k);d.edit(d.revision(),k,old,(old+1)%8,&base).unwrap();}
    let k=Key{cell:8,..k};let old=base(id(),k);let snap=d.entries().to_vec();let r=d.revision();assert_eq!(d.edit(r,k,old,(old+1)%8,&base),Err(Error::Budget));assert_eq!(d.entries(),snap);assert_eq!(d.revision(),r);assert_eq!(d.backing(),8*size_of::<Entry>());
}
#[test]fn hostile_wire_and_revision(){
    let mut d=Delta::new(id(),lim(20)).unwrap();let k=Key{x:-2,z:4,cell:10};for i in 0..3{let k=Key{cell:k.cell+i,..k};let old=base(id(),k);d.edit(d.revision(),k,old,(old+1)%8,&base).unwrap();}
    let b=d.encode(&base).unwrap();let mut a=b.clone();a[HEAD+1]^=1;assert!(matches!(Delta::decode(&a,id(),lim(20),&base),Err(Error::Crc)));
    for (pos,value)in [(4,2),(5,1),(HEAD+8,255),(HEAD+9,255),(HEAD+10,9),(HEAD+11,8)]{let mut a=b.clone();a[pos]=value;repair(&mut a);assert!(Delta::decode(&a,id(),lim(20),&base).is_err())}
    let mut dup=b.clone();dup[HEAD+WIRE..HEAD+2*WIRE].copy_from_slice(&b[HEAD..HEAD+WIRE]);repair(&mut dup);assert!(matches!(Delta::decode(&dup,id(),lim(20),&base),Err(Error::Order)));
    let mut reverse=b.clone();reverse[HEAD..HEAD+WIRE].copy_from_slice(&b[HEAD+2*WIRE..HEAD+3*WIRE]);repair(&mut reverse);assert!(matches!(Delta::decode(&reverse,id(),lim(20),&base),Err(Error::Order)));
    assert!(matches!(Delta::decode(&b,Identity{seed:2028,..id()},lim(20),&base),Err(Error::Identity)));assert!(matches!(Delta::decode(&b,Identity{world:[0x22;16],..id()},lim(20),&base),Err(Error::Identity)));
    assert!(matches!(Delta::decode(&b,id(),lim(20),&|id,k|(base(id,k)+1)%8),Err(Error::Base)));
    assert!(matches!(Delta::decode(&b,id(),Limits{entries:20,peak_backing:b.len()+3*size_of::<Entry>()-1},&base),Err(Error::Budget)));
    let mut rev=b.clone();rev[92..100].copy_from_slice(&u64::MAX.to_le_bytes());repair(&mut rev);
    let mut q=Delta::decode(&rev,id(),lim(20),&base).unwrap();let current=q.get(k,&base).unwrap();assert_eq!(q.edit(u64::MAX,k,current,(current+1)%8,&base),Err(Error::Revision));assert_eq!(q.encode(&base).unwrap(),rev);
}
#[test]fn exact_maximum_and_cap(){
    let mut d=Delta::new(id(),lim(MAX_ENTRIES)).unwrap();let key=|i:usize|Key{x:(i/CELLS)as i32-2,z:0,cell:(i%CELLS)as u16};
    for i in 0..MAX_ENTRIES{let k=key(i);let b=base(id(),k);assert_eq!(d.edit(d.revision(),k,b,(b+1)%8,&base),Ok(true))}
    let r=d.revision();let k=key(MAX_ENTRIES);let b=base(id(),k);assert_eq!(d.edit(r,k,b,(b+1)%8,&base),Err(Error::Budget));assert_eq!(d.revision(),r);
    let data=d.encode(&base).unwrap();assert_eq!(data.len(),HEAD+MAX_ENTRIES*WIRE+4);
    let q=Delta::decode(&data,id(),lim(MAX_ENTRIES),&base).unwrap();assert_eq!(q.entries(),d.entries());assert_eq!(q.revision(),r);
    assert!(matches!(Delta::decode(&data,id(),lim(MAX_ENTRIES-1),&base),Err(Error::Format)));
}
#[test]fn independent_randomized_model(){
    let mut d=Delta::new(id(),lim(4096)).unwrap();let mut m=BTreeMap::<Key,u8>::new();let mut seed=0x124563abu32;
    fn r(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
    let mut rev=1;
    for t in 0..50000{
        let k=Key{x:(r(&mut seed)%8)as i32-4,z:(r(&mut seed)%8)as i32-4,cell:(r(&mut seed)%256)as u16};
        let old=*m.get(&k).unwrap_or(&base(id(),k));let value=(r(&mut seed)%8)as u8;
        if t%17==0{assert_eq!(d.edit(rev-1,k,old,value,&base),Err(Error::Stale));continue}
        let b=base(id(),k);let expect=if old==value{Ok(false)}else if value!=b&&!m.contains_key(&k)&&m.len()==4096{Err(Error::Budget)}else{if value==b{m.remove(&k);}else{m.insert(k,value);}rev+=1;Ok(true)};
        assert_eq!(d.edit(d.revision(),k,old,value,&base),expect);assert_eq!(d.revision(),rev);
        assert_eq!(d.get(k,&base).unwrap(),*m.get(&k).unwrap_or(&b));
        if t%257==0{assert_eq!(d.entries().len(),m.len());for ((k,v),e)in m.iter().zip(d.entries()){assert_eq!((*k,*v,base(id(),*k)),(e.key,e.value,e.base))}
            let raw=d.encode(&base).unwrap();let q=Delta::decode(&raw,id(),lim(4096),&base).unwrap();assert_eq!(q.entries(),d.entries());assert_eq!(q.revision(),rev);assert_eq!(q.encode(&base).unwrap(),raw);
        }
    }
}
}

/// Optional cold immutable grouped representation. Exact same SWD1 wire,
/// not a second gameplay state; materialize dense when hot. Consumes
/// successful flat source only after complete bounded scratch stage.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Local{cell:u16,base:u8,value:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Range{x:i32,z:i32,start:u32,len:u16}
pub struct Grouped{identity:Identity,revision:u64,index:Vec<Range>,cells:Vec<Local>,limits:Limits}
impl Grouped{
    pub fn from_flat(d:Delta)->Result<Self,(Delta,Error)>{
        let n=d.entries.len();
        let groups=d.entries.iter().enumerate().filter(|&(i,e)|i==0||(e.key.x,e.key.z)!=(d.entries[i-1].key.x,d.entries[i-1].key.z)).count();
        let requested=groups*size_of::<Range>()+n*size_of::<Local>();
        if d.backing().checked_add(requested).is_none_or(|v|v>d.limits.peak_backing){return Err((d,Error::Budget))}
        let mut index=Vec::new();let mut cells=Vec::new();
        if index.try_reserve_exact(groups).is_err()||cells.try_reserve_exact(n).is_err(){return Err((d,Error::Allocation))}
        let actual=index.capacity()*size_of::<Range>()+cells.capacity()*size_of::<Local>();
        if actual>=d.backing()&&n!=0||d.backing().checked_add(actual).is_none_or(|v|v>d.limits.peak_backing){return Err((d,Error::Budget))}
        let mut at=0;
        while at<n{
            let (x,z)=(d.entries[at].key.x,d.entries[at].key.z);let mut end=at+1;
            while end<n&&(d.entries[end].key.x,d.entries[end].key.z)==(x,z){end+=1}
            index.push(Range{x,z,start:at as u32,len:(end-at)as u16});
            cells.extend(d.entries[at..end].iter().map(|e|Local{cell:e.key.cell,base:e.base,value:e.value}));at=end;
        }
        let result=Self{identity:d.identity,revision:d.revision,index,cells,limits:d.limits};Ok(result)
    }
    pub fn backing(&self)->usize{self.index.capacity()*size_of::<Range>()+self.cells.capacity()*size_of::<Local>()}
    pub fn revision(&self)->u64{self.revision}
    pub fn identity(&self)->Identity{self.identity}
    fn range(&self,x:i32,z:i32)->&[Local]{
        match self.index.binary_search_by_key(&(x,z),|r|(r.x,r.z)){
            Ok(i)=>{let r=self.index[i];&self.cells[r.start as usize..r.start as usize+usize::from(r.len)]},Err(_)=>&[]
        }
    }
    pub fn get(&self,key:Key,generate:&impl Fn(Identity,Key)->u8)->Result<u8,Error>{
        if !key.valid(){return Err(Error::Bounds)}
        let base=generate(self.identity,key);if !known(base){return Err(Error::Base)}
        let r=self.range(key.x,key.z);match r.binary_search_by_key(&key.cell,|e|e.cell){
            Ok(i)=>if r[i].base==base{Ok(r[i].value)}else{Err(Error::Base)},Err(_)=>Ok(base),
        }
    }
    pub fn materialize(&self,x:i32,z:i32,generate:&impl Fn(Identity,Key)->u8)->Result<[u8;CELLS],Error>{
        if !(Key{x,z,cell:0}).valid(){return Err(Error::Bounds)}
        let mut out=[0u8;CELLS];for(i,v)in out.iter_mut().enumerate(){let base=generate(self.identity,Key{x,z,cell:i as u16});if !known(base){return Err(Error::Base)}*v=base}
        for e in self.range(x,z){let i=e.cell as usize;if out[i]!=e.base{return Err(Error::Base)}out[i]=e.value}Ok(out)
    }
    pub fn encode(&self,generate:&impl Fn(Identity,Key)->u8)->Result<Vec<u8>,Error>{
        for range in &self.index{for e in &self.cells[range.start as usize..range.start as usize+usize::from(range.len)]{
            if generate(self.identity,Key{x:range.x,z:range.z,cell:e.cell})!=e.base{return Err(Error::Base)}
        }}
        let size=HEAD+self.cells.len()*WIRE+4;
        if self.backing().checked_add(size).ok_or(Error::Budget)?>self.limits.peak_backing{return Err(Error::Budget)}
        let mut out=Vec::new();out.try_reserve_exact(size).map_err(|_|Error::Allocation)?;
        if self.backing().checked_add(out.capacity()).ok_or(Error::Budget)?>self.limits.peak_backing{return Err(Error::Budget)}
        out.extend_from_slice(b"SWD1");out.extend_from_slice(&[1,0,0,0]);out.extend_from_slice(&self.identity.seed.to_le_bytes());
        out.extend_from_slice(&self.identity.generator);out.extend_from_slice(&self.identity.registry);out.extend_from_slice(&self.identity.world);
        out.extend_from_slice(&self.revision.to_le_bytes());out.extend_from_slice(&(self.cells.len()as u32).to_le_bytes());debug_assert_eq!(out.len(),HEAD);
        for range in &self.index{for e in &self.cells[range.start as usize..range.start as usize+usize::from(range.len)]{
            out.extend_from_slice(&range.x.to_le_bytes());out.extend_from_slice(&range.z.to_le_bytes());out.extend_from_slice(&e.cell.to_le_bytes());out.push(e.base);out.push(e.value)
        }}
        out.extend_from_slice(&crc::checksum(&out).to_le_bytes());Ok(out)
    }
}
#[cfg(test)]mod grouped_tests{
use super::*;
fn id()->Identity{Identity{seed:1,generator:[23;32],registry:[17;32],world:[16;16]}}
fn base(id:Identity,k:Key)->u8{(id.seed.wrapping_add(k.x).wrapping_add(k.z).wrapping_add(i32::from(k.cell))&7)as u8}
#[test]fn exact_cold_group_all_wire_cells(){
    let mut d=Delta::new(id(),Limits{entries:16384,peak_backing:1024*1024}).unwrap();
    for s in -64..64{for j in 0..128{let k=Key{x:s,z:-1,cell:((j*127)%4096)as u16};let b=base(id(),k);d.edit(d.revision(),k,b,(b+1)%8,&base).unwrap();}}
    let wire=d.encode(&base).unwrap();let old=d.backing();let g=Grouped::from_flat(d).ok().unwrap();assert!(g.backing()<old);assert_eq!(wire,g.encode(&base).unwrap());
    let q=Delta::decode(&wire,id(),Limits{entries:16384,peak_backing:1024*1024},&base).unwrap();
    for s in -64..64{assert_eq!(q.materialize(s,-1,&base).unwrap(),g.materialize(s,-1,&base).unwrap());for i in 0..CELLS{let key=Key{x:s,z:-1,cell:i as u16};assert_eq!(q.get(key,&base),g.get(key,&base));}}
    assert_eq!(q.revision(),g.revision());assert_eq!(q.identity(),g.identity());
}
#[test]fn no_gain_copy_refuses_intact(){
    let mut d=Delta::new(id(),Limits{entries:1,peak_backing:1024}).unwrap();let k=Key{x:1,z:2,cell:2};let b=base(id(),k);d.edit(1,k,b,(b+1)%8,&base).unwrap();
    let bytes=d.encode(&base).unwrap();let(d,e)=Grouped::from_flat(d).err().unwrap();assert_eq!(e,Error::Budget);assert_eq!(d.encode(&base).unwrap(),bytes);
}
}

#[path="prepared.rs"]mod prepared;
pub use prepared::PreparedEdit;
