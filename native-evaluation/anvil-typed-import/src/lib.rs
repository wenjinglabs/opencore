//! Read-only, storage-only exact imported Anvil section identities.
//! No vanilla/extension state coercion, gameplay import, rendering or writes.
//! Local palette ordinal != registry ID. Unsupported remains explicit.
//! Every distinct canonical stored state survives, even when unused.
#![forbid(unsafe_code)]
use anvil_nbt::{Chunk,Property,BlockStates,CELLS_PER_SECTION,MAX_NBT_BYTES};
use core::fmt;
#[allow(dead_code)]
#[path="../../state-registry-v2/registry.rs"]
mod registry;
#[path="../../state-registry-v2/sha256.rs"]
mod sha256;
pub use registry::StateId;
use sha256::Sha256;
const LIMIT:i32=30_000_000;
const UNKNOWN:u16=u16::MAX;
pub const CELLS:usize=CELLS_PER_SECTION;
pub const BUILTIN_COUNT:u16=registry::BUILTIN_COUNT;
pub const MAX_KEY_BYTES:usize=MAX_NBT_BYTES;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Origin,MissingSection,MissingBlocks,Allocation,Length,Index,Registry,Nbt}
impl fmt::Display for Error{fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{write!(f,"{self:?}")}}
impl std::error::Error for Error{}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Mapping{ExactBuiltin(StateId),Unsupported}
#[derive(Clone,Copy)]
struct Record{start:u32,end:u32,code:u16}
impl Record{
    const EMPTY:Self=Self{start:0,end:0,code:UNKNOWN};
    fn key<'a>(&self,arena:&'a[u8])->&'a[u8]{&arena[self.start as usize..self.end as usize]}
}
#[derive(Clone,Copy)]
struct Source{start:u32,end:u32,local:u16,keep:bool}
impl Source{
    fn key<'a>(&self,arena:&'a[u8])->&'a[u8]{&arena[self.start as usize..self.end as usize]}
}
fn reserve<T>(v:&mut Vec<T>,n:usize)->Result<(),Error>{v.try_reserve_exact(n).map_err(|_|Error::Allocation)}
fn append_text(out:&mut Vec<u8>,value:&[u8]){out.extend_from_slice(&(value.len()as u16).to_be_bytes());out.extend_from_slice(value);}
fn grow_arena(out:&mut Vec<u8>,add:usize)->Result<(),Error>{
    let needed=out.len().checked_add(add).filter(|&n|n<=MAX_KEY_BYTES).ok_or(Error::Length)?;
    if needed>out.capacity(){
        let target=needed.max(out.capacity().saturating_mul(2).max(64).min(MAX_KEY_BYTES));
        reserve(out,target-out.len())?;
    }
    Ok(())
}
fn key_len(name:&[u8],props:&[Property<'_>])->usize{
    4+name.len()+props.iter().map(|p|4+p.key.len()+p.value.len()).sum::<usize>()
}
fn key_append(out:&mut Vec<u8>,name:&[u8],props:&[Property<'_>])->Result<(u32,u32),Error>{
    let add=key_len(name,props);
    grow_arena(out,add)?;
    let start=out.len()as u32;
    append_text(out,name);out.extend_from_slice(&(props.len()as u16).to_be_bytes());
    for p in props{append_text(out,p.key);append_text(out,p.value);}
    Ok((start,out.len()as u32))
}
fn key_string<'a>(rest:&mut &'a[u8])->&'a str{
    // Private, length-framed bytes are constructed from validated printable
    // ASCII; no public constructor from arbitrary key bytes.
    let n=u16::from_be_bytes(rest[..2].try_into().unwrap())as usize;
    let value=&rest[2..2+n];*rest=&rest[2+n..];
    std::str::from_utf8(value).expect("validated ASCII state identity")
}
#[derive(Clone,Copy)]
pub struct State<'a>{key:&'a[u8],mapping:Mapping}
impl<'a> State<'a>{
    pub const fn identity_key(self)->&'a[u8]{self.key}
    pub const fn mapping(self)->Mapping{self.mapping}
    pub fn name(self)->&'a str{let mut v=self.key;key_string(&mut v)}
    pub fn properties(self)->Properties<'a>{
        let mut v=self.key;key_string(&mut v);
        let n=u16::from_be_bytes(v[..2].try_into().unwrap());
        Properties{rest:&v[2..],remaining:n}
    }
}
pub struct Properties<'a>{rest:&'a[u8],remaining:u16}
impl<'a> Iterator for Properties<'a>{
    type Item=(&'a str,&'a str);
    fn next(&mut self)->Option<Self::Item>{
        if self.remaining==0{return None}
        self.remaining-=1;
        Some((key_string(&mut self.rest),key_string(&mut self.rest)))
    }
    fn size_hint(&self)->(usize,Option<usize>){let n=self.remaining as usize;(n,Some(n))}
}
impl ExactSizeIterator for Properties<'_>{}
/// Construct once and share across imports. Only the fixed v2 registry's
/// canonical builtins, never extension manifests or caller-defined IDs.
/// The trusted mapping is validated by parse->id->canonical roundtrip.
pub struct Builtins{arena:Vec<u8>,records:Vec<(Record,StateId)>,fingerprint:[u8;32]}
impl Builtins{
    pub fn new()->Result<Self,Error>{
        let r=registry::Registry::builtin_only();
        let fingerprint=r.fingerprint();
        let mut arena=Vec::new();let mut records=Vec::new();
        reserve(&mut records,BUILTIN_COUNT as usize)?;
        for raw in 0..BUILTIN_COUNT{
            let id=r.from_raw(raw).ok_or(Error::Registry)?;
            let line=r.canonical(id).ok_or(Error::Registry)?;
            if r.parse_line(line).map_err(|_|Error::Registry)?!=id{return Err(Error::Registry)}
            let decoded=registry::decode_builtin(raw).ok_or(Error::Registry)?;
            if decoded.id()!=id||decoded.canonical()!=line{return Err(Error::Registry)}
            let mut parts=line.split('\t');let name=parts.next().ok_or(Error::Registry)?.as_bytes();
            let mut props=[Property{key:b"",value:b""};16];let mut n=0;
            for field in parts{
                let(k,v)=field.split_once('=').ok_or(Error::Registry)?;
                if n>=props.len(){return Err(Error::Registry)}
                props[n]=Property{key:k.as_bytes(),value:v.as_bytes()};n+=1;
            }
            if props[..n].windows(2).any(|p|p[0].key>=p[1].key){return Err(Error::Registry)}
            let(start,end)=key_append(&mut arena,name,&props[..n])?;
            records.push((Record{start,end,code:raw},id));
        }
        records.sort_unstable_by(|a,b|a.0.key(&arena).cmp(b.0.key(&arena)));
        if records.windows(2).any(|p|p[0].0.key(&arena)==p[1].0.key(&arena)){return Err(Error::Registry)}
        Ok(Self{arena,records,fingerprint})
    }
    pub const fn fingerprint(&self)->[u8;32]{self.fingerprint}
    pub fn backing_capacity_bytes(&self)->usize{self.arena.capacity()+self.records.capacity()*size_of::<(Record,StateId)>()}
    fn lookup(&self,key:&[u8])->Option<StateId>{
        self.records.binary_search_by(|r|r.0.key(&self.arena).cmp(key)).ok().map(|i|self.records[i].1)
    }

}

