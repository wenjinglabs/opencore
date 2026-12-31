//! Bounded big-endian NBT framing and borrowed modern Anvil section metadata.
//! All tag payloads are structurally checked, even when unrelated to blocks.
//! Opaque NBT names/strings are raw Java modified-UTF bytes: we do not decode,
//! normalize or validate their character encoding. Only interpreted resource
//! IDs and property fields require bounded, printable ASCII. No paths,
//! registry conversion, world changes, decompression, or untrusted callbacks
//! run before complete validation.
#![forbid(unsafe_code)]
use core::fmt;
pub const MAX_NBT_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_DEPTH: usize = 64;
pub const MAX_NODES: usize = 200_000;
pub const MAX_SECTIONS: usize = 128;
pub const CELLS_PER_SECTION: usize = 4096;
pub const MAX_PROPERTIES: usize = 64;
pub const MAX_CANONICAL_STRING: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Size, Truncated, UnknownTag, InvalidRoot, NegativeLength, LengthOverflow,
    BadListType, Depth, Nodes, Trailing, WrongTag, DuplicateField, MissingField,
    CoordinateMismatch, SectionLimit, DuplicateSection, PaletteSize,
    ResourceName, Property, DuplicateProperty, StateWordCount, StateIndex,
    Allocation,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for Error {}

struct Cursor<'a> { data: &'a [u8], pos: usize, nodes: usize }
impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Result<Self,Error> {
        if data.len() > MAX_NBT_BYTES { return Err(Error::Size); }
        Ok(Self { data, pos:0, nodes:0 })
    }
    fn take(&mut self,n:usize)->Result<&'a [u8],Error>{
        let end=self.pos.checked_add(n).ok_or(Error::LengthOverflow)?;
        let b=self.data.get(self.pos..end).ok_or(Error::Truncated)?;
        self.pos=end;Ok(b)
    }
    fn byte(&mut self)->Result<u8,Error>{Ok(self.take(1)?[0])}
    fn int(&mut self)->Result<i32,Error>{Ok(i32::from_be_bytes(self.take(4)?.try_into().map_err(|_|Error::Truncated)?))}
    fn string(&mut self)->Result<&'a[u8],Error>{
        let n=u16::from_be_bytes(self.take(2)?.try_into().map_err(|_|Error::Truncated)?)as usize;
        self.take(n)
    }
    fn len(&mut self)->Result<usize,Error>{usize::try_from(self.int()?).map_err(|_|Error::NegativeLength)}
    fn bytes(&mut self,n:usize,unit:usize)->Result<&'a[u8],Error>{
        self.take(n.checked_mul(unit).ok_or(Error::LengthOverflow)?)
    }
    fn charge(&mut self,depth:usize,count:usize)->Result<(),Error>{
        if depth>MAX_DEPTH{return Err(Error::Depth)}
        self.nodes=self.nodes.checked_add(count).ok_or(Error::Nodes)?;
        if self.nodes>MAX_NODES{return Err(Error::Nodes)}Ok(())
    }
    // depth is the depth of the named child, root payload is depth 0.
    // TAG_End is just the compound terminator, not a value/node.
    fn field(&mut self,depth:usize)->Result<Option<(u8,&'a[u8])>,Error>{
        let t=self.byte()?;if t==0{return Ok(None)}
        if t>12{return Err(Error::UnknownTag)}self.charge(depth,1)?;
        Ok(Some((t,self.string()?)))
    }
    fn list(&mut self)->Result<(u8,usize),Error>{
        let t=self.byte()?;let n=self.len()?;
        if t>12||(t==0&&n!=0){return Err(Error::BadListType)}
        Ok((t,n))
    }
    fn root(&mut self)->Result<(),Error>{
        if self.byte()?!=10{return Err(Error::InvalidRoot)}
        self.charge(0,1)?;self.string()?;Ok(())
    }
    fn end(&self)->Result<(),Error>{if self.pos==self.data.len(){Ok(())}else{Err(Error::Trailing)}}
    // Current value was already charged. Array primitive elements consume
    // bytes, not value nodes; all list elements including primitives consume
    // nodes. Every count is bounded by the input span before slicing.
    fn skip(&mut self,t:u8,depth:usize)->Result<(),Error>{
        if let Some(n)=fixed(t){self.take(n)?;return Ok(())}
        match t{
            7|11|12=>{let n=self.len()?;self.bytes(n,if t==7{1}else if t==11{4}else{8})?;}
            8=>{self.string()?;}
            9=>{
                let(item,n)=self.list()?;
                if n!=0{
                    self.charge(depth+1,n)?;
                    if let Some(unit)=fixed(item){self.bytes(n,unit)?;}
                    else{
                        if n>self.data.len()-self.pos{return Err(Error::Truncated)}
                        for _ in 0..n{self.skip(item,depth+1)?;}
                    }
                }
            }
            10=>{while let Some((tag,_))=self.field(depth+1)?{self.skip(tag,depth+1)?;}}
            _=>return Err(Error::UnknownTag),
        }Ok(())
    }
}
fn fixed(t:u8)->Option<usize>{match t{1=>Some(1),2=>Some(2),3|5=>Some(4),4|6=>Some(8),_=>None}}

