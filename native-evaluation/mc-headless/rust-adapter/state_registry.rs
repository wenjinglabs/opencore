//! Original, versioned storage registry for a deliberately small Minecraft
//! block-state subset. These IDs preserve typed state fields, not behavior,
//! collision, visual geometry, lighting, redstone or mod compatibility.
//! The existing Android World/save format and game runtime are untouched.
use std::fmt;

pub const SECTION_CELLS:usize=4096;
pub const REGISTRY_VERSION:u8=1;
pub const STATE_COUNT:u8=72;
const FORMAT_VERSION:u8=1;
const HEADER:usize=20;
pub const SECTION_BYTES:usize=HEADER+SECTION_CELLS+4;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Axis{X,Y,Z}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum LeverFace{Floor,Wall,Ceiling}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Facing{North,East,South,West}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct LeafDistance(u8);
impl LeafDistance{
    pub fn new(v:u8)->Option<Self>{(1..=7).contains(&v).then_some(Self(v))}
    pub fn value(self)->u8{self.0}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SnowLayers(u8);
impl SnowLayers{
    pub fn new(v:u8)->Option<Self>{(1..=8).contains(&v).then_some(Self(v))}
    pub fn value(self)->u8{self.0}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum BlockState{
    Air,CaveAir,VoidAir,Stone,Dirt,Sand,EmeraldBlock,
    GrassBlock{snowy:bool},
    OakLog{axis:Axis},
    OakLeaves{distance:LeafDistance,persistent:bool,waterlogged:bool},
    Lever{face:LeverFace,facing:Facing,powered:bool},
    Snow{layers:SnowLayers},
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum StateError{UnknownId,PropertyKeys,PropertyValue,MalformedLine}
impl StateError{
    pub fn code(self)->&'static str{
        match self{Self::UnknownId=>"unknown_id",Self::PropertyKeys=>"property_keys",Self::PropertyValue=>"property_value",Self::MalformedLine=>"malformed_line"}
    }
}
// Immutable v1 registry layout. Codes are not the native APK's block IDs:
// 0..6 scalar states, 7..8 grass, 9..11 log, 12..39 leaves, 40..63 lever,
// 64..71 snow layers. Never renumber; introduce a new format for new semantics.
#[repr(transparent)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StateId(u8);
const _:()=assert!(size_of::<StateId>()==1);
impl StateId{
    pub fn from_byte(raw:u8)->Option<Self>{(raw<STATE_COUNT).then_some(Self(raw))}
    pub fn byte(self)->u8{self.0}
    pub fn state(self)->BlockState{
        use BlockState::*;
        match self.0{
            0=>Air,1=>CaveAir,2=>VoidAir,3=>Stone,4=>Dirt,5=>Sand,6=>EmeraldBlock,
            7..=8=>GrassBlock{snowy:self.0==8},
            9..=11=>OakLog{axis:[Axis::X,Axis::Y,Axis::Z][(self.0-9)as usize]},
            12..=39=>{let i=self.0-12;OakLeaves{distance:LeafDistance(1+i/4),persistent:i&2!=0,waterlogged:i&1!=0}},
            40..=63=>{let i=self.0-40;Lever{face:[LeverFace::Floor,LeverFace::Wall,LeverFace::Ceiling][(i/8)as usize],
                facing:[Facing::North,Facing::East,Facing::South,Facing::West][((i/2)%4)as usize],powered:i&1!=0}},
            64..=71=>Snow{layers:SnowLayers(self.0-63)},
            _=>unreachable!("StateId construction is checked"),
        }
    }
}
fn axis_index(a:Axis)->u8{match a{Axis::X=>0,Axis::Y=>1,Axis::Z=>2}}
fn face_index(f:LeverFace)->u8{match f{LeverFace::Floor=>0,LeverFace::Wall=>1,LeverFace::Ceiling=>2}}
fn facing_index(f:Facing)->u8{match f{Facing::North=>0,Facing::East=>1,Facing::South=>2,Facing::West=>3}}
fn axis_value(a:Axis)->&'static str{["x","y","z"][axis_index(a)as usize]}
fn face_value(f:LeverFace)->&'static str{["floor","wall","ceiling"][face_index(f)as usize]}
fn facing_value(f:Facing)->&'static str{["north","east","south","west"][facing_index(f)as usize]}
impl BlockState{
    pub fn id(self)->StateId{
        use BlockState::*;
        StateId(match self{
            Air=>0,CaveAir=>1,VoidAir=>2,Stone=>3,Dirt=>4,Sand=>5,EmeraldBlock=>6,
            GrassBlock{snowy}=>7+u8::from(snowy),OakLog{axis}=>9+axis_index(axis),
            OakLeaves{distance,persistent,waterlogged}=>12+(distance.0-1)*4+u8::from(persistent)*2+u8::from(waterlogged),
            Lever{face,facing,powered}=>40+face_index(face)*8+facing_index(facing)*2+u8::from(powered),
            Snow{layers}=>63+layers.0,
        })
    }
    /// Canonical TSV: property keys are sorted lexically; no defaults filled in.
    pub fn canonical(self)->String{self.to_string()}
}
impl fmt::Display for BlockState{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        use BlockState::*;
        match *self{
            Air=>f.write_str("minecraft:air"),CaveAir=>f.write_str("minecraft:cave_air"),VoidAir=>f.write_str("minecraft:void_air"),
            Stone=>f.write_str("minecraft:stone"),Dirt=>f.write_str("minecraft:dirt"),Sand=>f.write_str("minecraft:sand"),
            EmeraldBlock=>f.write_str("minecraft:emerald_block"),
            GrassBlock{snowy}=>write!(f,"minecraft:grass_block\tsnowy={snowy}"),
            OakLog{axis}=>write!(f,"minecraft:oak_log\taxis={}",axis_value(axis)),
            OakLeaves{distance,persistent,waterlogged}=>write!(f,"minecraft:oak_leaves\tdistance={}\tpersistent={persistent}\twaterlogged={waterlogged}",distance.value()),
            Lever{face,facing,powered}=>write!(f,"minecraft:lever\tface={}\tfacing={}\tpowered={powered}",face_value(face),facing_value(facing)),
            Snow{layers}=>write!(f,"minecraft:snow\tlayers={}",layers.value()),
        }
    }
}
fn exact(props:&[(&str,&str)],keys:&[&str])->Result<(),StateError>{
    if props.len()!=keys.len()||!keys.iter().all(|k|props.iter().filter(|(p,_)|p==k).count()==1){
        Err(StateError::PropertyKeys)
    }else{Ok(())}
}
fn value<'a>(props:&[(&str,&'a str)],key:&str)->Result<&'a str,StateError>{
    props.iter().find_map(|(k,v)|(*k==key).then_some(*v)).ok_or(StateError::PropertyKeys)
}
fn bool_prop(props:&[(&str,&str)],key:&str)->Result<bool,StateError>{
    match value(props,key)?{"true"=>Ok(true),"false"=>Ok(false),_=>Err(StateError::PropertyValue)}
}
fn digit(v:&str,max:u8)->Result<u8,StateError>{
    let b=v.as_bytes();
    if b.len()!=1||b[0]<b'1'||b[0]>b'0'+max{return Err(StateError::PropertyValue)}
    Ok(b[0]-b'0')
}
/// No omitted properties, unknown keys, unknown names or malformed values
/// are accepted. Equivalent keys in another order are parsed exactly.
pub fn parse(id:&str,props:&[(&str,&str)])->Result<BlockState,StateError>{
    use BlockState::*;
    let scalar=match id{
        "minecraft:air"=>Some(Air),"minecraft:cave_air"=>Some(CaveAir),"minecraft:void_air"=>Some(VoidAir),
        "minecraft:stone"=>Some(Stone),"minecraft:dirt"=>Some(Dirt),"minecraft:sand"=>Some(Sand),
        "minecraft:emerald_block"=>Some(EmeraldBlock),_=>None,
    };
    if let Some(s)=scalar{exact(props,&[])?;return Ok(s);}
    Ok(match id{
        "minecraft:grass_block"=>{exact(props,&["snowy"])?;GrassBlock{snowy:bool_prop(props,"snowy")?}},
        "minecraft:oak_log"=>{exact(props,&["axis"])?;OakLog{axis:match value(props,"axis")?{"x"=>Axis::X,"y"=>Axis::Y,"z"=>Axis::Z,_=>return Err(StateError::PropertyValue)}}},
        "minecraft:oak_leaves"=>{exact(props,&["distance","persistent","waterlogged"])?;
            OakLeaves{distance:LeafDistance::new(digit(value(props,"distance")?,7)?).ok_or(StateError::PropertyValue)?,
                persistent:bool_prop(props,"persistent")?,waterlogged:bool_prop(props,"waterlogged")?}},
        "minecraft:lever"=>{exact(props,&["face","facing","powered"])?;
            Lever{face:match value(props,"face")?{"floor"=>LeverFace::Floor,"wall"=>LeverFace::Wall,"ceiling"=>LeverFace::Ceiling,_=>return Err(StateError::PropertyValue)},
                facing:match value(props,"facing")?{"north"=>Facing::North,"east"=>Facing::East,"south"=>Facing::South,"west"=>Facing::West,_=>return Err(StateError::PropertyValue)},
                powered:bool_prop(props,"powered")?}},
        "minecraft:snow"=>{exact(props,&["layers"])?;Snow{layers:SnowLayers::new(digit(value(props,"layers")?,8)?).ok_or(StateError::PropertyValue)?}},
        _=>return Err(StateError::UnknownId),
    })
}
pub fn parse_line(line:&str)->Result<BlockState,StateError>{
    if line.len()>512||line.contains('\r')||line.contains('\n'){return Err(StateError::MalformedLine)}
    let mut fields=line.split('\t');let id=fields.next().ok_or(StateError::MalformedLine)?;
    let mut props=[("","");3];let mut n=0;
    for field in fields{
        if n>=props.len(){return Err(StateError::PropertyKeys)}
        let (k,v)=field.split_once('=').ok_or(StateError::MalformedLine)?;
        if k.is_empty()||v.is_empty(){return Err(StateError::MalformedLine)}
        props[n]=(k,v);n+=1;
    }
    parse(id,&props[..n])
}

