//! Original storage-only native content-pack migration preflight.
//! Actual immutable NMOD1, typed MCS2 and NMIN codecs; no game/user files.
#![forbid(unsafe_code)]
#[path="../native-mod-manifest/manifest.rs"]pub mod manifest;
#[path="../native-mod-crafting/crafting.rs"]pub mod inventory;
#[path="../state-registry-v2/sha256.rs"]mod hash;
pub use manifest::{Pack,BoundItem,assemble};pub use inventory::{Inventory,Stack};
pub use manifest::registry::{Registry,Section,StateId};
use manifest::registry;
use std::collections::BTreeSet;
const FIRST:u16=manifest::FIRST_ITEM_ID;
const BI:u16=registry::BUILTIN_COUNT;const EXT:u16=registry::EXTENSION_START;
pub const MAX_ITEM_ROWS:usize=manifest::MAX_ITEMS;
pub const MAX_STATE_ROWS:usize=BI as usize+registry::MAX_EXTENSIONS;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Kind{Item,State}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Index{Sorted,Direct}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Unmapped{Missing,StackChanged,KindChanged,LinkChanged,CanonicalChanged}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Mapping{Mapped(u16),Unmapped(Unmapped)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Error{Identity,Limit,Conflict,Allocation,UnknownSource{kind:Kind,raw:u16},Unmapped{kind:Kind,position:usize,raw:u16,reason:Unmapped},Stale,NonCanonical,Inventory(inventory::Error),Registry(registry::Error),Manifest(manifest::Error)}
impl From<inventory::Error>for Error{fn from(e:inventory::Error)->Self{Self::Inventory(e)}}
impl From<registry::Error>for Error{fn from(e:registry::Error)->Self{Self::Registry(e)}}
impl From<manifest::Error>for Error{fn from(e:manifest::Error)->Self{Self::Manifest(e)}}
type R<T>=Result<T,Error>;
#[repr(u8)]#[derive(Clone,Copy,Debug,PartialEq,Eq)]enum Code{Mapped=0,Missing=1,Stack=2,Kind=3,Link=4,Canonical=5}
#[repr(C)]#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Value{target:u16,code:Code,reserved:u8}
impl Value{fn mapped(raw:u16)->Self{Self{target:raw,code:Code::Mapped,reserved:0}}fn unmapped(code:Code)->Self{assert_ne!(code,Code::Mapped);Self{target:0,code,reserved:0}}
 fn mapping(self)->Mapping{match self.code{Code::Mapped=>Mapping::Mapped(self.target),Code::Missing=>Mapping::Unmapped(Unmapped::Missing),Code::Stack=>Mapping::Unmapped(Unmapped::StackChanged),Code::Kind=>Mapping::Unmapped(Unmapped::KindChanged),Code::Link=>Mapping::Unmapped(Unmapped::LinkChanged),Code::Canonical=>Mapping::Unmapped(Unmapped::CanonicalChanged)}}}
#[repr(C)]#[derive(Clone,Copy,Debug,PartialEq,Eq)]struct Row{source:u16,value:Value}
const _:()=assert!(size_of::<Value>()==4);const _:()=assert!(size_of::<Row>()==6);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct MappingRow{pub source:u16,pub mapping:Mapping}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct CanonicalRow<'a>{pub source:u16,pub source_identity:&'a str,pub mapping:Mapping,pub target_identity:Option<&'a str>}
fn source_index(k:Kind,raw:u16)->Option<usize>{match k{Kind::Item=>raw.checked_sub(FIRST).map(usize::from),Kind::State=>if raw<BI{Some(raw as usize)}else{raw.checked_sub(EXT).map(|n|BI as usize+n as usize)}}}
fn source_raw(k:Kind,i:usize)->u16{match k{Kind::Item=>FIRST+i as u16,Kind::State=>if i<BI as usize{i as u16}else{EXT+(i-BI as usize)as u16}}}
enum Table{Sorted(Vec<Row>),Direct(Vec<Value>)}
impl Table{
 fn from_rows(k:Kind,rows:Vec<Row>,index:Index)->R<Self>{
    for(i,r)in rows.iter().enumerate(){if r.source!=source_raw(k,i){return Err(Error::Conflict)}}
    match index{Index::Sorted=>Ok(Self::Sorted(rows)),Index::Direct=>{
      // Explicit exact-value table, no source ID field needed after
      // checking actual contiguous item or builtin/extension ID sequence.
      let mut v=Vec::new();v.try_reserve_exact(rows.len()).map_err(|_|Error::Allocation)?;if v.capacity()!=rows.len(){return Err(Error::Allocation)}for r in rows{v.push(r.value)}Ok(Self::Direct(v))
    }}
 }
 fn len(&self)->usize{match self{Self::Sorted(v)=>v.len(),Self::Direct(v)=>v.len()}}
 fn bytes(&self)->usize{match self{Self::Sorted(v)=>v.capacity()*size_of::<Row>(),Self::Direct(v)=>v.capacity()*size_of::<Value>()}}
 fn row(&self,k:Kind,i:usize)->Row{match self{Self::Sorted(v)=>v[i],Self::Direct(v)=>Row{source:source_raw(k,i),value:v[i]}}}
 fn lookup(&self,k:Kind,raw:u16)->Option<Value>{match self{Self::Sorted(v)=>v.binary_search_by_key(&raw,|r|r.source).ok().map(|i|v[i].value),Self::Direct(v)=>source_index(k,raw).and_then(|i|v.get(i)).copied()}}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Counts{pub mapped:usize,pub missing:usize,pub stack_changed:usize,pub kind_changed:usize,pub link_changed:usize,pub canonical_changed:usize}
impl Counts{fn observe(&mut self,v:Value){match v.code{Code::Mapped=>self.mapped+=1,Code::Missing=>self.missing+=1,Code::Stack=>self.stack_changed+=1,Code::Kind=>self.kind_changed+=1,Code::Link=>self.link_changed+=1,Code::Canonical=>self.canonical_changed+=1}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Identity{pub old_pack:[u8;32],pub new_pack:[u8;32],pub old_registry:[u8;32],pub new_registry:[u8;32],pub old_recipe_definitions:[u8;32],pub new_recipe_definitions:[u8;32],pub plan:[u8;32]}
impl Identity{pub fn pack_changed(self)->bool{self.old_pack!=self.new_pack}pub fn registry_changed(self)->bool{self.old_registry!=self.new_registry}pub fn declared_recipes_changed(self)->bool{self.old_recipe_definitions!=self.new_recipe_definitions}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Memory{pub items:usize,pub states:usize,pub item_backing:usize,pub state_backing:usize}
impl Memory{pub fn backing(self)->usize{self.item_backing+self.state_backing}}
pub struct MigrationPlan<'a>{old:&'a Pack,new:&'a Pack,identity:Identity,items:Table,states:Table,items_count:Counts,states_count:Counts,index:Index}
fn digest(b:&[u8])->[u8;32]{let mut h=hash::Sha256::new();h.update(b);h.finish()}
fn name(h:&mut hash::Sha256,s:&str){h.update(&(s.len()as u16).to_le_bytes());h.update(s.as_bytes())}
/// Canonical declared shapeless recipe definitions by actual item *name*
/// rather than raw pack IDs. Not a gameplay/crafting compatibility proof.
fn recipe_definitions(pack:&Pack)->R<[u8;32]>{let mut h=hash::Sha256::new();h.update(b"OpenCore-native-migration-recipe-declarations-v1\0");h.update(&(pack.recipes().len()as u32).to_le_bytes());
 let mut previous_name=None;for r in pack.recipes(){if previous_name.is_some_and(|p:&str|p>=r.name.as_str()){return Err(Error::Conflict)}previous_name=Some(r.name.as_str());name(&mut h,&r.name);let(id,c)=r.output;name(&mut h,&pack.item(pack.bind_item_raw(id.raw(),pack.fingerprint())?)?.name);h.update(&[c]);h.update(&(r.ingredients.len()as u16).to_le_bytes());
  // Actual ingredient IDs ordered by canonical item name allocation.
  let mut prev=None;for &(id,count)in &r.ingredients{let item=pack.item(pack.bind_item_raw(id.raw(),pack.fingerprint())?)?;if prev.is_some_and(|p:&str|p>=item.name.as_str()){return Err(Error::Conflict)}prev=Some(item.name.as_str());name(&mut h,&item.name);h.update(&[count]);}
 }Ok(h.finish())}
fn push_checked(rows:&mut Vec<Row>,target:&mut BTreeSet<u16>,counts:&mut Counts,source:u16,value:Value)->R<()>{
 if rows.last().is_some_and(|r|r.source>=source){return Err(Error::Conflict)}if value.code==Code::Mapped&&!target.insert(value.target){return Err(Error::Conflict)}counts.observe(value);rows.push(Row{source,value});Ok(())
}
fn verify_limits(p:&Pack)->R<()>{if p.items().len()>MAX_ITEM_ROWS||p.registry().len()<BI as usize||p.registry().len()>MAX_STATE_ROWS||p.recipes().len()>manifest::MAX_RECIPES{return Err(Error::Limit)}Ok(())}
fn allocate_rows(n:usize)->R<Vec<Row>>{let mut v=Vec::new();v.try_reserve_exact(n).map_err(|_|Error::Allocation)?;if v.capacity()!=n{return Err(Error::Allocation)}Ok(v)}
impl<'a>MigrationPlan<'a>{
 /// Immutable plans bind both exact versions/registries, not a user
 /// editable numeric mapping. Only identical canonical storage identity
 /// and exact stack/kind/link semantics map; missing/changed explicit.
 pub fn new(old:&'a Pack,new:&'a Pack,index:Index)->R<Self>{
    verify_limits(old)?;verify_limits(new)?;
    let mut state_rows=allocate_rows(old.registry().len())?;let mut seen=BTreeSet::new();let mut states_count=Counts::default();
    for i in 0..old.registry().len(){let raw=source_raw(Kind::State,i);let id=old.registry().from_raw(raw).ok_or(Error::Conflict)?;let canonical=old.registry().canonical(id).ok_or(Error::Conflict)?;
      let value=match new.registry().parse_line(canonical){Ok(target)=>if new.registry().canonical(target)==Some(canonical){Value::mapped(target.raw())}else{Value::unmapped(Code::Canonical)},Err(_)=>Value::unmapped(Code::Missing)};
      push_checked(&mut state_rows,&mut seen,&mut states_count,raw,value)?;
    }
    let mut item_rows=allocate_rows(old.items().len())?;let mut seen=BTreeSet::new();let mut items_count=Counts::default();
    for(i,o)in old.items().iter().enumerate(){let source=source_raw(Kind::Item,i);if o.id.raw()!=source{return Err(Error::Conflict)}
      let value=if let Some(bound)=new.item_by_name(&o.name){let n=new.item(bound)?;if n.name!=o.name{return Err(Error::Conflict)}
        if n.max_stack!=o.max_stack{Value::unmapped(Code::Stack)}else{match(&o.kind,&n.kind){
          (manifest::ItemKind::Plain,manifest::ItemKind::Plain)=>Value::mapped(n.id.raw()),
          (manifest::ItemKind::BlockState(os),manifest::ItemKind::BlockState(ns))=>{
            let oldline=old.registry().canonical(*os).ok_or(Error::Conflict)?;let newline=new.registry().canonical(*ns).ok_or(Error::Conflict)?;
            if oldline!=newline{Value::unmapped(Code::Link)}else{let mapped=state_rows.get(source_index(Kind::State,os.raw()).ok_or(Error::Conflict)?).ok_or(Error::Conflict)?;if mapped.source!=os.raw()||mapped.value.mapping()!=Mapping::Mapped(ns.raw()){return Err(Error::Conflict)}Value::mapped(n.id.raw())}},
          _=>Value::unmapped(Code::Kind),
        }}
      }else{Value::unmapped(Code::Missing)};
      push_checked(&mut item_rows,&mut seen,&mut items_count,source,value)?;
    }
    let mut identity=Identity{old_pack:old.fingerprint(),new_pack:new.fingerprint(),old_registry:old.registry().fingerprint(),new_registry:new.registry().fingerprint(),old_recipe_definitions:recipe_definitions(old)?,new_recipe_definitions:recipe_definitions(new)?,plan:[0;32]};
    let mut h=hash::Sha256::new();h.update(b"OpenCore-native-storage-migration-v1\0");for fp in [identity.old_pack,identity.new_pack,identity.old_registry,identity.new_registry,identity.old_recipe_definitions,identity.new_recipe_definitions]{h.update(&fp)}
    // Canonical sorted rows/explicit statuses, independent of representation.
    for rows in [&item_rows,&state_rows]{h.update(&(rows.len()as u32).to_le_bytes());for r in rows{h.update(&r.source.to_le_bytes());h.update(&[r.value.code as u8]);h.update(&r.value.target.to_le_bytes());}}
    identity.plan=h.finish();let items=Table::from_rows(Kind::Item,item_rows,index)?;let states=Table::from_rows(Kind::State,state_rows,index)?;
    Ok(Self{old,new,identity,items,states,items_count,states_count,index})
 }
 pub fn identity(&self)->Identity{self.identity}
 pub fn index(&self)->Index{self.index}
 pub fn counts(&self,k:Kind)->Counts{match k{Kind::Item=>self.items_count,Kind::State=>self.states_count}}
 fn table(&self,k:Kind)->&Table{match k{Kind::Item=>&self.items,Kind::State=>&self.states}}
 pub fn rows(&self,k:Kind)->impl ExactSizeIterator<Item=MappingRow>+'_ {let t=self.table(k);(0..t.len()).map(move |i|{let r=t.row(k,i);MappingRow{source:r.source,mapping:r.value.mapping()}})}
 /// Inspect all canonical mappings (including every unmapped named row)
 /// without cloning names or accepting externally supplied raw mapping.
 pub fn canonical_rows(&self,k:Kind)->impl ExactSizeIterator<Item=CanonicalRow<'_>>+'_ {self.rows(k).map(move |r|{
    let label=|p:&'a Pack,raw:u16|->&'a str{match k{Kind::Item=>&p.item(p.bind_item_raw(raw,p.fingerprint()).expect("verified plan raw")).expect("verified item").name,Kind::State=>p.registry().canonical(p.registry().from_raw(raw).expect("verified state raw")).expect("verified canonical")}};
    CanonicalRow{source:r.source,source_identity:label(self.old,r.source),mapping:r.mapping,target_identity:match r.mapping{Mapping::Mapped(v)=>Some(label(self.new,v)),Mapping::Unmapped(_)=>None}}
 })}

 pub fn memory(&self)->Memory{Memory{items:self.items.len(),states:self.states.len(),item_backing:self.items.bytes(),state_backing:self.states.bytes()}}
 fn lookup(&self,k:Kind,raw:u16)->R<Mapping>{self.table(k).lookup(k,raw).map(Value::mapping).ok_or(Error::UnknownSource{kind:k,raw})}
 pub fn lookup_item_raw(&self,old_pack:[u8;32],raw:u16)->R<Mapping>{if old_pack!=self.identity.old_pack{return Err(Error::Identity)}self.lookup(Kind::Item,raw)}
 pub fn lookup_state_raw(&self,old_pack:[u8;32],old_registry:[u8;32],raw:u16)->R<Mapping>{if old_pack!=self.identity.old_pack||old_registry!=self.identity.old_registry{return Err(Error::Identity)}self.lookup(Kind::State,raw)}
 fn required(&self,k:Kind,raw:u16,position:usize)->R<u16>{match self.lookup(k,raw)?{Mapping::Mapped(t)=>Ok(t),Mapping::Unmapped(reason)=>Err(Error::Unmapped{kind:k,position,raw,reason})}}
 /// Whole live-slot migration dry-run. Unused unmapped rows remain in
 /// explicit plan; any present unmapped slot rejects all. No old owner
 /// mutation, no file IO, actual Pack/inventory codec validation.
 pub fn prepare_inventory(&self,source:&Inventory)->R<PreparedInventory>{
    if source.fingerprint()!=self.identity.old_pack{return Err(Error::Identity)}let revision=source.revision();let source_bytes=source.save();
    let mut slots=[None;inventory::MAX_SLOTS];let mut occupied=0;let mut rewritten=0;let mut items=0u16;
    for (i,v)in slots[..source.len()].iter_mut().enumerate(){if let Some(s)=source.get_slot(self.old,i)?{let raw=s.item.id().raw();let target=self.required(Kind::Item,raw,i)?;
      let item=self.new.bind_item_raw(target,self.identity.new_pack)?;*v=Some(Stack{item,count:s.count});occupied+=1;rewritten+=usize::from(target!=raw);items+=u16::from(s.count);
    }}
    let target=Inventory::from_slots(self.new,&slots[..source.len()])?;let bytes=target.save();let checked=Inventory::load(self.new,&bytes)?;if checked!=target{return Err(Error::Conflict)}
    let receipt=InventoryReceipt{identity:self.identity,source_revision:revision,source_sha256:digest(&source_bytes),target_sha256:digest(&bytes),slots:source.len(),occupied,rewritten,items,source_bytes:source_bytes.len(),target_bytes:bytes.len()};
    Ok(PreparedInventory{receipt,source_bytes,target_bytes:bytes,target})
 }
 /// Actual checked NMIN load, then dry-run. NMIN does not serialize
 /// revision: loaded owner begins at revision1, not purported live revision.
 pub fn prepare_inventory_bytes(&self,source:&[u8])->R<PreparedInventory>{let old=Inventory::load(self.old,source)?;let prepared=self.prepare_inventory(&old)?;if prepared.source_bytes!=source{return Err(Error::NonCanonical)}Ok(prepared)}
 /// Whole MCS2 section conversion dry-run. Header embeds old registry fp
 /// not Pack fp; caller's exact old Pack scope is an explicit declaration,
 /// not physical file provenance. No raw user IDs/air substitution, no
 /// mutable section/owner or file operation. Actual codecs construct and
 /// roundtrip target with identical aligned origin and canonical cell text.
 pub fn migrate_section(&self,old_pack:[u8;32],input:&[u8])->R<SectionMigration>{
    if old_pack!=self.identity.old_pack{return Err(Error::Identity)}let source=Section::load(input,self.old.registry())?;let mut lines=Vec::new();lines.try_reserve_exact(registry::CELLS).map_err(|_|Error::Allocation)?;if lines.capacity()!=registry::CELLS{return Err(Error::Allocation)}let mut rewritten=0;
    for(i,s)in source.cells().iter().enumerate(){let raw=s.raw();let t=self.required(Kind::State,raw,i)?;let id=self.new.registry().from_raw(t).ok_or(Error::Conflict)?;let line=self.new.registry().canonical(id).ok_or(Error::Conflict)?;
      if self.old.registry().canonical(*s)!=Some(line){return Err(Error::Conflict)}rewritten+=usize::from(t!=raw);lines.push(line);
    }
    let target=Section::from_lines(source.origin(),self.new.registry(),&lines)?;for(i,(s,t))in source.cells().iter().zip(target.cells()).enumerate(){if self.required(Kind::State,s.raw(),i)?!=t.raw(){return Err(Error::Conflict)}}let bytes=target.save(self.new.registry())?;let checked=Section::load(&bytes,self.new.registry())?;if checked!=target{return Err(Error::Conflict)}
    Ok(SectionMigration{identity:self.identity,origin:source.origin(),cells:source.cells().len(),rewritten,source_sha256:digest(input),target_sha256:digest(&bytes),bytes})
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct InventoryReceipt{pub identity:Identity,pub source_revision:u64,pub source_sha256:[u8;32],pub target_sha256:[u8;32],pub slots:usize,pub occupied:usize,pub rewritten:usize,pub items:u16,pub source_bytes:usize,pub target_bytes:usize}
pub struct PreparedInventory{receipt:InventoryReceipt,source_bytes:Vec<u8>,target_bytes:Vec<u8>,target:Inventory}
impl PreparedInventory{
 pub fn receipt(&self)->InventoryReceipt{self.receipt}
 pub fn source_bytes(&self)->&[u8]{&self.source_bytes}
 pub fn target_bytes(&self)->&[u8]{&self.target_bytes}
 pub fn target(&self)->&Inventory{&self.target}
 /// Explicit optional MEMORY-ONLY replacement. Check exact old owner
 /// fingerprint, revision, canonical bytes just before one assignment.
 /// No mutation on mismatch; no serialization/IO after publication.
 /// Same Pack identical data stays unchanged, including old revision.
 /// A new Pack is a new scope, target inventory constructor revision1.
 pub fn commit(self,current:&mut Inventory)->R<bool>{
    if current.fingerprint()!=self.receipt.identity.old_pack||current.revision()!=self.receipt.source_revision||current.save()!=self.source_bytes{return Err(Error::Stale)}
    if self.receipt.identity.old_pack==self.receipt.identity.new_pack&&self.source_bytes==self.target_bytes{return Ok(false)}*current=self.target;Ok(true)
 }
}
pub struct SectionMigration{pub identity:Identity,pub origin:[i32;3],pub cells:usize,pub rewritten:usize,pub source_sha256:[u8;32],pub target_sha256:[u8;32],bytes:Vec<u8>}
impl SectionMigration{pub fn bytes(&self)->&[u8]{&self.bytes}}
#[cfg(test)]#[path="tests.rs"]mod tests;