/// Whole named-root-compound framing check. No character decoding and no heap
/// allocation, including for skipped compound/list/array/string values.
/// Return charged node count only after exact consumption of the input.
pub fn validate_nbt(data:&[u8])->Result<usize,Error>{
    let mut c=Cursor::new(data)?;c.root()?;c.skip(10,0)?;c.end()?;Ok(c.nodes)
}

fn expect(t:u8,wanted:u8)->Result<(),Error>{if t==wanted{Ok(())}else{Err(Error::WrongTag)}}
fn unique<T>(v:&Option<T>)->Result<(),Error>{if v.is_some(){Err(Error::DuplicateField)}else{Ok(())}}
fn printable(s:&[u8])->bool{s.len()<=MAX_CANONICAL_STRING&&s.iter().all(|b|(0x20..=0x7e).contains(b))}
fn resource_name(s:&[u8])->bool{
    if s.is_empty()||s.len()>MAX_CANONICAL_STRING{return false}
    let Some(i)=s.iter().position(|&b|b==b':')else{return false};
    let(a,b)=(&s[..i],&s[i+1..]);let part=|&x:&u8|x.is_ascii_lowercase()||x.is_ascii_digit()||matches!(x,b'_'|b'.'|b'-');
    !a.is_empty()&&!b.is_empty()&&a.iter().all(part)&&b.iter().all(|&x|x==b'/'||part(&x))
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Property<'a> { pub key:&'a[u8],pub value:&'a[u8] }
impl Property<'_>{const EMPTY:Self=Self{key:b"",value:b""};}

fn parse_properties<'a>(c:&mut Cursor<'a>,depth:usize,out:&mut[Property<'a>;MAX_PROPERTIES])->Result<usize,Error>{
    let mut n=0;
    while let Some((t,key))=c.field(depth+1)?{
        if t!=8||n>=MAX_PROPERTIES||key.is_empty()||!printable(key){return Err(Error::Property)}
        let value=c.string()?;if !printable(value){return Err(Error::Property)}
        out[n]=Property{key,value};n+=1;
    }
    out[..n].sort_unstable_by(|a,b|a.key.cmp(b.key));
    if out[..n].windows(2).any(|p|p[0].key==p[1].key){return Err(Error::DuplicateProperty)}
    Ok(n)
}
fn visit_state<'a>(c:&mut Cursor<'a>,depth:usize,mut visit:impl FnMut(&'a[u8],&[Property<'a>]))->Result<(),Error>{
    let mut name=None;let mut props_seen=false;let mut n=0;
    let mut props=[Property::EMPTY;MAX_PROPERTIES];
    while let Some((t,key))=c.field(depth+1)?{
        match key{
            b"Name"=>{expect(t,8)?;unique(&name)?;let v=c.string()?;if !resource_name(v){return Err(Error::ResourceName)}name=Some(v);}
            b"Properties"=>{expect(t,10)?;if props_seen{return Err(Error::DuplicateField)}props_seen=true;n=parse_properties(c,depth+1,&mut props)?;}
            _=>c.skip(t,depth+1)?,
        }
    }
    visit(name.ok_or(Error::MissingField)?,&props[..n]);Ok(())
}