pub fn checked_origin(cx:i32,sy:i8,cz:i32)->Result<[i32;3],Error>{
    let o=[cx.checked_mul(16).ok_or(Error::Origin)?,i32::from(sy)*16,cz.checked_mul(16).ok_or(Error::Origin)?];
    if o.iter().any(|&v|v < -LIMIT||v > LIMIT-15){return Err(Error::Origin)}
    Ok(o)
}
fn bits_for(n:usize)->u8{(usize::BITS-(n-1).leading_zeros())as u8}
fn pack_set(bytes:&mut[u8],bits:u8,i:usize,value:u16){
    if bits==0{return}
    let offset=i*bits as usize;let at=offset/8;let shift=offset%8;
    let word=u32::from(value)<<shift;let n=(shift+bits as usize).div_ceil(8);
    for j in 0..n{bytes[at+j]|=(word>>(8*j))as u8;}
}
fn pack_get(bytes:&[u8],bits:u8,i:usize)->u16{
    if bits==0{return 0}
    let offset=i*bits as usize;let at=offset/8;let shift=offset%8;
    let n=(shift+bits as usize).div_ceil(8);let mut word=0u32;
    for j in 0..n{word|=u32::from(bytes[at+j])<<(8*j);}
    ((word>>shift)&((1u32<<bits)-1))as u16
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Memory{
    pub canonical_bytes:usize,
    pub canonical_capacity:usize,
    pub palette_capacity_bytes:usize,
    pub packed_bytes:usize,
    pub packed_capacity:usize,
    /// Capacity of temporary source descriptors + sorting ordinals.
    pub scratch_capacity_bytes:usize,
    /// Sum of simultaneous owned backing capacities at construction peak;
    /// excludes original NBT, shared Builtins, stack and allocator metadata.
    pub build_peak_capacity_bytes:usize,
}
impl Memory{pub fn retained_capacity_bytes(self)->usize{self.canonical_capacity+self.palette_capacity_bytes+self.packed_capacity}}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Coverage{pub exact_builtin_cells:usize,pub unsupported_cells:usize,pub exact_builtin_entries:usize,pub unsupported_entries:usize}
pub struct ImportedSection{
    origin:[i32;3],palette:Vec<Record>,arena:Vec<u8>,packed:Vec<u8>,bits:u8,
    source_entries:usize,builtin_fingerprint:[u8;32],palette_fingerprint:[u8;32],section_fingerprint:[u8;32],
    coverage:Coverage,memory:Memory
}
impl fmt::Debug for ImportedSection{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        f.debug_struct("ImportedSection").field("palette_len",&self.palette.len()).field("bits",&self.bits).field("coverage",&self.coverage).field("memory",&self.memory).finish()
    }
}
impl ImportedSection{
    pub const fn origin(&self)->[i32;3]{self.origin}
    pub fn palette_len(&self)->usize{self.palette.len()}
    pub const fn source_palette_len(&self)->usize{self.source_entries}
    pub const fn bits(&self)->u8{self.bits}
    pub fn packed_indices(&self)->&[u8]{&self.packed}
    pub const fn memory(&self)->Memory{self.memory}
    pub const fn coverage(&self)->Coverage{self.coverage}
    pub const fn builtin_fingerprint(&self)->[u8;32]{self.builtin_fingerprint}
    pub const fn palette_fingerprint(&self)->[u8;32]{self.palette_fingerprint}
    pub const fn section_fingerprint(&self)->[u8;32]{self.section_fingerprint}
    pub fn state(&self,local:u16)->Option<State<'_>>{
        let r=self.palette.get(local as usize)?;
        let mapping=if r.code==UNKNOWN{Mapping::Unsupported}else{
            Mapping::ExactBuiltin(registry::decode_builtin(r.code).expect("validated builtin code").id())
        };
        Some(State{key:r.key(&self.arena),mapping})
    }
    pub fn local_index(&self,i:usize)->Option<u16>{if i>=CELLS{None}else{Some(pack_get(&self.packed,self.bits,i))}}
    pub fn at(&self,i:usize)->Option<State<'_>>{self.state(self.local_index(i)?)}
}
fn fingerprints(origin:[i32;3],palette:&[Record],arena:&[u8],bits:u8,packed:&[u8])->([u8;32],[u8;32]){
    let mut h=Sha256::new();h.update(b"OpenCore-anvil-import-palette-v1\0");h.update(&(palette.len()as u16).to_be_bytes());
    for r in palette{let key=r.key(arena);h.update(&(key.len()as u32).to_be_bytes());h.update(key);}
    let p=h.finish();let mut s=Sha256::new();s.update(b"OpenCore-anvil-import-section-v1\0");
    for v in origin{s.update(&v.to_be_bytes());}s.update(&p);s.update(&[bits]);s.update(&(packed.len()as u32).to_be_bytes());s.update(packed);
    (p,s.finish())
}

