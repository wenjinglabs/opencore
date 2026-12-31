//! Original declarative exact recipe registry evaluation, data only.
//! No Java/JAR/plugin execution, world/game actions or file writes.
#![forbid(unsafe_code)]
#[allow(dead_code)]
#[path="../../native-mod-manifest/manifest.rs"]pub mod manifest;
#[path="../../state-registry-v2/sha256.rs"]mod hash;
pub mod inventory{
    include!(concat!(env!("OUT_DIR"),"/inventory_core.rs"));
    include!("inventory_tx.rs");
}
pub use manifest::{Pack,BoundItem,assemble};
pub use inventory::{Inventory,Stack,CraftResult};
use std::collections::{BTreeMap,BTreeSet,VecDeque};
pub const MAX_RECIPES:usize=manifest::MAX_RECIPES;
pub const MAX_TOKENS:usize=9;
pub const MAX_CONSUMED:u16=MAX_TOKENS as u16*64;
const MAX_LINE:usize=512;
const MAX_NAME:usize=96;
const MAX_DOCS:usize=manifest::MAX_PACKAGES;
const MAX_DOC_BYTES:usize=manifest::MAX_PACKAGE_BYTES;
const MAX_LINES:usize=manifest::MAX_LINES;
const FIRST:u16=manifest::FIRST_ITEM_ID;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Header,Limit,Malformed,Name,UnknownPackage,PackMismatch,Namespace,UnknownItem,Count,
    UndeclaredDependency,DuplicateDocument,DuplicateRecipe,Ambiguous,RecipeCycle,IndexUnavailable,
    NoRecipe,Inventory(inventory::Error),Manifest(manifest::Error),
}
impl From<manifest::Error> for Error{
    fn from(e:manifest::Error)->Self{match e{manifest::Error::PackMismatch=>Self::PackMismatch,manifest::Error::UnknownItem=>Self::UnknownItem,manifest::Error::Count=>Self::Count,_=>Self::Manifest(e)}}
}
impl From<inventory::Error> for Error{
    fn from(e:inventory::Error)->Self{match e{inventory::Error::PackMismatch=>Self::PackMismatch,inventory::Error::UnknownItem=>Self::UnknownItem,inventory::Error::Count=>Self::Count,_=>Self::Inventory(e)}}
}
impl std::fmt::Display for Error{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{write!(f,"{self:?}")}}
impl std::error::Error for Error{}
type R<T>=Result<T,Error>;
pub const ADAPTIVE_INDEX_MIN:usize=32;
/// Explicit opt-in threshold for this host evaluation. No production default.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum IndexPolicy{ScanOnly,Indexed,Adaptive}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum MatchPath{Scan,Indexed}
#[derive(Clone,Copy)]
pub enum Input<'a>{
    /// Exact geometry only. A token is one-craft item/count, not an actual
    /// crafting container. Inventory is consumed separately on success.
    Grid{width:u8,cells:&'a[Option<Stack>]},
    /// Distinct exact tokens, no geometry; matches shapeless only.
    Shapeless(&'a[Stack]),
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
#[repr(C)]
pub(crate) struct Key{kind:u8,len:u8,reserved:[u8;2],words:[u32;MAX_TOKENS]}
const _:()=assert!(size_of::<Key>()==40);
fn code(raw:u16,count:u16)->u32{(u32::from(raw)<<16)|u32::from(count)}
fn raw(word:u32)->u16{(word>>16)as u16}
fn qty(word:u32)->u16{word as u16}
impl Key{
    fn new(kind:u8)->Self{Self{kind,len:0,reserved:[0;2],words:[0;MAX_TOKENS]}}
    pub(crate) fn entries(&self)->impl Iterator<Item=(u16,u16)>+'_ {self.words[..self.len as usize].iter().map(|&v|(raw(v),qty(v)))}
    pub(crate) fn is_bag(&self)->bool{self.kind==0}
    pub(crate) fn len(&self)->usize{self.len as usize}
    fn insert(&mut self,item:u16,count:u16,unique:bool)->R<()>{
        let n=self.len as usize;
        let i=self.words[..n].partition_point(|&v|raw(v)<item);
        if i<n&&raw(self.words[i])==item{
            if unique{return Err(Error::Ambiguous)}
            let q=qty(self.words[i]).checked_add(count).filter(|&v|v<=MAX_CONSUMED).ok_or(Error::Count)?;
            self.words[i]=code(item,q);return Ok(())
        }
        if n==MAX_TOKENS{return Err(Error::Limit)}
        self.words.copy_within(i..n,i+1);self.words[i]=code(item,count);self.len+=1;Ok(())
    }
    fn shape_bag(&self)->R<Self>{
        if self.kind==0{return Ok(*self)}
        let mut b=Self::new(0);
        for &w in &self.words[..self.len as usize]{if w!=0{b.insert(raw(w),qty(w),false)?;}}
        Ok(b)
    }
    fn consumed(&self)->u16{self.entries().map(|x|x.1).sum()}
}
struct Query{bag:Key,shape:Option<Key>}
fn validate_bound(pack:&Pack,s:Stack)->R<(u16,u16)>{
    let meta=pack.item(s.item)?;if s.count==0||s.count>meta.max_stack{return Err(Error::Count)}
    Ok((meta.id.raw(),u16::from(s.count)))
}
fn query(pack:&Pack,input:Input<'_>)->R<Query>{
    let mut bag=Key::new(0);
    match input{
        Input::Shapeless(tokens)=>{
            if !(1..=MAX_TOKENS).contains(&tokens.len()){return Err(Error::Limit)}
            for &t in tokens{let(i,c)=validate_bound(pack,t)?;bag.insert(i,c,true)?;}
            Ok(Query{bag,shape:None})
        }
        Input::Grid{width,cells}=>{
            if !matches!(width,2|3)||cells.len()!=usize::from(width).pow(2){return Err(Error::Malformed)}
            let mut shape=Key::new(width);shape.len=cells.len()as u8;
            for(i,cell)in cells.iter().enumerate(){if let Some(t)=cell{
                let(id,c)=validate_bound(pack,*t)?;shape.words[i]=code(id,c);bag.insert(id,c,false)?;
            }}
            if bag.len()==0{return Err(Error::Count)}
            Ok(Query{bag,shape:Some(shape)})
        }
    }
}
struct Recipe{name:String,key:Key,output_raw:u16,output_count:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Match<'a>{pub name:&'a str,pub output:BoundItem,pub output_count:u8,pub consumed:u16}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Memory{pub recipe_capacity_bytes:usize,pub name_capacity_bytes:usize,pub index_capacity_bytes:usize,pub temporary_order_capacity_bytes:usize,pub fixed_key_bytes:usize,pub fixed_query_bytes:usize}
impl Memory{pub fn retained_backing(self)->usize{self.recipe_capacity_bytes+self.name_capacity_bytes+self.index_capacity_bytes}}
pub struct RecipeRegistry<'a>{pack:&'a Pack,recipes:Vec<Recipe>,index:Option<Vec<u16>>,fingerprint:[u8;32],memory:Memory}
impl std::fmt::Debug for RecipeRegistry<'_>{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("RecipeRegistry").field("recipes",&self.recipes.len()).field("memory",&self.memory).finish()}
}
impl<'a> RecipeRegistry<'a>{
    pub fn len(&self)->usize{self.recipes.len()}
    pub fn is_empty(&self)->bool{self.recipes.is_empty()}
    pub fn fingerprint(&self)->[u8;32]{self.fingerprint}
    pub fn pack_fingerprint(&self)->[u8;32]{self.pack.fingerprint()}
    pub fn memory(&self)->Memory{self.memory}
    pub fn preferred_path(&self)->MatchPath{if self.index.is_some(){MatchPath::Indexed}else{MatchPath::Scan}}
    pub fn match_preferred(&self,input:Input<'_>)->R<Option<Match<'_>>>{self.match_input(input,self.preferred_path())}
    pub fn craft_preferred(&self,inventory:&mut Inventory,input:Input<'_>)->R<CraftResult>{self.craft(inventory,input,self.preferred_path())}
    fn find(&self,q:&Query,path:MatchPath)->R<Option<&Recipe>>{
        match path{
            MatchPath::Scan=>{
                let mut found=None;
                for r in &self.recipes{
                    if r.key==q.bag||q.shape.is_some_and(|k|r.key==k){
                        if found.is_some(){return Err(Error::Ambiguous)}
                        found=Some(r);
                    }
                }Ok(found)
            }
            MatchPath::Indexed=>{
                let index=self.index.as_ref().ok_or(Error::IndexUnavailable)?;
                let find=|k:&Key|index.binary_search_by(|&i|self.recipes[i as usize].key.cmp(k)).ok().map(|i|&self.recipes[index[i]as usize]);
                let a=find(&q.bag);let b=q.shape.as_ref().and_then(find);
                if a.is_some()&&b.is_some(){return Err(Error::Ambiguous)}
                Ok(a.or(b))
            }
        }
    }
    pub fn match_input(&self,input:Input<'_>,path:MatchPath)->R<Option<Match<'_>>>{
        let q=query(self.pack,input)?;
        let Some(r)=self.find(&q,path)?else{return Ok(None)};
        Ok(Some(Match{name:&r.name,output:self.pack.bind_item_raw(r.output_raw,self.pack.fingerprint())?,output_count:r.output_count,consumed:q.bag.consumed()}))
    }
    /// Exact one-craft query -> consume bounded inventory -> insert exact
    /// output on original fixed scratch -> one commit. No recipe-by-name
    /// bypass, no partial craft, no grid/inventory persistence.
    pub fn craft(&self,inventory:&mut Inventory,input:Input<'_>,path:MatchPath)->R<CraftResult>{
        if inventory.fingerprint()!=self.pack.fingerprint(){return Err(Error::PackMismatch)}
        let q=query(self.pack,input)?;
        let r=self.find(&q,path)?.ok_or(Error::NoRecipe)?;
        Ok(inventory.apply_registry_recipe(self.pack,&q.bag,r.output_raw,r.output_count)?)
    }
}
fn ns_ok(s:&str)->bool{!s.is_empty()&&s.len()<=48&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"_.-".contains(&b))}
fn namespace(s:&str)->R<&str>{
    let(n,p)=s.split_once(':').ok_or(Error::Name)?;
    if !ns_ok(n)||p.is_empty()||s.len()>MAX_NAME||!p.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"_.-/".contains(&b)){return Err(Error::Name)}
    Ok(n)
}
fn count(s:&str)->R<u8>{
    if s.is_empty()||s.len()>2||!s.bytes().all(|b|b.is_ascii_digit())||(s.len()>1&&s.starts_with('0')){return Err(Error::Count)}
    let n=s.parse::<u8>().map_err(|_|Error::Count)?;
    if !(1..=64).contains(&n){return Err(Error::Count)}Ok(n)
}
fn parse_fp(s:&str)->R<[u8;32]>{
    if s.len()!=64{return Err(Error::Header)}
    let mut out=[0u8;32];let nibble=|v:u8|match v{b'0'..=b'9'=>Ok(v-b'0'),b'a'..=b'f'=>Ok(v-b'a'+10),_=>Err(Error::Header)};
    for(i,p)in s.as_bytes().chunks_exact(2).enumerate(){out[i]=nibble(p[0])?<<4|nibble(p[1])?;}Ok(out)
}
pub fn fingerprint_hex(fp:[u8;32])->String{
    use std::fmt::Write;let mut s=String::with_capacity(64);for b in fp{let _=write!(&mut s,"{b:02x}");}s
}
type Owners<'a>=BTreeMap<&'a str,BTreeSet<&'a str>>;
fn owners(pack:&Pack)->R<Owners<'_>>{
    let mut o=Owners::new();
    for doc in pack.canonical_packages(){
        let mut lines=doc.lines();let header=lines.next().ok_or(Error::Header)?;
        let mut h=header.split('\t');if h.next()!=Some("NMOD1"){return Err(Error::Header)}
        let owner=h.next().ok_or(Error::Header)?;let mut deps=BTreeSet::new();
        for line in lines{let mut p=line.split('\t');if p.next()==Some("depends"){deps.insert(p.next().ok_or(Error::Header)?);}}
        if o.insert(owner,deps).is_some(){return Err(Error::DuplicateDocument)}
    }Ok(o)
}
fn fields(s:&str)->R<Vec<&str>>{
    if s.is_empty()||s.len()>MAX_LINE||!s.is_ascii(){return Err(Error::Malformed)}
    let fields=s.split('\t').collect::<Vec<_>>();if fields.iter().any(|x|x.is_empty()){return Err(Error::Malformed)}Ok(fields)
}
fn resolve(pack:&Pack,name:&str,q:u8,owner:&str,deps:&BTreeSet<&str>,output:bool)->R<u16>{
    let ns=namespace(name)?;
    if output{if ns!=owner{return Err(Error::Namespace)}}else if ns!=owner&&!deps.contains(ns){return Err(Error::UndeclaredDependency)}
    let item=pack.item_by_name(name).ok_or(Error::UnknownItem)?;
    Ok(validate_bound(pack,Stack{item,count:q})?.0)
}
fn token(pack:&Pack,s:&str,owner:&str,deps:&BTreeSet<&str>)->R<(u16,u16)>{
    let(n,q)=s.split_once('=').ok_or(Error::Malformed)?;let q=count(q)?;
    let raw=resolve(pack,n,q,owner,deps,false)?;Ok((raw,u16::from(q)))
}
fn parse_overlay(pack:&Pack,o:&Owners<'_>,docs:&mut BTreeSet<String>,text:&str,recipes:&mut Vec<Recipe>)->R<()>{
    if text.len()>MAX_DOC_BYTES{return Err(Error::Limit)}
    if text.contains('\r'){return Err(Error::Malformed)}
    let mut lines=text.lines();let head=fields(lines.next().ok_or(Error::Header)?)?;
    if head.len()!=3||head[0]!="NRECIPE1"{return Err(Error::Header)}
    if parse_fp(head[2])?!=pack.fingerprint(){return Err(Error::PackMismatch)}
    let owner=head[1];if !ns_ok(owner){return Err(Error::Name)}
    let deps=o.get(owner).ok_or(Error::UnknownPackage)?;
    if !docs.insert(owner.to_owned()){return Err(Error::DuplicateDocument)}
    let before=recipes.len();
    for(i,line)in lines.enumerate(){
        if i+1>=MAX_LINES||recipes.len()>=MAX_RECIPES{return Err(Error::Limit)}
        let f=fields(line)?;
        if f.len()<6||f[0]!="recipe"{return Err(Error::Malformed)}
        if namespace(f[1])?!=owner{return Err(Error::Namespace)}
        let output_count=count(f[4])?;let output_raw=resolve(pack,f[3],output_count,owner,deps,true)?;
        let mut key=match f[2]{
            "shapeless"=>Key::new(0),
            "shaped2"=>Key::new(2),
            "shaped3"=>Key::new(3),
            _=>return Err(Error::Malformed),
        };
        let tokens=&f[5..];
        if key.kind==0{
            if !(1..=MAX_TOKENS).contains(&tokens.len()){return Err(Error::Limit)}
            for s in tokens{let(id,c)=token(pack,s,owner,deps)?;key.insert(id,c,true)?;}
        }else{
            if tokens.len()!=usize::from(key.kind).pow(2){return Err(Error::Malformed)}
            key.len=tokens.len()as u8;
            for(i,s)in tokens.iter().enumerate(){if *s!="-"{let(id,c)=token(pack,s,owner,deps)?;key.words[i]=code(id,c);}}
            if key.shape_bag()?.len()==0{return Err(Error::Count)}
        }
        recipes.push(Recipe{name:f[1].to_owned(),key,output_raw,output_count});
    }
    if before==recipes.len(){return Err(Error::Malformed)}
    Ok(())
}
fn check_dag(pack:&Pack,recipes:&[Recipe])->R<()>{
    // Preserve existing conservative no reversible/self crafting cycles
    // across old+new declarations. Duplicate graph edges counted/decremented
    // symmetrically, each recipe ≤9 distinct inputs. No recursion or hooks.
    let n=pack.items().len();let mut edges=vec![Vec::<usize>::new();n];let mut incoming=vec![0usize;n];
    let idx=|id:u16|->R<usize>{let v=id.checked_sub(FIRST).ok_or(Error::UnknownItem)?as usize;if v>=n{Err(Error::UnknownItem)}else{Ok(v)}};
    for r in recipes{
        let to=idx(r.output_raw)?;
        for(id,_)in r.key.shape_bag()?.entries(){let from=idx(id)?;if from==to{return Err(Error::RecipeCycle)}edges[from].push(to);incoming[to]+=1;}
    }
    let mut ready=incoming.iter().enumerate().filter_map(|(i,&x)|(x==0).then_some(i)).collect::<VecDeque<_>>();
    let mut visited=0;while let Some(i)=ready.pop_front(){visited+=1;for &j in &edges[i]{incoming[j]-=1;if incoming[j]==0{ready.push_back(j)}}}
    if visited!=n{return Err(Error::RecipeCycle)}Ok(())
}
pub fn register<'a>(pack:&'a Pack,overlays:&[&str],policy:IndexPolicy)->R<RecipeRegistry<'a>>{
    if overlays.len()>MAX_DOCS{return Err(Error::Limit)}
    let o=owners(pack)?;let mut docs=BTreeSet::new();let mut recipes=Vec::new();
    // Copy only known already-valid declarations of the actual immutable Pack.
    // They take part in all conflict checks, never overridden.
    for r in pack.recipes(){
        let mut key=Key::new(0);
        for &(id,c)in &r.ingredients{
            let b=pack.bind_item_raw(id.raw(),pack.fingerprint())?;
            let(raw,c)=validate_bound(pack,Stack{item:b,count:c})?;key.insert(raw,c,true)?;
        }
        let(id,c)=r.output;
        validate_bound(pack,Stack{item:pack.bind_item_raw(id.raw(),pack.fingerprint())?,count:c})?;
        if key.len()==0{return Err(Error::Malformed)}
        recipes.push(Recipe{name:r.name.clone(),key,output_raw:id.raw(),output_count:c});
    }
    for text in overlays{parse_overlay(pack,&o,&mut docs,text,&mut recipes)?;}
    if recipes.len()>MAX_RECIPES{return Err(Error::Limit)}
    recipes.sort_unstable_by(|a,b|a.name.cmp(&b.name));if recipes.windows(2).any(|p|p[0].name==p[1].name){return Err(Error::DuplicateRecipe)}
    let mut order=(0..recipes.len()).map(|i|i as u16).collect::<Vec<_>>();
    order.sort_unstable_by_key(|&i|recipes[i as usize].key);
    if order.windows(2).any(|p|recipes[p[0]as usize].key==recipes[p[1]as usize].key){return Err(Error::Ambiguous)}
    // Every exact shaped grid has exactly one aggregate bag; prohibit any
    // matching shapeless recipe up front (even identical output). Different
    // shaped layouts with same multiset remain permitted absent shapeless.
    for r in &recipes{
        if r.key.kind!=0{
            let bag=r.key.shape_bag()?;
            if order.binary_search_by(|&i|recipes[i as usize].key.cmp(&bag)).is_ok(){return Err(Error::Ambiguous)}
        }
    }
    check_dag(pack,&recipes)?;
    let mut h=hash::Sha256::new();h.update(b"OpenCore-native-recipe-registry-v1\0");h.update(&pack.fingerprint());h.update(&(recipes.len()as u32).to_le_bytes());
    for r in &recipes{
        h.update(&(r.name.len()as u16).to_le_bytes());h.update(r.name.as_bytes());
        h.update(&[r.key.kind,r.key.len]);for w in r.key.words{h.update(&w.to_le_bytes());}
        h.update(&r.output_raw.to_le_bytes());h.update(&[r.output_count]);
    }
    let temporary_order_capacity_bytes=order.capacity()*size_of::<u16>();
    let index=match policy{
        IndexPolicy::ScanOnly=>None,
        IndexPolicy::Indexed=>Some(order),
        IndexPolicy::Adaptive=>if recipes.len()>=ADAPTIVE_INDEX_MIN{Some(order)}else{None},
    };
    let memory=Memory{recipe_capacity_bytes:recipes.capacity()*size_of::<Recipe>(),name_capacity_bytes:recipes.iter().map(|r|r.name.capacity()).sum(),
        index_capacity_bytes:index.as_ref().map(|v|v.capacity()*size_of::<u16>()).unwrap_or(0),temporary_order_capacity_bytes,
        fixed_key_bytes:size_of::<Key>(),fixed_query_bytes:size_of::<Query>()};
    Ok(RecipeRegistry{pack,recipes,index,fingerprint:h.finish(),memory})
}