#[derive(Clone,Copy)]
pub struct BlockStates<'a>{
    palette_bytes:&'a[u8],palette_len:usize,words:Option<&'a[u8]>,bits:u32
}
impl fmt::Debug for BlockStates<'_>{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        f.debug_struct("BlockStates").field("palette_len",&self.palette_len)
            .field("raw_long_bytes",&self.words.map(|v|v.len())).field("bits",&self.bits).finish()
    }
}
impl<'a> BlockStates<'a>{
    pub const fn palette_len(&self)->usize{self.palette_len}
    /// Exact original big-endian long bytes; None and Some(empty) are distinct.
    pub const fn raw_long_data(&self)->Option<&'a[u8]>{self.words}
    pub const fn bits_per_index(&self)->u32{self.bits}
    /// Source palette order; property order canonicalized by raw ASCII key.
    /// All content was validated before this view existed. Stack-only
    /// replay of borrowed metadata; names/values point into original input.
    pub fn visit_palette(&self,mut visit:impl FnMut(&'a[u8],&[Property<'a>]))->Result<(),Error>{
        let mut c=Cursor::new(self.palette_bytes)?;c.charge(5,self.palette_len)?;
        for _ in 0..self.palette_len{visit_state(&mut c,5,&mut visit)?;}c.end()
    }
    /// Padded 1.21-style array (x-fastest,z-next,y-last). Only validated
    /// indices, no native state identity mapping. Absent/empty data for a
    /// single-entry palette represents implicit index zero.
    pub fn index_at(&self,index:usize)->Option<u16>{
        if index>=CELLS_PER_SECTION{return None}
        let Some(words)=self.words.filter(|w|!w.is_empty())else{return Some(0)};
        let per=64/self.bits as usize;let at=8*(index/per);
        let v=u64::from_be_bytes(words.get(at..at+8)?.try_into().ok()?);
        Some(((v>>((index%per)*self.bits as usize))&((1u64<<self.bits)-1))as u16)
    }
}
fn parse_blocks<'a>(c:&mut Cursor<'a>,depth:usize)->Result<BlockStates<'a>,Error>{
    let mut palette=None;let mut words=None;
    while let Some((t,key))=c.field(depth+1)?{
        match key{
            b"palette"=>{
                expect(t,9)?;unique(&palette)?;
                let(item,count)=c.list()?;if item!=10||!(1..=CELLS_PER_SECTION).contains(&count){return Err(Error::PaletteSize)}
                c.charge(depth+2,count)?;
                let a=c.pos;for _ in 0..count{visit_state(c,depth+2,|_,_|{})?;}
                palette=Some((count,&c.data[a..c.pos]));
            }
            b"data"=>{expect(t,12)?;unique(&words)?;let count=c.len()?;if count>CELLS_PER_SECTION{return Err(Error::StateWordCount)}words=Some(c.bytes(count,8)?);}
            _=>c.skip(t,depth+1)?,
        }
    }
    let(palette_len,palette_bytes)=palette.ok_or(Error::MissingField)?;
    let bits=(usize::BITS-(palette_len-1).leading_zeros()).max(4);
    let per=64/bits as usize;
    let b=BlockStates{palette_bytes,palette_len,words,bits};
    if palette_len!=1||words.is_some_and(|w|!w.is_empty()){
        let w=words.ok_or(Error::StateWordCount)?;
        if w.len()!=8*CELLS_PER_SECTION.div_ceil(per){return Err(Error::StateWordCount)}
        // Check every used cell (even unqueried), ignore unused padding bits.
        let mut left=CELLS_PER_SECTION;
        let mask=(1u64<<bits)-1;
        for chunk in w.chunks_exact(8){
            let mut value=u64::from_be_bytes(chunk.try_into().map_err(|_|Error::Truncated)?);
            let n=left.min(per);
            for _ in 0..n{if (value&mask)>=palette_len as u64{return Err(Error::StateIndex)}value>>=bits;}
            left-=n;
        }
        if left!=0{return Err(Error::StateWordCount)}
    }
    Ok(b)
}

