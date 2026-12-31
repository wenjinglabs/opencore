// SPDX-License-Identifier: Apache-2.0
//! Immutable v1 bridge and explicit v2 storage-only registry.
#[allow(dead_code)]
#[path="../mc-headless/rust-adapter/state_registry.rs"] pub mod v1;
#[path="sha256.rs"]mod sha256;
use sha256::Sha256;
pub const REGISTRY_VERSION:u8=2;
pub const LEGACY_COUNT:u16=72;
pub const BUILTIN_COUNT:u16=115;
pub const EXTENSION_START:u16=256;
pub const MAX_EXTENSIONS:usize=4096;
pub const MAX_LINE:usize=512;
pub const MAX_PROPERTIES:usize=16;

#[repr(transparent)]
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct StateId(u16);
const _:()=assert!(size_of::<StateId>()==2);
impl StateId{pub fn raw(self)->u16{self.0}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Axis{Ew,Ns}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct WaterLevel(u8);
impl WaterLevel{pub fn new(x:u8)->Option<Self>{(x<=7).then_some(Self(x))}pub fn value(self)->u8{self.0}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Power(u8);
impl Power{pub fn new(x:u8)->Option<Self>{(x<=15).then_some(Self(x))}pub fn value(self)->u8{self.0}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Builtin{Legacy(v1::BlockState),Water(WaterLevel),Wire{axis:Axis,power:Power},Lamp{lit:bool},RedstoneBlock}
impl Builtin{
    pub fn id(self)->StateId{StateId(match self{
        Self::Legacy(s)=>s.id().byte()as u16,Self::Water(x)=>72+x.0 as u16,
        Self::Wire{axis,power}=>80+(if axis==Axis::Ew{0}else{16})+power.0 as u16,
        Self::Lamp{lit}=>112+u16::from(lit),Self::RedstoneBlock=>114,
    })}
    pub fn canonical(self)->String{match self{
        Self::Legacy(s)=>s.canonical(),
        Self::Water(x)=>format!("minecraft:water\tlevel={}",x.0),
        Self::Wire{axis,power}=>{
            let (ew,ns)=if axis==Axis::Ew{("side","none")}else{("none","side")};
            format!("minecraft:redstone_wire\teast={ew}\tnorth={ns}\tpower={}\tsouth={ns}\twest={ew}",power.0)
        }
        Self::Lamp{lit}=>format!("minecraft:redstone_lamp\tlit={lit}"),
        Self::RedstoneBlock=>"minecraft:redstone_block".into(),
    }}
}
pub fn decode_builtin(raw:u16)->Option<Builtin>{
    Some(match raw{
        0..=71=>Builtin::Legacy(v1::StateId::from_byte(raw as u8)?.state()),
        72..=79=>Builtin::Water(WaterLevel::new((raw-72)as u8)?),
        80..=111=>{let n=raw-80;Builtin::Wire{axis:if n<16{Axis::Ew}else{Axis::Ns},power:Power::new((n%16)as u8)?}},
        112..=113=>Builtin::Lamp{lit:raw==113},114=>Builtin::RedstoneBlock,
        _=>return None,
    })
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Line,Id,PropertyKeys,PropertyValue,UnsupportedState,Duplicate,ExtensionNamespace,ManifestLimit,
    RegistryMismatch,UnknownCode,Origin,Length,Header,Checksum,Legacy(&'static str),Downgrade,PaletteLimit,Range}

struct Parsed<'a>{name:&'a str,props:Vec<(&'a str,&'a str)>}
fn resource(s:&str)->bool{
    if let Some((ns,path))=s.split_once(':'){
        !ns.is_empty()&&!path.is_empty()&&ns.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"_.-".contains(&b))
        &&path.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"_.-/".contains(&b))
    }else{false}
}
fn token(s:&str,max:usize,value:bool)->bool{
    !s.is_empty()&&s.len()<=max&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()
        ||b"_.-".contains(&b)||(value&&b"/:".contains(&b)))
}
fn parse(line:&str)->Result<Parsed<'_>,Error>{
    if line.is_empty()||line.len()>MAX_LINE||line.contains(['\r','\n']){return Err(Error::Line)}
    let mut it=line.split('\t');let name=it.next().ok_or(Error::Id)?;
    if !resource(name){return Err(Error::Id)}
    let mut props=Vec::new();
    for field in it{
        if props.len()==MAX_PROPERTIES{return Err(Error::PropertyKeys)}
        let(k,v)=field.split_once('=').ok_or(Error::Line)?;
        if !token(k,64,false)||!token(v,128,true){return Err(Error::PropertyValue)}
        props.push((k,v));
    }
    props.sort_unstable_by_key(|p|p.0);
    if props.windows(2).any(|p|p[0].0==p[1].0){return Err(Error::PropertyKeys)}
    Ok(Parsed{name,props})
}
impl Parsed<'_>{
    fn exact(&self,keys:&[&str])->Result<(),Error>{
        if self.props.len()!=keys.len()||!self.props.iter().map(|x|x.0).eq(keys.iter().copied()){Err(Error::PropertyKeys)}else{Ok(())}
    }
    fn canonical(&self)->String{
        let mut s=self.name.to_owned();for(k,v)in &self.props{s.push('\t');s.push_str(k);s.push('=');s.push_str(v);}s
    }
}
fn number(v:&str,max:u8)->Result<u8,Error>{
    if v.len()>2||v.is_empty()||!v.bytes().all(|b|b.is_ascii_digit())||(v.len()>1&&v.starts_with('0')){return Err(Error::PropertyValue)}
    let n=v.parse::<u8>().map_err(|_|Error::PropertyValue)?;
    if n>max{Err(Error::UnsupportedState)}else{Ok(n)}
}
fn builtin(p:&Parsed<'_>,line:&str)->Result<Builtin,Error>{
    match p.name{
        "minecraft:water"=>{p.exact(&["level"])?;Ok(Builtin::Water(WaterLevel::new(number(p.props[0].1,7)?).unwrap()))}
        "minecraft:redstone_wire"=>{
            p.exact(&["east","north","power","south","west"])?;
            let(e,n,po,s,w)=(p.props[0].1,p.props[1].1,p.props[2].1,p.props[3].1,p.props[4].1);
            let axis=match(e,n,s,w){("side","none","none","side")=>Axis::Ew,("none","side","side","none")=>Axis::Ns,_=>return Err(Error::UnsupportedState)};
            Ok(Builtin::Wire{axis,power:Power::new(number(po,15)?).unwrap()})
        }
        "minecraft:redstone_lamp"=>{p.exact(&["lit"])?;let lit=match p.props[0].1{"true"=>true,"false"=>false,_=>return Err(Error::PropertyValue)};Ok(Builtin::Lamp{lit})}
        "minecraft:redstone_block"=>{p.exact(&[])?;Ok(Builtin::RedstoneBlock)}
        _=>v1::parse_line(line).map(Builtin::Legacy).map_err(|e|match e{
            v1::StateError::UnknownId=>Error::UnsupportedState,v1::StateError::PropertyKeys=>Error::PropertyKeys,
            v1::StateError::PropertyValue=>Error::PropertyValue,v1::StateError::MalformedLine=>Error::Line,
        }),
    }
}
/// Manifest declarations list EXPLICIT storage states, not implicit defaults
/// or cross-products. Extensions are sorted by canonical text, assigned from
/// 256, and cannot redefine any minecraft namespace block.
pub struct Registry{builtins:Vec<String>,extensions:Vec<String>,fingerprint:[u8;32]}
impl Registry{
    pub fn new(declarations:&[&str])->Result<Self,Error>{
        if declarations.len()>MAX_EXTENSIONS{return Err(Error::ManifestLimit)}
        let builtins:Vec<_>=(0..BUILTIN_COUNT).map(|raw|decode_builtin(raw).unwrap().canonical()).collect();
        let mut extensions=Vec::with_capacity(declarations.len());
        for line in declarations{
            let p=parse(line)?;
            if p.name.starts_with("minecraft:"){return Err(Error::ExtensionNamespace)}
            extensions.push(p.canonical());
        }
        extensions.sort_unstable();
        if extensions.windows(2).any(|p|p[0]==p[1]){return Err(Error::Duplicate)}
        // Length-delimited and domain-separated ID→canonical mapping. Stable
        // across input declaration order; changes the fingerprint if IDs change.
        let mut hash=Sha256::new();hash.update(b"OpenCore-state-registry-v2\0");
        hash.update(&(builtins.len()as u32+extensions.len()as u32).to_le_bytes());
        for (i,line)in builtins.iter().enumerate(){fingerprint_entry(&mut hash,i as u16,line);}
        for (i,line)in extensions.iter().enumerate(){fingerprint_entry(&mut hash,EXTENSION_START+i as u16,line);}
        Ok(Self{builtins,extensions,fingerprint:hash.finish()})
    }
    pub fn builtin_only()->Self{Self::new(&[]).expect("fixed valid builtins")}
    pub fn fingerprint(&self)->[u8;32]{self.fingerprint}
    pub fn len(&self)->usize{self.builtins.len()+self.extensions.len()}
    pub fn is_empty(&self)->bool{false}
    /// Raw ID is meaningful only in this exact registry fingerprint. Reserved
    /// holes (115..255 and unused extension codes) are never accepted.
    pub fn from_raw(&self,raw:u16)->Option<StateId>{
        (raw<BUILTIN_COUNT||(raw>=EXTENSION_START&&((raw-EXTENSION_START)as usize)<self.extensions.len())).then_some(StateId(raw))
    }
    /// Interpret a raw code only in this registry. For section-owned data,
    /// use Section::canonical_at which first checks the section fingerprint.
    pub fn canonical(&self,id:StateId)->Option<&str>{
        let x=id.0;if x<BUILTIN_COUNT{self.builtins.get(x as usize).map(String::as_str)}
        else if x>=EXTENSION_START{self.extensions.get((x-EXTENSION_START)as usize).map(String::as_str)}else{None}
    }
    pub fn parse_line(&self,line:&str)->Result<StateId,Error>{
        let p=parse(line)?;
        if p.name.starts_with("minecraft:"){return builtin(&p,line).map(Builtin::id)}
        let text=p.canonical();
        self.extensions.binary_search(&text).map(|i|StateId(EXTENSION_START+i as u16)).map_err(|_|Error::UnsupportedState)
    }
}
fn fingerprint_entry(hash:&mut Sha256,id:u16,line:&str){
    hash.update(&id.to_le_bytes());hash.update(&(line.len()as u16).to_le_bytes());hash.update(line.as_bytes());
}
pub const CELLS:usize=4096;
const ORIGIN_LIMIT:i32=30_000_000;
const FORMAT:u8=1;
const HEADER:usize=52; // 8 byte metadata + 32-byte SHA-256 + 12 byte origin
pub const SECTION_BYTES:usize=HEADER+2*CELLS+4;
fn valid_origin(o:[i32;3])->bool{o.iter().all(|&v|(-ORIGIN_LIMIT..=ORIGIN_LIMIT).contains(&v)&&v%16==0)}
/// All states are direct u16 codes tied to a specific registry fingerprint.
/// Public construction goes through canonical text, checked codec or explicit
/// legacy migration: cannot accidentally supply raw IDs from another registry.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Section{origin:[i32;3],fingerprint:[u8;32],cells:Vec<StateId>}
impl Section{
    fn from_valid(origin:[i32;3],registry:&Registry,cells:Vec<StateId>)->Result<Self,Error>{
        if !valid_origin(origin){return Err(Error::Origin)}
        if cells.len()!=CELLS{return Err(Error::Length)}
        if cells.iter().any(|id|registry.from_raw(id.0).is_none()){return Err(Error::UnknownCode)}
        Ok(Self{origin,fingerprint:registry.fingerprint(),cells})
    }
    pub fn from_lines(origin:[i32;3],registry:&Registry,lines:&[&str])->Result<Self,Error>{
        if lines.len()!=CELLS{return Err(Error::Length)}
        if !valid_origin(origin){return Err(Error::Origin)}
        let mut cells=Vec::with_capacity(CELLS);for &line in lines{cells.push(registry.parse_line(line)?);}
        Self::from_valid(origin,registry,cells)
    }
    pub fn origin(&self)->[i32;3]{self.origin}
    pub fn fingerprint(&self)->[u8;32]{self.fingerprint}
    pub fn cells(&self)->&[StateId]{&self.cells}
    pub fn backing_bytes(&self)->usize{self.cells.capacity()*size_of::<StateId>()}
    pub fn get(&self,x:usize,y:usize,z:usize)->Option<StateId>{if x>=16||y>=16||z>=16{return None}Some(self.cells[x+16*z+256*y])}
    fn match_registry(&self,reg:&Registry)->Result<(),Error>{
        if reg.fingerprint()!=self.fingerprint{Err(Error::RegistryMismatch)}else{Ok(())}
    }
    pub fn canonical_at<'a>(&self,registry:&'a Registry,i:usize)->Result<&'a str,Error>{
        self.match_registry(registry)?;
        registry.canonical(*self.cells.get(i).ok_or(Error::Range)?).ok_or(Error::UnknownCode)
    }
    /// Edit through the exact canonical registry, failure leaves all cells unchanged.
    pub fn set_line(&mut self,registry:&Registry,i:usize,line:&str)->Result<bool,Error>{
        self.match_registry(registry)?;if i>=CELLS{return Err(Error::Range)}
        let id=registry.parse_line(line)?;if self.cells[i]==id{return Ok(false)}self.cells[i]=id;Ok(true)
    }
    pub fn from_v1(bytes:&[u8],registry:&Registry)->Result<Self,Error>{
        let s=v1::StateSection::load(bytes).map_err(Error::Legacy)?;
        let cells=s.cells().iter().map(|x|StateId(x.byte()as u16)).collect();
        Self::from_valid(s.origin(),registry,cells)
    }
    /// Checked explicit downgrade, never discard new or extension states.
    pub fn to_v1(&self,registry:&Registry)->Result<Vec<u8>,Error>{
        self.match_registry(registry)?;
        if self.cells.iter().any(|id|id.0>=LEGACY_COUNT){return Err(Error::Downgrade)}
        let cells=self.cells.iter().map(|x|v1::StateId::from_byte(x.0 as u8).unwrap()).collect();
        Ok(v1::StateSection::new(self.origin,cells).map_err(Error::Legacy)?.save())
    }
    pub fn save(&self,registry:&Registry)->Result<Vec<u8>,Error>{
        self.match_registry(registry)?;
        let mut b=Vec::with_capacity(SECTION_BYTES);
        b.extend_from_slice(b"MCS2");b.extend_from_slice(&[FORMAT,REGISTRY_VERSION,2,0]);
        b.extend_from_slice(&self.fingerprint);
        for x in self.origin{b.extend_from_slice(&x.to_le_bytes());}
        for id in &self.cells{b.extend_from_slice(&id.0.to_le_bytes());}
        let crc=crc32(&b);b.extend_from_slice(&crc.to_le_bytes());Ok(b)
    }
    pub fn load(bytes:&[u8],registry:&Registry)->Result<Self,Error>{
        if bytes.len()!=SECTION_BYTES{return Err(Error::Length)}
        if bytes[..8]!=[b'M',b'C',b'S',b'2',FORMAT,REGISTRY_VERSION,2,0]{return Err(Error::Header)}
        if bytes[8..40]!=registry.fingerprint(){return Err(Error::RegistryMismatch)}
        let end=SECTION_BYTES-4;
        if crc32(&bytes[..end])!=u32::from_le_bytes(bytes[end..].try_into().unwrap()){return Err(Error::Checksum)}
        let origin=std::array::from_fn(|i|i32::from_le_bytes(bytes[40+i*4..44+i*4].try_into().unwrap()));
        if !valid_origin(origin){return Err(Error::Origin)}
        if bytes[HEADER..end].chunks_exact(2).any(|p|registry.from_raw(u16::from_le_bytes(p.try_into().unwrap())).is_none()){return Err(Error::UnknownCode)}
        let cells=bytes[HEADER..end].chunks_exact(2).map(|p|StateId(u16::from_le_bytes(p.try_into().unwrap()))).collect();
        Self::from_valid(origin,registry,cells)
    }
    pub fn replace_from_bytes(&mut self,bytes:&[u8],registry:&Registry)->Result<(),Error>{
        // Explicit same-registry replacement only.
        self.match_registry(registry)?;
        let next=Self::load(bytes,registry)?;*self=next;Ok(())
    }
}
pub(crate) fn crc32(bytes:&[u8])->u32{
    let mut s=!0u32;for &b in bytes{s^=b as u32;for _ in 0..8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1));}}!s
}