/// Convert one already validated modern section. No partial section result.
/// Caller may release the source NBT after successful construction; all exact
/// canonical state identities and compact indices are owned. Light-only and
/// missing records are explicit errors (never synthetic air).
pub fn import_section(chunk:&Chunk<'_>,sy:i8,builtins:&Builtins)->Result<ImportedSection,Error>{
    let(cx,cz)=chunk.coordinates();let origin=checked_origin(cx,sy,cz)?;
    let section=chunk.sections().iter().find(|s|s.y()==sy).ok_or(Error::MissingSection)?;
    import_blocks(origin,section.blocks().ok_or(Error::MissingBlocks)?,builtins)
}
fn import_blocks(origin:[i32;3],blocks:&BlockStates<'_>,builtins:&Builtins)->Result<ImportedSection,Error>{
    let n=blocks.palette_len();if !(1..=CELLS).contains(&n){return Err(Error::Length)}
    let mut source=Vec::new();let mut arena=Vec::new();
    // Size a canonical arena in a no-allocation borrowed pass. This avoids
    // geometric capacity slack in the common (especially uniform) section.
    let mut total=Some(0usize);
    blocks.visit_palette(|name,props|{
        total=total.and_then(|v|v.checked_add(key_len(name,props))).filter(|&v|v<=MAX_KEY_BYTES);
    }).map_err(|_|Error::Nbt)?;
    reserve(&mut arena,total.ok_or(Error::Length)?)?;
    reserve(&mut source,n)?;let mut fail=None;
    blocks.visit_palette(|name,props|{
        if fail.is_none(){
            match key_append(&mut arena,name,props){
                Ok((start,end))=>source.push(Source{start,end,local:0,keep:false}),
                Err(e)=>fail=Some(e),
            }
        }
    }).map_err(|_|Error::Nbt)?;
    if let Some(e)=fail{return Err(e)}
    if source.len()!=n{return Err(Error::Length)}
    let mut order=Vec::new();reserve(&mut order,n)?;order.extend((0..n).map(|i|i as u16));
    order.sort_unstable_by(|&a,&b|source[a as usize].key(&arena).cmp(source[b as usize].key(&arena)).then(a.cmp(&b)));
    let mut distinct=0usize;let mut previous:Option<usize>=None;
    for &ix in &order{
        let i=ix as usize;let separate=previous.is_none_or(|j|source[i].key(&arena)!=source[j].key(&arena));
        if separate{source[i].keep=true;distinct+=1;}
        source[i].local=(distinct-1)as u16;previous=Some(i);
    }
    let mut palette=Vec::new();reserve(&mut palette,distinct)?;palette.resize(distinct,Record::EMPTY);
    let mut write=0usize;
    // Compact exact duplicate canonical bytes in place in original arena
    // order. Destinations never exceed the current source offset; later
    // still-unread records cannot be overwritten.
    for src in &source{
        if src.keep{
            let(start,end)=(src.start as usize,src.end as usize);let len=end-start;
            arena.copy_within(start..end,write);
            palette[src.local as usize]=Record{start:write as u32,end:(write+len)as u32,code:UNKNOWN};write+=len;
        }
    }
    arena.truncate(write);
    let scratch_capacity_bytes=source.capacity()*size_of::<Source>()+order.capacity()*size_of::<u16>();
    let base_capacity=palette.capacity()*size_of::<Record>()+scratch_capacity_bytes;
    let mut compaction_peak=base_capacity+arena.capacity();
    // Exact duplicate source bytes must not permanently retain a large
    // arena. No infallible shrink: allocate compact capacity fallibly and
    // account the temporary coexistence before releasing the old arena.
    if write<total.ok_or(Error::Length)? {
        let mut compact=Vec::new();reserve(&mut compact,write)?;compact.extend_from_slice(&arena);
        compaction_peak=compaction_peak+compact.capacity();
        arena=compact;
    }
    let mut known_entries=0;
    for r in &mut palette{
        if let Some(id)=builtins.lookup(r.key(&arena)){
            r.code=id.raw();known_entries+=1;
        }
    }
    let bits=bits_for(distinct);let length=CELLS*bits as usize/8;
    let mut packed=Vec::new();reserve(&mut packed,length)?;packed.resize(length,0);
    let mut known_cells=0;
    for i in 0..CELLS{
        let src=blocks.index_at(i).ok_or(Error::Index)?as usize;
        let local=source.get(src).ok_or(Error::Index)?.local;
        let r=palette.get(local as usize).ok_or(Error::Index)?;
        if r.code!=UNKNOWN{known_cells+=1}
        pack_set(&mut packed,bits,i,local);
    }
    let (palette_fingerprint,section_fingerprint)=fingerprints(origin,&palette,&arena,bits,&packed);
    let mut memory=Memory{canonical_bytes:arena.len(),canonical_capacity:arena.capacity(),
        palette_capacity_bytes:palette.capacity()*size_of::<Record>(),packed_bytes:packed.len(),packed_capacity:packed.capacity(),
        scratch_capacity_bytes,build_peak_capacity_bytes:0};
    memory.build_peak_capacity_bytes=compaction_peak.max(memory.retained_capacity_bytes()+scratch_capacity_bytes);
    Ok(ImportedSection{origin,palette,arena,packed,bits,source_entries:n,builtin_fingerprint:builtins.fingerprint(),palette_fingerprint,section_fingerprint,
        coverage:Coverage{exact_builtin_cells:known_cells,unsupported_cells:CELLS-known_cells,exact_builtin_entries:known_entries,unsupported_entries:distinct-known_entries},memory})
}