#[derive(Debug,Clone,Copy)]
pub struct Section<'a>{y:i8,blocks:Option<BlockStates<'a>>}
impl<'a> Section<'a>{
    pub const fn y(&self)->i8{self.y}
    /// Missing block_states explicitly remains None (e.g. light-only).
    pub const fn blocks(&self)->Option<&BlockStates<'a>>{self.blocks.as_ref()}
}
fn parse_sections<'a>(c:&mut Cursor<'a>,depth:usize)->Result<Vec<Section<'a>>,Error>{
    let(item,n)=c.list()?;
    if !(item==10||(item==0&&n==0)){return Err(Error::BadListType)}
    if n>MAX_SECTIONS{return Err(Error::SectionLimit)}
    if n>0{c.charge(depth+1,n)?;}
    let mut out=Vec::new();out.try_reserve_exact(n).map_err(|_|Error::Allocation)?;
    let mut seen=[false;256];
    for _ in 0..n{
        let mut y=None;let mut blocks=None;
        while let Some((t,key))=c.field(depth+2)?{
            match key{
                b"Y"=>{expect(t,1)?;unique(&y)?;y=Some(c.byte()? as i8);}
                b"block_states"=>{expect(t,10)?;unique(&blocks)?;blocks=Some(parse_blocks(c,depth+2)?);}
                _=>c.skip(t,depth+2)?,
            }
        }
        let y=y.ok_or(Error::MissingField)?;let slot=y as u8 as usize;
        if seen[slot]{return Err(Error::DuplicateSection)}seen[slot]=true;
        out.push(Section{y,blocks});
    }
    Ok(out)
}
#[derive(Debug)]
pub struct Chunk<'a>{x:i32,z:i32,version:Option<i32>,sections:Vec<Section<'a>>,nodes:usize}
impl<'a> Chunk<'a>{
    pub const fn coordinates(&self)->(i32,i32){(self.x,self.z)}
    pub const fn data_version(&self)->Option<i32>{self.version}
    pub fn sections(&self)->&[Section<'a>]{&self.sections}
    pub const fn node_count(&self)->usize{self.nodes}
}
/// Interpret only modern root xPos/zPos/DataVersion/sections metadata.
/// Recognized fields require correct type and uniqueness, regardless of
/// ordering. Unknown fields are structurally skipped without allocation.
/// This is shape validation, not a claim of universal DataVersion support.
/// A returned immutable view proves full framing, all block palettes and
/// every packed cell index were valid. No partial section can escape.
pub fn parse_chunk(data:&[u8],cx:i32,cz:i32)->Result<Chunk<'_>,Error>{
    let mut c=Cursor::new(data)?;c.root()?;
    let(mut x,mut z,mut version,mut sections)=(None,None,None,None);
    while let Some((t,key))=c.field(1)?{
        match key{
            b"xPos"=>{expect(t,3)?;unique(&x)?;x=Some(c.int()?);}
            b"zPos"=>{expect(t,3)?;unique(&z)?;z=Some(c.int()?);}
            b"DataVersion"=>{expect(t,3)?;unique(&version)?;version=Some(c.int()?);}
            b"sections"=>{expect(t,9)?;unique(&sections)?;sections=Some(parse_sections(&mut c,1)?);}
            _=>c.skip(t,1)?,
        }
    }c.end()?;
    let(x,z)=(x.ok_or(Error::MissingField)?,z.ok_or(Error::MissingField)?);
    if (x,z)!=(cx,cz){return Err(Error::CoordinateMismatch)}
    Ok(Chunk{x,z,version,sections:sections.ok_or(Error::MissingField)?,nodes:c.nodes})
}