/// Read-only cold local palette (8-bit section indices, full u16 values).
/// Decode once before hot mutation. Does not change codec or registry identity.
pub struct LocalPalette{origin:[i32;3],fingerprint:[u8;32],palette:Vec<StateId>,indices:Box<[u8;CELLS]>}
impl LocalPalette{
    pub fn from_section(s:&Section)->Result<Self,Error>{
        let mut palette=Vec::new();let mut indices=Box::new([0;CELLS]);
        for (i,&id)in s.cells.iter().enumerate(){
            let ix=if let Some(n)=palette.iter().position(|&x|x==id){n}else{
                if palette.len()==256{return Err(Error::PaletteLimit)}
                palette.push(id);palette.len()-1
            };
            indices[i]=ix as u8;
        }
        palette.shrink_to_fit();
        Ok(Self{origin:s.origin,fingerprint:s.fingerprint,palette,indices})
    }
    pub fn get(&self,i:usize)->Option<StateId>{self.indices.get(i).map(|&x|self.palette[x as usize])}
    pub fn copy_to(&self,out:&mut [StateId;CELLS]){for(dst,&src)in out.iter_mut().zip(self.indices.iter()){*dst=self.palette[src as usize]}}
    pub fn backing_bytes(&self)->usize{CELLS+self.palette.capacity()*size_of::<StateId>()}
    pub fn decode(&self,registry:&Registry)->Result<Section,Error>{
        if self.fingerprint!=registry.fingerprint(){return Err(Error::RegistryMismatch)}
        let cells=self.indices.iter().map(|&x|self.palette[x as usize]).collect();
        Section::from_valid(self.origin,registry,cells)
    }
}