#[cfg(test)]
mod tests{
    use super::*;
    fn text(v:&[u8])->Vec<u8>{let mut b=(v.len()as u16).to_be_bytes().to_vec();b.extend(v);b}
    fn field(t:u8,k:&[u8],v:&[u8])->Vec<u8>{let mut b=vec![t];b.extend(text(k));b.extend(v);b}
    fn comp(fields:Vec<Vec<u8>>)->Vec<u8>{let mut b=fields.concat();b.push(0);b}
    fn state(name:&str,props:&[(&str,&str)])->Vec<u8>{
        comp(vec![field(8,b"Name",&text(name.as_bytes())),field(10,b"Properties",&comp(props.iter().map(|(k,v)|field(8,k.as_bytes(),&text(v.as_bytes()))).collect()))])
    }
    fn chunk(cx:i32,cz:i32,y:i8,states:Option<Vec<Vec<u8>>>,cells:&[u16])->Vec<u8>{
        let mut section=vec![field(1,b"Y",&[y as u8])];
        if let Some(states)=states{
            let n=states.len();
            let mut payload=vec![10];payload.extend((n as i32).to_be_bytes());payload.extend(states.concat());
            let mut f=vec![field(9,b"palette",&payload)];
            if n>1||!cells.is_empty(){
                assert_eq!(cells.len(),CELLS);
                let bits=bits_for(n).max(4)as usize;let per=64/bits;
                let mut data=((CELLS.div_ceil(per))as i32).to_be_bytes().to_vec();
                for part in cells.chunks(per){let w=part.iter().enumerate().fold(0u64,|acc,(i,&v)|acc|(u64::from(v)<<(bits*i)));data.extend(w.to_be_bytes());}
                f.push(field(12,b"data",&data));
            }
            section.push(field(10,b"block_states",&comp(f)));
        }
        let mut list=vec![10,0,0,0,1];list.extend(comp(section));
        field(10,b"",&comp(vec![field(3,b"xPos",&cx.to_be_bytes()),field(3,b"zPos",&cz.to_be_bytes()),field(9,b"sections",&list)]))
    }
    fn owned(cx:i32,cz:i32,y:i8,states:Vec<Vec<u8>>,cells:&[u16],b:&Builtins)->ImportedSection{
        let data=chunk(cx,cz,y,Some(states),cells);let nbt=anvil_nbt::parse_chunk(&data,cx,cz).unwrap();
        import_section(&nbt,y,b).unwrap()
    }
    #[test]fn all_registry_builtins_exact_and_unsupported(){
        let b=Builtins::new().unwrap();let registry=registry::Registry::builtin_only();
        let mut entries=Vec::new();
        for raw in 0..BUILTIN_COUNT{
            let line=registry.canonical(registry.from_raw(raw).unwrap()).unwrap();
            let mut p=line.split('\t');let name=p.next().unwrap();
            let props=p.map(|v|v.split_once('=').unwrap()).collect::<Vec<_>>();
            entries.push(state(name,&props));
        }
        let unknown=[
            ("minecraft:stone",vec![("new","true")]),
            ("minecraft:water",vec![("level","8")]),
            ("minecraft:grass_block",vec![]),
            ("minecraft:oak_log",vec![("axis","X")]),
            ("minecraft:future",vec![]),
            ("example:stone",vec![]),
            ("minecraft:air",vec![("a=b","c")]),
            ("minecraft:air",vec![("a","b=c")]),
        ];
        for(name,props)in &unknown{entries.push(state(name,props));}
        let count=entries.len();
        let cells=(0..CELLS).map(|i|(i%count)as u16).collect::<Vec<_>>();
        let section=owned(0,0,0,entries,&cells,&b);
        for i in 0..CELLS{
            let state=section.at(i).unwrap();let expected=cells[i];
            if expected<BUILTIN_COUNT{assert_eq!(state.mapping(),Mapping::ExactBuiltin(registry.from_raw(expected).unwrap()));}
            else{
                assert_eq!(state.mapping(),Mapping::Unsupported);
                let(n,p)=&unknown[(expected-BUILTIN_COUNT)as usize];
                assert_eq!(state.name(),*n);assert_eq!(state.properties().collect::<Vec<_>>(),*p);
            }
        }
        assert_eq!(section.palette_len(),count);assert_eq!(section.coverage().exact_builtin_entries,115);
        assert_eq!(section.coverage().unsupported_entries,unknown.len());assert_eq!(section.builtin_fingerprint(),registry.fingerprint());
        assert_ne!(section.at(121).unwrap().identity_key(),section.at(122).unwrap().identity_key());
    }
    #[test]fn deterministic_dedup_reorder_owned_and_fingerprints(){
        let b=Builtins::new().unwrap();
        let a=state("example:block",&[("z","two"),("a","one")]);
        let dup=state("example:block",&[("a","one"),("z","two")]);
        let other=state("minecraft:stone",&[]);
        let unused=state("minecraft:other",&[]);
        let v=(0..CELLS).map(|i|(i%3)as u16).collect::<Vec<_>>();
        let q=owned(-3,4,-4,vec![a.clone(),other.clone(),dup.clone(),unused.clone()],&v,&b);
        let v2=v.iter().map(|i|[2,3,0][*i as usize]).collect::<Vec<_>>();
        let alt=owned(-3,4,-4,vec![dup,unused,a,other],&v2,&b);
        assert_eq!(q.source_palette_len(),4);assert_eq!(q.palette_len(),3);
        assert_eq!(q.palette_fingerprint(),alt.palette_fingerprint());assert_eq!(q.section_fingerprint(),alt.section_fingerprint());assert_eq!(q.packed_indices(),alt.packed_indices());
        let mem=q.memory();assert!(mem.build_peak_capacity_bytes>=mem.retained_capacity_bytes()+mem.scratch_capacity_bytes);
        assert_eq!(mem.canonical_bytes,(0..q.palette_len()).map(|i|q.state(i as u16).unwrap().identity_key().len()).sum());
        assert_eq!(mem.canonical_capacity,mem.canonical_bytes);
        for i in 0..CELLS{assert_eq!(q.at(i).unwrap().identity_key(),alt.at(i).unwrap().identity_key());}
        assert_eq!(q.at(0).unwrap().properties().collect::<Vec<_>>(),vec![("a","one"),("z","two")]);
        assert!(q.at(CELLS).is_none());assert!(q.state(3).is_none());
        let moved=owned(-2,4,-4,vec![state("example:block",&[("z","two"),("a","one")]),state("minecraft:stone",&[]),state("example:block",&[("a","one"),("z","two")]),state("minecraft:other",&[])],&v,&b);
        assert_eq!(q.palette_fingerprint(),moved.palette_fingerprint());assert_ne!(q.section_fingerprint(),moved.section_fingerprint());
    }
    #[test]fn packed_every_width_and_max_palette(){
        let b=Builtins::new().unwrap();
        for bits in 0..=12u8{
            let n=if bits==0{1}else{(1usize<<(bits-1))+1};
            let mut packed=vec![0;CELLS*bits as usize/8];
            for i in 0..CELLS{pack_set(&mut packed,bits,i,((i*71+17)%n)as u16);}
            for i in 0..CELLS{assert_eq!(pack_get(&packed,bits,i),((i*71+17)%n)as u16);}
        }
        let n=4096;let states=(0..n).map(|i|state(&format!("example:k_{i:04}"),&[])).collect();
        let cells=(0..CELLS).map(|i|((i*71+17)%n)as u16).collect::<Vec<_>>();
        let s=owned(0,0,0,states,&cells,&b);assert_eq!(s.palette_len(),4096);assert_eq!(s.bits(),12);assert_eq!(s.packed_indices().len(),6144);
        assert_eq!(s.coverage().unsupported_cells,4096);assert_eq!(s.coverage().exact_builtin_cells,0);
        for i in 0..CELLS{assert_eq!(s.at(i).unwrap().name(),format!("example:k_{:04}",cells[i]));}
    }
    #[test]fn uniform_duplicate_high_prop_and_origin_caps(){
        let b=Builtins::new().unwrap();
        let props=(0..64).map(|i|(format!("p{i:02}"),"X".repeat(256))).collect::<Vec<_>>();
        let p=props.iter().map(|(k,v)|(k.as_str(),v.as_str())).collect::<Vec<_>>();
        let unknown=state("example:large",&p);
        let cells=(0..CELLS).map(|i|(i%16)as u16).collect::<Vec<_>>();
        let s=owned(-1_875_000,1_874_999,i8::MIN,vec![unknown;16],&cells,&b);assert_eq!(s.bits(),0);assert_eq!(s.palette_len(),1);
        assert!(s.packed_indices().is_empty());assert_eq!(s.memory().packed_capacity,0);assert_eq!(s.memory().canonical_capacity,s.memory().canonical_bytes);
        assert_eq!(s.coverage().unsupported_cells,CELLS);assert_eq!(s.at(123).unwrap().properties().len(),64);
        assert_eq!(s.origin(),[-30_000_000,-2048,29_999_984]);
        for (x,z)in [(i32::MAX,0),(i32::MIN,0),(1_875_000,0),(-1_875_001,0),(0,1_875_000)]{assert_eq!(checked_origin(x,0,z),Err(Error::Origin));}
        let data=chunk(0,0,0,None,&[]);let q=anvil_nbt::parse_chunk(&data,0,0).unwrap();
        assert_eq!(import_section(&q,0,&b).unwrap_err(),Error::MissingBlocks);
        assert_eq!(import_section(&q,1,&b).unwrap_err(),Error::MissingSection);
    }
}

// Deterministic, bounded read-only exchange; no world-file writes.
pub mod codec;

// Immutable shared identity pool evaluation; no world/game integration.
pub mod intern;