#[cfg(test)]
mod tests{
    use super::*;
    fn text(x:&[u8])->Vec<u8>{let mut v=(x.len()as u16).to_be_bytes().to_vec();v.extend(x);v}
    fn field(t:u8,n:&[u8],p:&[u8])->Vec<u8>{let mut v=vec![t];v.extend(text(n));v.extend(p);v}
    fn compound(fields:Vec<Vec<u8>>)->Vec<u8>{let mut v=fields.concat();v.push(0);v}
    fn root(fields:Vec<Vec<u8>>)->Vec<u8>{field(10,b"",&compound(fields))}
    fn list(t:u8,n:usize,body:&[u8])->Vec<u8>{let mut v=vec![t];v.extend((n as i32).to_be_bytes());v.extend(body);v}
    fn array(n:usize,body:&[u8])->Vec<u8>{let mut v=(n as i32).to_be_bytes().to_vec();v.extend(body);v}
    fn state(name:&[u8],props:Vec<Vec<u8>>)->Vec<u8>{compound(vec![field(10,b"Properties",&compound(props)),field(8,b"Name",&text(name))])}
    fn block(states:Vec<Vec<u8>>,data:Option<Vec<u8>>)->Vec<u8>{
        let mut f=vec![];if let Some(words)=data{f.push(field(12,b"data",&array(words.len()/8,&words)))}
        f.push(field(9,b"palette",&list(10,states.len(),&states.concat())));compound(f)
    }
    fn section(y:i8,blocks:Option<Vec<u8>>)->Vec<u8>{let mut f=vec![field(1,b"Y",&[y as u8])];if let Some(b)=blocks{f.push(field(10,b"block_states",&b))}compound(f)}
    fn chunk(sections:Vec<Vec<u8>>,extra:Vec<Vec<u8>>)->Vec<u8>{
        let mut f=vec![field(9,b"sections",&list(10,sections.len(),&sections.concat())),field(3,b"xPos",&(-5i32).to_be_bytes()),field(3,b"zPos",&3i32.to_be_bytes())];f.extend(extra);root(f)
    }
    #[test]fn all_tag_shapes_and_opaque_mutf(){
        let payloads=vec![(1,vec![0xff]),(2,vec![0xff;2]),(3,vec![0xff;4]),(4,vec![0xff;8]),(5,vec![0xff;4]),(6,vec![0xff;8]),
            (7,array(3,&[0,255,127])),(8,text(&[0xc0,0x80,0xed,0xa0,0xbd,0xed,0xb8,0x80])),
            (9,list(9,2,&[list(0,0,&[]),list(1,3,&[0,1,2])].concat())),(10,compound(vec![field(8,b"\xff",&text(b""))])),
            (11,array(2,&[0xff;8])),(12,array(2,&[0xff;16]))];
        let extra=payloads.iter().map(|(t,v)|field(*t,&[0xc0,0x80,*t],v)).collect();
        let data=chunk(vec![],extra);let a=validate_nbt(&data).unwrap();assert_eq!(parse_chunk(&data,-5,3).unwrap().node_count(),a);
        for n in 0..data.len(){assert!(validate_nbt(&data[..n]).is_err());}
        let mut bad=data.clone();bad.push(0);assert_eq!(validate_nbt(&bad),Err(Error::Trailing));
    }
    #[test]fn borrowed_sections_and_palette_indexes(){
        let s1=state(b"example:block",vec![field(8,b"z",&text(b"last")),field(8,b"a",&text(b"first"))]);
        let s2=state(b"example:other",vec![]);
        let d=chunk(vec![section(-4,None),section(127,Some(block(vec![s1,s2],Some([0x1111_1111_1111_1110u64.to_be_bytes();256].concat()))))],vec![]);
        let q=parse_chunk(&d,-5,3).unwrap();assert_eq!(q.coordinates(),(-5,3));assert_eq!(q.node_count(),validate_nbt(&d).unwrap());
        assert!(q.sections()[0].blocks().is_none());let b=q.sections()[1].blocks().unwrap();
        let mut count=0;let base=d.as_ptr()as usize;let end=base+d.len();
        let borrowed=|s:&[u8]|{let x=s.as_ptr()as usize;assert!(base<=x&&x+s.len()<=end)};
        b.visit_palette(|name,props|{borrowed(name);if count==0{assert_eq!(props[0].key,b"a");assert_eq!(props[1].value,b"last");for p in props{borrowed(p.key);borrowed(p.value);}}count+=1;}).unwrap();
        assert_eq!(count,2);borrowed(b.raw_long_data().unwrap());for i in 0..4096{assert_eq!(b.index_at(i),Some(u16::from(i%16!=0)))}assert_eq!(b.index_at(4096),None);
        for n in 0..d.len(){assert!(parse_chunk(&d[..n],-5,3).is_err());}
    }
    #[test]fn singleton_presence_and_unused_bits(){
        for data in [None,Some(vec![]),Some(vec![0;2048])]{
            let present=data.is_some();let d=chunk(vec![section(0,Some(block(vec![state(b"example:one",vec![])],data)))],vec![]);
            let q=parse_chunk(&d,-5,3).unwrap();let b=q.sections()[0].blocks().unwrap();assert_eq!(b.raw_long_data().is_some(),present);assert_eq!(b.index_at(4095),Some(0));
        }
        let states=(0..17).map(|_|state(b"example:one",vec![])).collect();
        // 5-bit indexes, 12 per word, high four bits unused; last word also
        // has unused slots. Padding can be nonzero without becoming a cell.
        let mut words=vec![0xf000000000000000u64;342];words[341]=0xffffffffffF00000;
        let d=chunk(vec![section(0,Some(block(states,Some(words.iter().flat_map(|v|v.to_be_bytes()).collect()))))],vec![]);
        let q=parse_chunk(&d,-5,3).unwrap();assert_eq!(q.sections()[0].blocks().unwrap().index_at(4095),Some(0));
    }
    #[test]fn structural_caps(){
        let nested=|n:usize|{let mut v=vec![];for _ in 0..n{v.extend([10,0,0]);}v.extend(std::iter::repeat_n(0,n));root(vec![v])};
        assert!(validate_nbt(&nested(64)).is_ok());assert_eq!(validate_nbt(&nested(65)),Err(Error::Depth));
        for n in [MAX_NODES-2,MAX_NODES-1]{
            let d=root(vec![field(9,b"N",&list(1,n,&vec![0;n]))]);assert_eq!(validate_nbt(&d).is_ok(),n==MAX_NODES-2);
        }
        let d=root(vec![field(7,b"a",&array(MAX_NBT_BYTES-12,&vec![0;MAX_NBT_BYTES-12]))]);assert_eq!(d.len(),MAX_NBT_BYTES);assert_eq!(validate_nbt(&d),Ok(2));
        let mut large=d;large.push(0);assert_eq!(validate_nbt(&large),Err(Error::Size));
        for bad in [field(9,b"a",&[0,0,0,0,1]),field(9,b"a",&[13,0,0,0,0]),field(7,b"a",&[0xff;4]),field(11,b"a",&[0x7f,0xff,0xff,0xff]),field(13,b"a",&[])]{assert!(validate_nbt(&root(vec![bad])).is_err());}
    }
    #[test]fn narrow_semantic_rejects(){
        let a=state(b"example:a",vec![]);let b=state(b"example:b",vec![]);
        let malformed=vec![
            block(vec![],None),block(vec![a.clone(),b.clone()],None),block(vec![a.clone(),b.clone()],Some(vec![0;8])),
            block(vec![a.clone(),b.clone()],Some([vec![0;2040],0x2000000000000000u64.to_be_bytes().to_vec()].concat())),
            block(vec![state(b"example:\xff",vec![])],None),block(vec![state(b"example:a",vec![field(8,b"x",&text(b"a")),field(8,b"x",&text(b"b"))])],None),
            block(vec![state(b"example:a",vec![field(8,b"x",&text(&[0xc0,0x80]))])],None),
        ];for bs in malformed{let d=chunk(vec![section(0,Some(bs))],vec![]);assert!(parse_chunk(&d,-5,3).is_err());}
        let d=chunk(vec![section(0,None),section(0,None)],vec![]);assert_eq!(parse_chunk(&d,-5,3).unwrap_err(),Error::DuplicateSection);
        let d=chunk(vec![],vec![field(3,b"xPos",&[0;4])]);assert_eq!(parse_chunk(&d,-5,3).unwrap_err(),Error::DuplicateField);
        let d=chunk(vec![],vec![]);assert_eq!(parse_chunk(&d,0,3).unwrap_err(),Error::CoordinateMismatch);
    }
}
