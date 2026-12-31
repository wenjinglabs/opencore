// SPDX-License-Identifier: Apache-2.0
//! Original declarative manifest prototype. No code execution, download,
//! gameplay, assets, Java interop, or implicit block/item defaults.
#[allow(dead_code)]#[path="../state-registry-v2/registry.rs"]pub mod registry;
#[path="../state-registry-v2/sha256.rs"]mod hash;
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_PACKAGES:usize=32;
pub const MAX_PACKAGE_BYTES:usize=64*1024;
pub const MAX_LINES:usize=1024;
pub const MAX_BLOCKS:usize=512;
pub const MAX_ITEMS:usize=1024;
pub const MAX_RECIPES:usize=1024;
pub const MAX_STATES:usize=4096;
pub const MAX_INGREDIENTS:usize=9;
pub const FIRST_ITEM_ID:u16=256;
const MAX_NAME:usize=96;
const MAX_LINE:usize=512;
const MAX_DEPENDENCIES:usize=31;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Limit,Header,Name,Namespace,Version,Malformed,Number,UnsupportedRecord,UnsupportedBehavior,
    DuplicatePackage,DuplicateDependency,DependencyMissing,DependencyVersion,DependencyCycle,
    DuplicateBlock,DuplicateState,UnknownBlock,MissingBlockState,DuplicateItem,UnknownItem,
    DuplicateRecipe,RecipeConflict,RecipeCycle,Count,UndeclaredDependency,PackMismatch,Registry(registry::Error),
}
type R<T>=Result<T,Error>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Version([u16;3]);
impl Version{
    fn parse(s:&str)->R<Self>{
        let mut it=s.split('.');let mut out=[0u16;3];
        for x in &mut out{
            let part=it.next().ok_or(Error::Version)?;
            if part.is_empty()||part.len()>5||!part.bytes().all(|b|b.is_ascii_digit())||(part.len()>1&&part.starts_with('0')){return Err(Error::Version)}
            *x=part.parse().map_err(|_|Error::Version)?;
        }
        if it.next().is_some(){return Err(Error::Version)} Ok(Self(out))
    }
    fn text(self)->String{format!("{}.{}.{}",self.0[0],self.0[1],self.0[2])}
}
fn ns_ok(s:&str)->bool{!s.is_empty()&&s.len()<=48&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"_.-".contains(&b))}
fn namespace(s:&str)->R<&str>{
    let(n,p)=s.split_once(':').ok_or(Error::Name)?;
    if !ns_ok(n)||p.is_empty()||s.len()>MAX_NAME||!p.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"_.-/".contains(&b)){return Err(Error::Name)}
    Ok(n)
}
fn own(s:&str,owner:&str)->R<()>{
    if namespace(s)?!=owner{return Err(Error::Namespace)}Ok(())
}
fn package_name(s:&str)->R<()>{
    if !ns_ok(s)||matches!(s,"minecraft"|"opencore"){return Err(Error::Namespace)}Ok(())
}
fn count(s:&str)->R<u8>{
    if s.is_empty()||s.len()>2||!s.bytes().all(|b|b.is_ascii_digit())||(s.len()>1&&s.starts_with('0')){return Err(Error::Number)}
    let n=s.parse::<u8>().map_err(|_|Error::Number)?;
    if !(1..=64).contains(&n){return Err(Error::Count)} Ok(n)
}
fn property(s:&str,max:usize,value:bool)->bool{
    !s.is_empty()&&s.len()<=max&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"_.-".contains(&b)||(value&&b"/:".contains(&b)))
}
/// Canonicalize only the order of explicit properties, never values, defaults
/// or namespace. Registry V2 performs its own complete validation afterwards.
fn state_row(fields:&[&str],owner:&str)->R<(String,String)>{
    let name=fields.first().ok_or(Error::Malformed)?;own(name,owner)?;
    if fields.len()-1>registry::MAX_PROPERTIES{return Err(Error::Limit)}
    let mut props=Vec::new();
    for f in &fields[1..]{
        let(k,v)=f.split_once('=').ok_or(Error::Malformed)?;
        if !property(k,64,false)||!property(v,128,true){return Err(Error::Malformed)}
        props.push((k,v));
    }
    props.sort_unstable_by_key(|p|p.0);
    if props.windows(2).any(|p|p[0].0==p[1].0){return Err(Error::DuplicateState)}
    let mut line=(*name).to_owned();
    for(k,v)in props{line.push('\t');line.push_str(k);line.push('=');line.push_str(v);}
    if line.len()>registry::MAX_LINE{return Err(Error::Limit)}
    Ok(((*name).to_owned(),line))
}
#[derive(Clone,Debug,PartialEq,Eq)]
enum RawKind{Plain,Block(String,String)} // block name + exact canonical state
struct RawItem{max_stack:u8,kind:RawKind}
struct RawRecipe{out:String,count:u8,ingredients:Vec<(String,u8)>}
struct Package{
    id:String,version:Version,depends:BTreeMap<String,Version>,blocks:BTreeSet<String>,
    states:BTreeMap<String,String>, // canonical state -> owning block
    items:BTreeMap<String,RawItem>,recipes:BTreeMap<String,RawRecipe>,
}
fn fields(line:&str)->R<Vec<&str>>{
    if line.is_empty()||line.len()>MAX_LINE||!line.is_ascii(){return Err(Error::Malformed)}
    let v:Vec<_>=line.split('\t').collect();if v.iter().any(|s|s.is_empty()){return Err(Error::Malformed)}Ok(v)
}
fn parse(text:&str)->R<Package>{
    if text.len()>MAX_PACKAGE_BYTES{return Err(Error::Limit)}
    if text.contains('\r'){return Err(Error::Malformed)}
    let mut lines=text.lines();
    let h=fields(lines.next().ok_or(Error::Header)?)?;
    if h.len()!=3||h[0]!="NMOD1"{return Err(Error::Header)}
    package_name(h[1])?;
    let mut p=Package{id:h[1].to_owned(),version:Version::parse(h[2])?,depends:BTreeMap::new(),blocks:BTreeSet::new(),
        states:BTreeMap::new(),items:BTreeMap::new(),recipes:BTreeMap::new()};
    for(i,line)in lines.enumerate(){
        if i+1>=MAX_LINES{return Err(Error::Limit)}
        let f=fields(line)?;
        match f[0]{
            "depends"=>{
                if f.len()!=3{return Err(Error::Malformed)}
                package_name(f[1])?;
                if p.depends.len()>=MAX_DEPENDENCIES{return Err(Error::Limit)}
                if p.depends.insert(f[1].to_owned(),Version::parse(f[2])?).is_some(){return Err(Error::DuplicateDependency)}
            }
            "block"=>{
                if f.len()!=3{return Err(Error::Malformed)}
                own(f[1],&p.id)?;
                if f[2]!="storage_only"{return Err(Error::UnsupportedBehavior)}
                if !p.blocks.insert(f[1].to_owned()){return Err(Error::DuplicateBlock)}
            }
            "state"=>{
                let(name,line)=state_row(&f[1..],&p.id)?;
                if p.states.insert(line,name).is_some(){return Err(Error::DuplicateState)}
            }
            "item"=>{
                if f.len()<4{return Err(Error::Malformed)}
                own(f[1],&p.id)?;let max_stack=count(f[2])?;
                let kind=match f[3]{
                    "plain"=>{if f.len()!=4{return Err(Error::Malformed)}RawKind::Plain},
                    "block_state"=>{let(name,state)=state_row(&f[4..],&p.id)?;RawKind::Block(name,state)},
                    _=>return Err(Error::UnsupportedBehavior),
                };
                if p.items.insert(f[1].to_owned(),RawItem{max_stack,kind}).is_some(){return Err(Error::DuplicateItem)}
            }
            "recipe"=>{
                if f.len()<6{return Err(Error::Malformed)}
                if f.len()-5>MAX_INGREDIENTS{return Err(Error::Limit)}
                own(f[1],&p.id)?;
                if f[2]!="shapeless"{return Err(Error::UnsupportedBehavior)}
                own(f[3],&p.id)?;let n=count(f[4])?;
                let mut ingredients=BTreeMap::new();
                for v in &f[5..]{
                    let(id,q)=v.split_once('=').ok_or(Error::Malformed)?;namespace(id)?;
                    let q=count(q)?;
                    if ingredients.insert(id.to_owned(),q).is_some(){return Err(Error::RecipeConflict)}
                }
                let r=RawRecipe{out:f[3].to_owned(),count:n,ingredients:ingredients.into_iter().collect()};
                if p.recipes.insert(f[1].to_owned(),r).is_some(){return Err(Error::DuplicateRecipe)}
            }
            _=>return Err(Error::UnsupportedRecord),
        }
    }
    // Local references checked before package assembly.
    for block in p.states.values(){if !p.blocks.contains(block){return Err(Error::UnknownBlock)}}
    for block in &p.blocks{if !p.states.values().any(|b|b==block){return Err(Error::MissingBlockState)}}
    for item in p.items.values(){if let RawKind::Block(block,state)=&item.kind{
        if !p.blocks.contains(block){return Err(Error::UnknownBlock)}
        if p.states.get(state)!=Some(block){return Err(Error::MissingBlockState)}
    }}
    Ok(p)
}
impl Package{
    fn canonical(&self)->String{
        use std::fmt::Write;
        let mut out=String::new();
        let _=writeln!(&mut out,"NMOD1\t{}\t{}",self.id,self.version.text());
        for(id,v)in &self.depends{let _=writeln!(&mut out,"depends\t{}\t{}",id,v.text());}
        for name in &self.blocks{let _=writeln!(&mut out,"block\t{}\tstorage_only",name);}
        for line in self.states.keys(){let _=writeln!(&mut out,"state\t{}",line);}
        for(id,v)in &self.items{
            let _=write!(&mut out,"item\t{}\t{}\t",id,v.max_stack);
            match &v.kind{RawKind::Plain=>{let _=writeln!(&mut out,"plain");},RawKind::Block(_,s)=>{let _=writeln!(&mut out,"block_state\t{}",s);}}
        }
        for(id,r)in &self.recipes{
            let _=write!(&mut out,"recipe\t{}\tshapeless\t{}\t{}",id,r.out,r.count);
            for (v,n)in &r.ingredients{let _=write!(&mut out,"\t{}={}",v,n);}
            out.push('\n');
        }
        out
    }
}
#[repr(transparent)]
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct PackItemId(u16);
impl PackItemId{pub fn raw(self)->u16{self.0}}
/// Bound to this exact assembled pack identity, not a global/inventory raw ID.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct BoundItem{id:PackItemId,fingerprint:[u8;32]}
impl BoundItem{pub fn id(self)->PackItemId{self.id}}
#[derive(Debug,PartialEq,Eq)]
pub enum ItemKind{Plain,BlockState(registry::StateId)}
#[derive(Debug,PartialEq,Eq)]
pub struct Item{pub id:PackItemId,pub name:String,pub max_stack:u8,pub kind:ItemKind}
#[derive(Debug,PartialEq,Eq)]
pub struct Recipe{pub name:String,pub output:(PackItemId,u8),pub ingredients:Vec<(PackItemId,u8)>}
pub struct Pack{
    fingerprint:[u8;32],registry:registry::Registry,package_order:Vec<String>,
    canonical_packages:Vec<String>,items:Vec<Item>,recipes:Vec<Recipe>,
    recipe_index:Vec<(Vec<(PackItemId,u8)>,usize)>,
}
impl Pack{
    pub fn fingerprint(&self)->[u8;32]{self.fingerprint}
    pub fn registry(&self)->&registry::Registry{&self.registry}
    pub fn package_order(&self)->&[String]{&self.package_order}
    pub fn canonical_packages(&self)->&[String]{&self.canonical_packages}
    pub fn items(&self)->&[Item]{&self.items}
    pub fn recipes(&self)->&[Recipe]{&self.recipes}
    pub fn item_by_name(&self,name:&str)->Option<BoundItem>{
        let i=self.items.binary_search_by_key(&name,|item|item.name.as_str()).ok()?;
        Some(BoundItem{id:self.items[i].id,fingerprint:self.fingerprint})
    }
    pub fn bind_item_raw(&self,raw:u16,fingerprint:[u8;32])->R<BoundItem>{
        if fingerprint!=self.fingerprint{return Err(Error::PackMismatch)}
        let i=raw.checked_sub(FIRST_ITEM_ID).ok_or(Error::UnknownItem)?as usize;
        let item=self.items.get(i).ok_or(Error::UnknownItem)?;
        Ok(BoundItem{id:item.id,fingerprint})
    }
    pub fn item(&self,bound:BoundItem)->R<&Item>{
        if bound.fingerprint!=self.fingerprint{return Err(Error::PackMismatch)}
        let i=bound.id.0.checked_sub(FIRST_ITEM_ID).ok_or(Error::UnknownItem)?as usize;
        self.items.get(i).ok_or(Error::UnknownItem)
    }
    pub fn recipe_by_name(&self,name:&str)->Option<&Recipe>{
        self.recipes.binary_search_by_key(&name,|r|r.name.as_str()).ok().map(|i|&self.recipes[i])
    }
    /// Declarative match only, never writes an inventory, consumes items, or
    /// executes behavior. Input multiset must exactly equal one craft.
    pub fn match_shapeless(&self,inputs:&[(BoundItem,u8)])->R<Option<&Recipe>>{
        if inputs.is_empty()||inputs.len()>MAX_INGREDIENTS{return Err(Error::Limit)}
        let mut key=Vec::with_capacity(inputs.len());
        for &(bound,count)in inputs{
            let item=self.item(bound)?;
            if count==0||count>item.max_stack{return Err(Error::Count)}
            key.push((bound.id,count));
        }
        key.sort_unstable();
        if key.windows(2).any(|p|p[0].0==p[1].0){return Err(Error::RecipeConflict)}
        let r=self.recipe_index.binary_search_by(|e|e.0.cmp(&key)).ok();
        Ok(r.map(|i|&self.recipes[self.recipe_index[i].1]))
    }
}
fn package_order(packages:&BTreeMap<String,Package>)->R<Vec<String>>{
    for p in packages.values(){for(id,ver)in &p.depends{
        let dep=packages.get(id).ok_or(Error::DependencyMissing)?;
        if dep.version!=*ver{return Err(Error::DependencyVersion)}
    }}
    let mut done=BTreeSet::new();let mut order=Vec::new();
    while order.len()<packages.len(){
        let next=packages.values().find(|p|!done.contains(&p.id)&&p.depends.keys().all(|d|done.contains(d))).ok_or(Error::DependencyCycle)?;
        done.insert(next.id.clone());order.push(next.id.clone());
    }
    Ok(order)
}
fn item_dag(items:&[Item],recipes:&[Recipe])->R<()>{
    // v1 manifest deliberately forbids any directed crafting dependency cycle,
    // even reversible conversions; no ambiguous infinite/recycling semantics.
    let mut out=vec![BTreeSet::new();items.len()];let mut incoming=vec![0usize;items.len()];
    for r in recipes{
        let to=(r.output.0.0-FIRST_ITEM_ID)as usize;
        for &(input,_)in &r.ingredients{
            let from=(input.0-FIRST_ITEM_ID)as usize;
            if out[from].insert(to){incoming[to]+=1}
        }
    }
    let mut ready:BTreeSet<_>=incoming.iter().enumerate().filter_map(|(i,&v)|(v==0).then_some(i)).collect();
    let mut n=0;
    while let Some(i)=ready.pop_first(){n+=1;for &j in &out[i]{incoming[j]-=1;if incoming[j]==0{ready.insert(j);}}}
    if n!=items.len(){return Err(Error::RecipeCycle)}Ok(())
}
/// Assembly is all-or-nothing. No external evaluation, filesystem/network
/// effects or mutable registry/inventory state during validation.
pub fn assemble(inputs:&[&str])->R<Pack>{
    if inputs.is_empty()||inputs.len()>MAX_PACKAGES{return Err(Error::Limit)}
    let mut packages=BTreeMap::new();
    let (mut blocks,mut states,mut items_n,mut recipes_n)=(0usize,0usize,0usize,0usize);
    for text in inputs{
        let p=parse(text)?;
        blocks+=p.blocks.len();states+=p.states.len();items_n+=p.items.len();recipes_n+=p.recipes.len();
        if blocks>MAX_BLOCKS||states>MAX_STATES||items_n>MAX_ITEMS||recipes_n>MAX_RECIPES{return Err(Error::Limit)}
        if packages.insert(p.id.clone(),p).is_some(){return Err(Error::DuplicatePackage)}
    }
    let order=package_order(&packages)?;
    let state_lines:Vec<_>=packages.values().flat_map(|p|p.states.keys().map(String::as_str)).collect();
    let registry=registry::Registry::new(&state_lines).map_err(Error::Registry)?;
    let mut raw_items:BTreeMap<&str,&RawItem>=BTreeMap::new();
    for p in packages.values(){for (name,item)in &p.items{
        if raw_items.insert(name,item).is_some(){return Err(Error::DuplicateItem)}
    }}
    let mut items=Vec::with_capacity(raw_items.len());
    let mut item_ids=BTreeMap::new();
    for (i,(name,item))in raw_items.into_iter().enumerate(){
        let id=PackItemId(FIRST_ITEM_ID+i as u16);
        let kind=match &item.kind{RawKind::Plain=>ItemKind::Plain,
            RawKind::Block(_,line)=>ItemKind::BlockState(registry.parse_line(line).map_err(Error::Registry)?)};
        items.push(Item{id,name:name.to_owned(),max_stack:item.max_stack,kind});
        item_ids.insert(name,id);
    }
    let resolve=|name:&str,c:u8|->R<(PackItemId,u8)>{
        let id=*item_ids.get(name).ok_or(Error::UnknownItem)?;
        if c>items[(id.0-FIRST_ITEM_ID)as usize].max_stack{return Err(Error::Count)}
        Ok((id,c))
    };
    let mut recipes=Vec::with_capacity(recipes_n);
    // Overall recipe name order is lexical even if namespace prefix varies.
    for p in packages.values(){for (name,r)in &p.recipes{
        let output=resolve(&r.out,r.count)?;
        let mut ingredients=Vec::with_capacity(r.ingredients.len());
        for (item,n)in &r.ingredients{
            let ns=namespace(item)?;
            if ns!=p.id&&!p.depends.contains_key(ns){return Err(Error::UndeclaredDependency)}
            ingredients.push(resolve(item,*n)?);
        }
        ingredients.sort_unstable();
        recipes.push(Recipe{name:name.clone(),output,ingredients});
    }}
    recipes.sort_unstable_by(|a,b|a.name.cmp(&b.name));
    let mut recipe_index:Vec<_>=recipes.iter().enumerate().map(|(i,r)|(r.ingredients.clone(),i)).collect();
    recipe_index.sort_unstable_by(|a,b|a.0.cmp(&b.0));
    if recipe_index.windows(2).any(|p|p[0].0==p[1].0){return Err(Error::RecipeConflict)}
    item_dag(&items,&recipes)?;
    // Sort by package ID, and length-prefix each canonical package document.
    // Registry fingerprint covers complete block-state mapping independently.
    let canonical_packages:Vec<_>=packages.values().map(Package::canonical).collect();
    let mut hash=hash::Sha256::new();hash.update(b"OpenCore-native-modpack-v1\0");
    hash.update(&registry.fingerprint());hash.update(&(canonical_packages.len()as u32).to_le_bytes());
    for text in &canonical_packages{hash.update(&(text.len()as u32).to_le_bytes());hash.update(text.as_bytes());}
    Ok(Pack{fingerprint:hash.finish(),registry,package_order:order,canonical_packages,items,recipes,recipe_index})
}