/// Authored synthetic source fixtures only.
pub mod fixtures;

#[cfg(test)]
mod tests{
    use super::*;
    use fixtures::{representative_pack,overlay,stack,doc,bag,grid,pair_registry,Request};
    const SLATE:&str="native_demo:slate_chunk";
    const AMBER:&str="native_demo:amber_tile";
    const PANEL:&str="native_demo:panel";
    const FRAME:&str="native_demo:frame";
    const BUNDLE:&str="native_demo:bundle";
    const MIX:&str="native_demo:mix";
    const TOOL:&str="native_demo:tool";
    const ROD:&str="native_demo:rod";
    const GRAIN:&str="garden:grain";
    fn name<'a>(r:&RecipeRegistry<'a>,q:&Request,p:MatchPath)->String{
        r.match_input(q.input(),p).unwrap().map(|m|m.name.to_owned()).unwrap_or_default()
    }
    #[test]fn exact_geometry_shapeless_and_old_recipe(){
        let p=representative_pack();let d=overlay(&p);let(a,b)=pair_registry(&p,&d);
        assert_eq!(a.len(),6);assert_eq!(a.fingerprint(),b.fingerprint());
        let s=stack(&p,SLATE,1);let m=stack(&p,AMBER,1);let a2=stack(&p,SLATE,2);
        let cases=[
            (bag(&[a2]),"native_demo:make_amber_tile"),
            (grid(2,&[Some(s),None,None,Some(s)]),"native_demo:make_amber_tile"),
            (grid(2,&[Some(s),None,Some(m),None]),"native_demo:panel_recipe"),
            (grid(2,&[None,Some(s),None,Some(m)]),"native_demo:frame_recipe"),
            (grid(2,&[Some(m),None,Some(s),None]),""),
            (grid(2,&[Some(s),Some(m),None,None]),""),
            (grid(3,&[Some(s),None,None,Some(m),None,None,None,None,None]),""),
            (bag(&[s,m]),""),
            (bag(&[stack(&p,ROD,1),stack(&p,GRAIN,1)]),"native_demo:mix_recipe"),
            (grid(3,&[None,Some(stack(&p,GRAIN,2)),None,None,Some(s),None,None,None,None]),"native_demo:tool_recipe"),
            (grid(3,&[None,Some(stack(&p,GRAIN,1)),None,None,Some(s),None,None,None,None]),""),
        ];
        for(q,want)in cases{assert_eq!(name(&a,&q,MatchPath::Scan),want);assert_eq!(name(&b,&q,MatchPath::Indexed),want);assert_eq!(a.match_input(q.input(),MatchPath::Scan).unwrap(),b.match_input(q.input(),MatchPath::Indexed).unwrap());}
        assert_eq!(a.match_input(Input::Shapeless(&[s]),MatchPath::Indexed),Err(Error::IndexUnavailable));
        assert_eq!(a.match_input(Input::Grid{width:2,cells:&[Some(s);3]},MatchPath::Scan),Err(Error::Malformed));
        assert_eq!(a.match_input(Input::Grid{width:3,cells:&[None;9]},MatchPath::Scan),Err(Error::Count));
        assert_eq!(a.match_input(Input::Shapeless(&[s,s]),MatchPath::Scan),Err(Error::Ambiguous));
        assert_eq!(a.match_input(Input::Shapeless(&[stack(&p,GRAIN,17)]),MatchPath::Scan),Err(Error::Count));
        let other=assemble(&["NMOD1\tother\t1.0.0\nitem\tother:a\t64\tplain"]).unwrap();
        assert_eq!(b.match_input(Input::Shapeless(&[stack(&other,"other:a",1)]),MatchPath::Indexed),Err(Error::PackMismatch));
    }
    #[test]fn canonical_registry_permutation_and_dependency_rejects(){
        let p=representative_pack();let d=overlay(&p);let a=register(&p,&[&d],IndexPolicy::Indexed).unwrap();
        let mut lines=d.lines().skip(1).map(str::to_owned).collect::<Vec<_>>();
        for l in &mut lines{if l.contains("\tshapeless\t"){
            let mut s=l.split('\t').collect::<Vec<_>>();s[5..].reverse();*l=s.join("\t");
        }}lines.reverse();let d2=doc(&p,"native_demo",&lines.join("\n"));
        let b=register(&p,&[&d2],IndexPolicy::ScanOnly).unwrap();assert_eq!(a.fingerprint(),b.fingerprint());
        let g=doc(&p,"garden","recipe\tgarden:fiber_trade\tshapeless\tgarden:grain\t1\tsource_pack:fiber=1");
        let x=register(&p,&[&d,&g],IndexPolicy::Indexed).unwrap();
        let y=register(&p,&[&g,&d2],IndexPolicy::ScanOnly).unwrap();assert_eq!(x.fingerprint(),y.fingerprint());assert_ne!(x.fingerprint(),a.fingerprint());
        let row=|text:&str|doc(&p,"native_demo",text);
        let bad=[
            (row("recipe\tnative_demo:make_amber_tile\tshapeless\tnative_demo:panel\t1\tnative_demo:rod=1"),Error::DuplicateRecipe),
            (row("recipe\tnative_demo:conflict\tshapeless\tnative_demo:panel\t1\tnative_demo:slate_chunk=2"),Error::Ambiguous),
            (row("recipe\tnative_demo:conflict\tshaped2\tnative_demo:panel\t1\tnative_demo:slate_chunk=1\t-\t-\tnative_demo:slate_chunk=1"),Error::Ambiguous),
            (row("recipe\tnative_demo:bad\tshapeless\tnative_demo:panel\t1\tsource_pack:fiber=1"),Error::UndeclaredDependency),
            (row("recipe\tnative_demo:bad\tshapeless\tgarden:grain\t1\tnative_demo:rod=1"),Error::Namespace),
            (row("recipe\tgarden:bad\tshapeless\tnative_demo:panel\t1\tnative_demo:rod=1"),Error::Namespace),
            (row("recipe\tnative_demo:bad\tshapeless\tnative_demo:panel\t17\tnative_demo:rod=1"),Error::Count),
            (row("recipe\tnative_demo:bad\tshaped2\tnative_demo:panel\t1\tgarden:grain=17\t-\t-\t-"),Error::Count),
            (row("recipe\tnative_demo:bad\tshapeless\tnative_demo:panel\t1\tnative_demo:missing=1"),Error::UnknownItem),
            (row("recipe\tnative_demo:bad\tshapeless\tnative_demo:panel\t1\tnative_demo:rod=1\tnative_demo:rod=1"),Error::Ambiguous),
            (row("recipe\tnative_demo:bad\tshaped2\tnative_demo:panel\t1\t-\t-\t-\t-"),Error::Count),
            (row("recipe\tnative_demo:bad\tshaped3\tnative_demo:panel\t1\t-\t-\t-"),Error::Malformed),
            (row("recipe\tnative_demo:bad\tshapeless\tnative_demo:panel\t01\tnative_demo:rod=1"),Error::Count),
            (row("recipe\tnative_demo:bad\tshapeless\tnative_demo:panel\t1\t#item=1"),Error::Name),
            (row("recipe\tnative_demo:bad\tother\tnative_demo:panel\t1\tnative_demo:rod=1"),Error::Malformed),
            (row("recipe\tnative_demo:bad\tshapeless\tnative_demo:slate_chunk\t1\tnative_demo:amber_tile=1"),Error::RecipeCycle),
            (doc(&p,"missing","recipe\tmissing:x\tshapeless\tmissing:o\t1\tmissing:a=1"),Error::UnknownPackage),
            (format!("NRECIPE1\tnative_demo\t{}\nrecipe\tnative_demo:bad\tshapeless\tnative_demo:panel\t1\tnative_demo:rod=1","0".repeat(64)),Error::PackMismatch),
            (row(""),Error::Malformed),
        ];
        for(text,want)in bad{assert_eq!(register(&p,&[&text],IndexPolicy::Indexed).unwrap_err(),want);}
        assert_eq!(register(&p,&[&d,&d2],IndexPolicy::Indexed).unwrap_err(),Error::DuplicateDocument);
        let conflict=row(&format!("{}\nrecipe\tnative_demo:dupe_shape\tshaped2\tnative_demo:tool\t1\tnative_demo:slate_chunk=1\t-\tnative_demo:amber_tile=1\t-",d.lines().skip(1).collect::<Vec<_>>().join("\n")));
        assert_eq!(register(&p,&[&conflict],IndexPolicy::Indexed).unwrap_err(),Error::Ambiguous);
        let conflict=row(&format!("{}\nrecipe\tnative_demo:bag_conflict\tshapeless\tnative_demo:tool\t1\tnative_demo:slate_chunk=1\tnative_demo:amber_tile=1",d.lines().skip(1).collect::<Vec<_>>().join("\n")));
        assert_eq!(register(&p,&[&conflict],IndexPolicy::Indexed).unwrap_err(),Error::Ambiguous);
    }
    #[test]fn bounded_inventory_atomic_one_revision(){
        let p=representative_pack();let d=overlay(&p);let(a,b)=pair_registry(&p,&d);
        let q=grid(2,&[Some(stack(&p,SLATE,1)),None,Some(stack(&p,AMBER,1)),None]);
        let original=Inventory::from_slots(&p,&[Some(stack(&p,AMBER,1)),Some(stack(&p,SLATE,1)),None]).unwrap();
        for(r,path)in [(&a,MatchPath::Scan),(&b,MatchPath::Indexed)]{
            let mut i=original.clone();let prior=i.revision();
            let out=r.craft(&mut i,q.input(),path).unwrap();assert_eq!(out,CraftResult{output:p.item_by_name(PANEL).unwrap(),count:1,consumed:2});
            assert_eq!(i.revision(),prior+1);assert_eq!(i.get_slot(&p,0).unwrap(),Some(stack(&p,PANEL,1)));assert_eq!(i.get_slot(&p,1).unwrap(),None);
            // Canonical amber removal is planned before missing slate;
            // exact rollback preserves all old slots and revision.
            let mut insufficient=Inventory::from_slots(&p,&[Some(stack(&p,AMBER,1)),None]).unwrap();let prev=insufficient.clone();
            assert_eq!(r.craft(&mut insufficient,q.input(),path),Err(Error::Inventory(inventory::Error::Insufficient)));assert_eq!(insufficient,prev);
            let mut full=Inventory::from_slots(&p,&[Some(stack(&p,AMBER,32)),Some(stack(&p,SLATE,64)),Some(stack(&p,PANEL,16))]).unwrap();let prev=full.clone();
            assert_eq!(r.craft(&mut full,q.input(),path),Err(Error::Inventory(inventory::Error::NoRoom)));assert_eq!(full,prev);
            let mut large=Inventory::from_slots(&p,&[Some(stack(&p,SLATE,64));9]).unwrap();
            let shape=grid(3,&[Some(stack(&p,SLATE,64));9]);
            let prior=large.revision();let out=r.craft(&mut large,shape.input(),path).unwrap();
            assert_eq!(out,CraftResult{output:p.item_by_name(BUNDLE).unwrap(),count:2,consumed:576});
            assert_eq!(large.revision(),prior+1);assert_eq!(large.get_slot(&p,0).unwrap(),Some(stack(&p,BUNDLE,2)));
            for i in 1..9{assert_eq!(large.get_slot(&p,i).unwrap(),None);}
        }
        let other=assemble(&["NMOD1\tother\t1.0.0\nitem\tother:a\t64\tplain"]).unwrap();let mut inv=Inventory::new(&other,4).unwrap();let before=inv.clone();
        assert_eq!(b.craft(&mut inv,q.input(),MatchPath::Indexed),Err(Error::PackMismatch));assert_eq!(inv,before);
    }
    #[test]fn exact_registry_limit_and_ambiguity(){
        fn pkg(owner:&str)->String{
            let mut v=format!("NMOD1\t{owner}\t1.0.0\nitem\t{owner}:o\t64\tplain\n");
            for i in 0..16{v.push_str(&format!("item\t{owner}:in{i:02}\t64\tplain\n"));}v
        }
        fn rows(pack:&Pack,owner:&str,n:usize)->String{
            let r=(0..n).map(|i|format!("recipe\t{owner}:r{i:04}\tshapeless\t{owner}:o\t1\t{owner}:in{:02}={}",i/64,i%64+1)).collect::<Vec<_>>().join("\n");doc(pack,owner,&r)
        }
        // 1024 valid rows across two docs <= line/byte caps.
        let alpha=pkg("alpha");let beta=pkg("beta");let p=assemble(&[&alpha,&beta]).unwrap();
        let a=rows(&p,"alpha",512);let b=rows(&p,"beta",512);
        let reg=register(&p,&[&a,&b],IndexPolicy::Indexed).unwrap();assert_eq!(reg.len(),1024);
        let extra=rows(&p,"beta",513);assert_eq!(register(&p,&[&a,&extra],IndexPolicy::Indexed).unwrap_err(),Error::Limit);
        let request=bag(&[stack(&p,"alpha:in07",64)]);
        assert_eq!(reg.match_input(request.input(),MatchPath::Indexed).unwrap().unwrap().name,"alpha:r0511");
        let s=register(&p,&[&a,&b],IndexPolicy::ScanOnly).unwrap();
        assert_eq!(reg.fingerprint(),s.fingerprint());assert_eq!(reg.memory().index_capacity_bytes,2*1024);assert_eq!(s.memory().index_capacity_bytes,0);
        for n in [31,32,33]{
            let text=rows(&p,"alpha",n);
            let adaptive=register(&p,&[&text],IndexPolicy::Adaptive).unwrap();
            let explicit=register(&p,&[&text],IndexPolicy::Indexed).unwrap();
            assert_eq!(adaptive.fingerprint(),explicit.fingerprint());
            assert_eq!(adaptive.memory().index_capacity_bytes,if n<32{0}else{n*2});
            assert_eq!(adaptive.preferred_path(),if n<32{MatchPath::Scan}else{MatchPath::Indexed});
            let q=bag(&[stack(&p,"alpha:in00",1)]);
            assert_eq!(adaptive.match_preferred(q.input()).unwrap(),explicit.match_input(q.input(),MatchPath::Indexed).unwrap());
        }
    }
    #[test]fn independent_atomic_slot_oracle_randomized(){
        let p=representative_pack();let d=overlay(&p);let(a,b)=pair_registry(&p,&d);
        let id=|n:&str|p.item_by_name(n).unwrap().id().raw();
        let choices=[
            (bag(&[stack(&p,SLATE,2)]),vec![(id(SLATE),2)],AMBER,1u8),
            (grid(2,&[Some(stack(&p,SLATE,1)),None,Some(stack(&p,AMBER,1)),None]),vec![(id(SLATE),1),(id(AMBER),1)],PANEL,1),
            (grid(3,&[Some(stack(&p,SLATE,64));9]),vec![(id(SLATE),576)],BUNDLE,2),
            (bag(&[stack(&p,GRAIN,1),stack(&p,ROD,1)]),vec![(id(GRAIN),1),(id(ROD),1)],MIX,3),
            (grid(3,&[None,Some(stack(&p,GRAIN,2)),None,None,Some(stack(&p,SLATE,1)),None,None,None,None]),vec![(id(GRAIN),2),(id(SLATE),1)],TOOL,1),
        ];
        let names=[SLATE,AMBER,PANEL,FRAME,BUNDLE,MIX,TOOL,ROD,GRAIN];
        let mut rng=0x11442a9b675de312u64;let mut next=||{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;rng as usize};
        let mut success=0;let mut rejects=0;
        for iteration in 0..12000{
            let (req,ingredients,out,count)=&choices[iteration%choices.len()];
            let len=next()%65;let mut initial=Vec::new();
            for _ in 0..len{
                if next()%5==0{initial.push(None)}else{
                    let name=names[next()%names.len()];let item=p.item(p.item_by_name(name).unwrap()).unwrap();
                    initial.push(Some(stack(&p,name,(1+next()%item.max_stack as usize)as u8)));
                }
            }
            let original=Inventory::from_slots(&p,&initial).unwrap();
            let mut expected=initial.iter().map(|s|s.map(|v|(v.item.id().raw(),u16::from(v.count)))).collect::<Vec<_>>();
            let mut needs=ingredients.clone();needs.sort_unstable_by_key(|x|x.0);
            let mut failure=None;
            // Independent public-slot simulation, no original private pull/put.
            for(raw,n)in needs{
                let mut rest=n;
                for slot in &mut expected{if let Some((id,q))=*slot{if id==raw{
                    let take=rest.min(q);rest-=take;*slot=if q==take{None}else{Some((id,q-take))};
                }}if rest==0{break}}
                if rest!=0{failure=Some(inventory::Error::Insufficient);break}
            }
            if failure.is_none(){
                let out_id=id(out);let limit=u16::from(p.item(p.item_by_name(out).unwrap()).unwrap().max_stack);let mut rest=u16::from(*count);
                for slot in &mut expected{if let Some((raw,q))=*slot{if raw==out_id{
                    let add=rest.min(limit-q);rest-=add;*slot=Some((raw,q+add));
                }}if rest==0{break}}
                for slot in &mut expected{if rest==0{break}if slot.is_none(){let add=rest.min(limit);rest-=add;*slot=Some((out_id,add));}}
                if rest!=0{failure=Some(inventory::Error::NoRoom)}
            }
            if failure.is_some(){rejects+=1}else{success+=1}
            for(r,path)in [(&a,MatchPath::Scan),(&b,MatchPath::Indexed)]{
                let mut inv=original.clone();let got=r.craft(&mut inv,req.input(),path);
                if let Some(err)=failure{assert_eq!(got,Err(Error::Inventory(err)));assert_eq!(inv,original);}
                else{
                    assert_eq!(got,Ok(CraftResult{output:p.item_by_name(out).unwrap(),count:*count,consumed:ingredients.iter().map(|x|x.1).sum()}));
                    assert_eq!(inv.revision(),original.revision()+1);
                    for (i,slot) in expected.iter().enumerate(){assert_eq!(inv.get_slot(&p,i).unwrap().map(|v|(v.item.id().raw(),u16::from(v.count))),*slot);}
                }
            }
        }
        assert!(success>3000&&rejects>1000,"fixture did not cover both paths");
        println!("synthetic independently checked atomic layouts: success={success}, reject={rejects}");
    }
    #[test]fn independent_grid_match_oracle_exhaustive_and_random(){
        let p=representative_pack();let d=overlay(&p);let(a,b)=pair_registry(&p,&d);
        let si=|name:&str,c:u8|Some(stack(&p,name,c));
        let alphabet=[None,si(SLATE,1),si(SLATE,2),si(SLATE,64),si(AMBER,1),si(GRAIN,1),si(GRAIN,2),si(ROD,1)];
        let sig=|s:Option<Stack>|s.map(|v|(v.item.id().raw(),v.count));
        let panel=[si(SLATE,1),None,si(AMBER,1),None].map(sig);
        let frame=[None,si(SLATE,1),None,si(AMBER,1)].map(sig);
        let bundle=[si(SLATE,64);9].map(sig);
        let tool=[None,si(GRAIN,2),None,None,si(SLATE,1),None,None,None,None].map(sig);
        let old_bag=BTreeMap::from([(p.item_by_name(SLATE).unwrap().id().raw(),2u16)]);
        let mix_bag=BTreeMap::from([(p.item_by_name(GRAIN).unwrap().id().raw(),1u16),(p.item_by_name(ROD).unwrap().id().raw(),1u16)]);
        let oracle=|width:u8,cells:&[Option<Stack>]|->R<Option<&'static str>>{
            let values=cells.iter().copied().map(sig).collect::<Vec<_>>();
            let mut bag=BTreeMap::new();
            for &(id,c)in values.iter().flatten(){*bag.entry(id).or_insert(0u16)+=u16::from(c);}
            if bag.is_empty(){return Err(Error::Count)}
            let mut hits=Vec::new();
            if bag==old_bag{hits.push("native_demo:make_amber_tile");}
            if bag==mix_bag{hits.push("native_demo:mix_recipe");}
            if width==2&&values==panel{hits.push("native_demo:panel_recipe");}
            if width==2&&values==frame{hits.push("native_demo:frame_recipe");}
            if width==3&&values==bundle{hits.push("native_demo:bundle_recipe");}
            if width==3&&values==tool{hits.push("native_demo:tool_recipe");}
            assert!(hits.len()<=1);Ok(hits.first().copied())
        };
        let check=|width,cells:&[Option<Stack>]|{
            let wanted=oracle(width,cells);
            for(r,path)in [(&a,MatchPath::Scan),(&b,MatchPath::Indexed)]{
                let observed=r.match_input(Input::Grid{width,cells},path).map(|v|v.map(|m|m.name));
                assert_eq!(observed,wanted);
            }
        };
        for mut i in 0..alphabet.len().pow(4){
            let mut cells=[None;4];for v in &mut cells{*v=alphabet[i%alphabet.len()];i/=alphabet.len();}
            check(2,&cells);
        }
        let mut rng=0x671ef1e4afa33872u64;
        for _ in 0..12_000{
            let mut cells=[None;9];for v in &mut cells{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;*v=alphabet[(rng as usize)%alphabet.len()];}
            check(3,&cells);
        }
        check(3,&[si(SLATE,64);9]);check(3,&[None,si(GRAIN,2),None,None,si(SLATE,1),None,None,None,None]);
    }

}