fn valid_origin(origin:[i32;3])->bool{
    origin.iter().all(|&v|(-30_000_000..=30_000_000).contains(&v)&&v%16==0)
}
#[derive(Debug,PartialEq,Eq)]
pub struct StateSection{origin:[i32;3],cells:Vec<StateId>}
impl StateSection{
    pub fn new(origin:[i32;3],cells:Vec<StateId>)->Result<Self,&'static str>{
        if !valid_origin(origin){return Err("origin")}
        if cells.len()!=SECTION_CELLS{return Err("length")}
        Ok(Self{origin,cells})
    }
    pub fn origin(&self)->[i32;3]{self.origin}
    pub fn cells(&self)->&[StateId]{&self.cells}
    pub fn get(&self,x:usize,y:usize,z:usize)->Option<BlockState>{
        if x>=16||y>=16||z>=16{return None}
        Some(self.cells[(y*16+z)*16+x].state())
    }
    /// MCSR format 1 / immutable registry 1, reserved bytes 0, 3 little-
    /// endian i32 origin coordinates, 4096 one-byte StateIds, CRC32/ISO-HDLC.
    /// Fixed 4,120 bytes. Separate format; never use APK World::load for this.
    pub fn save(&self)->Vec<u8>{
        let mut out=Vec::with_capacity(SECTION_BYTES);
        out.extend_from_slice(b"MCSR");
        out.extend_from_slice(&[FORMAT_VERSION,REGISTRY_VERSION,0,0]);
        for a in self.origin{out.extend_from_slice(&a.to_le_bytes());}
        out.extend(self.cells.iter().map(|x|x.byte()));
        let crc=crc32(&out);out.extend_from_slice(&crc.to_le_bytes());out
    }
    pub fn load(bytes:&[u8])->Result<Self,&'static str>{
        if bytes.len()!=SECTION_BYTES{return Err("length")}
        if bytes[..8]!=[b'M',b'C',b'S',b'R',FORMAT_VERSION,REGISTRY_VERSION,0,0]{return Err("header")}
        let end=SECTION_BYTES-4;
        let expected=u32::from_le_bytes(bytes[end..].try_into().map_err(|_|"checksum")?);
        if crc32(&bytes[..end])!=expected{return Err("checksum")}
        let mut p=[0;3];
        for (i,v) in p.iter_mut().enumerate(){*v=i32::from_le_bytes(bytes[8+i*4..12+i*4].try_into().map_err(|_|"origin")?);}
        if !valid_origin(p){return Err("origin")}
        if bytes[HEADER..end].iter().any(|&b|b>=STATE_COUNT){return Err("unknown_state_id")}
        let cells=bytes[HEADER..end].iter().map(|&b|StateId(b)).collect();
        Self::new(p,cells)
    }
}
fn crc32(bytes:&[u8])->u32{
    let mut s=!0u32;
    for &b in bytes{
        s^=u32::from(b);
        for _ in 0..8{s=(s>>1)^(0xedb8_8320&0u32.wrapping_sub(s&1));}
    }
    !s
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exhaustive_registry_bijection(){
        let mut canonical=std::collections::BTreeSet::new();
        for raw in 0..STATE_COUNT{
            let id=StateId::from_byte(raw).unwrap();
            let state=id.state();assert_eq!(state.id(),id);
            let line=state.canonical();assert!(canonical.insert(line.clone()));
            assert_eq!(parse_line(&line),Ok(state));
        }
        for b in STATE_COUNT..=255{assert_eq!(StateId::from_byte(b),None);}
        assert_eq!(canonical.len(),STATE_COUNT as usize);
    }
    #[test]fn exact_properties(){
        assert_eq!(parse_line("minecraft:oak_log\taxis=x"),Ok(BlockState::OakLog{axis:Axis::X}));
        for s in ["minecraft:oak_log","minecraft:oak_log\taxis=x\taxis=y","minecraft:oak_log\taxis=xx","minecraft:grass_block\tsnowy=True",
            "minecraft:stone\taxis=x","minecraft:oak_leaves\tdistance=0\tpersistent=true\twaterlogged=false",
            "minecraft:oak_leaves\tdistance=7\tpersistent=true","minecraft:lever\tface=floor\tfacing=up\tpowered=false",
            "minecraft:snow\tlayers=09","minecraft:snow\tlayers=0","minecraft:snow\tlayers=9",
            "minecraft:water","example:stone","minecraft:stone\t","minecraft:snow\tlayers="]{
            assert!(parse_line(s).is_err(),"must reject {s}");
        }
        let line="minecraft:lever\tpowered=true\tfacing=north\tface=wall";
        assert_eq!(parse_line(line).unwrap().canonical(),"minecraft:lever\tface=wall\tfacing=north\tpowered=true");
    }
    #[test]fn exact_checked_save(){
        let p=[-16,96,16];let cells=(0..SECTION_CELLS).map(|i|StateId((i%STATE_COUNT as usize)as u8)).collect();
        let section=StateSection::new(p,cells).unwrap();let saved=section.save();
        assert_eq!(saved.len(),SECTION_BYTES);assert_eq!(crc32(b"123456789"),0xcbf4_3926);
        let loaded=StateSection::load(&saved).unwrap();assert_eq!(loaded,section);assert_eq!(loaded.save(),saved);
        for y in 0..16{for z in 0..16{for x in 0..16{
            assert_eq!(loaded.get(x,y,z),Some(StateId((((y*16+z)*16+x)%STATE_COUNT as usize)as u8).state()));
        }}}
        assert_eq!(loaded.get(16,0,0),None);
        for n in [0,1,HEADER,SECTION_BYTES-1]{assert!(StateSection::load(&saved[..n]).is_err())}
        let recalc=|bytes:&mut Vec<u8>|{let end=bytes.len()-4;let crc=crc32(&bytes[..end]);bytes[end..].copy_from_slice(&crc.to_le_bytes())};
        for (idx,v) in [(0,b'Z'),(4,2),(5,2),(6,1),(8,1),(HEADER,STATE_COUNT)]{
            let mut b=saved.clone();b[idx]=v;recalc(&mut b);assert!(StateSection::load(&b).is_err());
        }
        let mut damaged=saved.clone();damaged[HEADER+123]^=1;assert_eq!(StateSection::load(&damaged),Err("checksum"));
        let mut trailing=saved.clone();trailing.push(0);assert_eq!(StateSection::load(&trailing),Err("length"));
    }
}
