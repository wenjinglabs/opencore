// Original declarative flexible rectangle compiler, appended to pinned
// exact NRECIPE1 implementation. No Java/JAR/tags/wildcards/game actions.
pub const FLEX_GRID2:u8=1;
pub const FLEX_GRID3:u8=2;
pub const FLEX_MAX_VARIANTS:usize=26; // two orientations * (4+9 placements)
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Ingredient<'a>{pub name:&'a str,pub count:u8}
#[derive(Clone,Copy,Debug)]pub struct FlexibleRecipe<'a>{
 pub name:&'a str,pub output:Ingredient<'a>,pub width:u8,pub height:u8,pub cells:&'a[Option<Ingredient<'a>>],pub grids:u8,pub trim:bool,pub reflect:bool,
}
#[derive(Clone,Copy,Debug)]pub struct FlexibleDocument<'a>{pub owner:&'a str,pub pack_fingerprint:[u8;32],pub recipes:&'a[FlexibleRecipe<'a>]}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
#[repr(C)]struct Normal{w:u8,h:u8,reserved:[u8;2],words:[u32;9]}
fn normalize(w:u8,h:u8,words:&[u32])->R<Normal>{
 let(w,h)=(usize::from(w),usize::from(h));if !(1..=3).contains(&w)||!(1..=3).contains(&h)||words.len()!=w*h{return Err(Error::Malformed)}
 let(mut min_x,mut min_y,mut max_x,mut max_y)=(w,h,0,0);for (i,&v)in words.iter().enumerate(){if v!=0{let(x,y)=(i%w,i/w);min_x=min_x.min(x);max_x=max_x.max(x);min_y=min_y.min(y);max_y=max_y.max(y)}}
 if min_x==w{return Err(Error::Count)}let(ww,hh)=(max_x-min_x+1,max_y-min_y+1);let mut out=Normal{w:ww as u8,h:hh as u8,reserved:[0;2],words:[0;9]};
 for y in 0..hh{for x in 0..ww{out.words[y*ww+x]=words[(y+min_y)*w+x+min_x]}}Ok(out)
}
fn mirror(n:Normal)->Normal{let mut out=n;let(w,h)=(n.w as usize,n.h as usize);for y in 0..h{for x in 0..w{out.words[y*w+x]=n.words[y*w+(w-1-x)]}}out}
fn grid_bit(n:u8)->u8{if n==2{FLEX_GRID2}else{FLEX_GRID3}}
fn orientations(n:Normal,reflect:bool)->[Option<Normal>;2]{let reflected=mirror(n);[Some(n),(reflect&&reflected!=n).then_some(reflected)]}
fn variants(n:Normal,grids:u8,reflect:bool)->R<Vec<Key>>{
 if grids==0||grids&!(FLEX_GRID2|FLEX_GRID3)!=0{return Err(Error::Malformed)}let mut keys=Vec::with_capacity(FLEX_MAX_VARIANTS);
 for grid in [2u8,3]{if grids&grid_bit(grid)==0{continue}if n.w>grid||n.h>grid{return Err(Error::Malformed)}
  for f in orientations(n,reflect).into_iter().flatten(){for y in 0..=(grid-f.h){for x in 0..=(grid-f.w){let mut k=Key::new(grid);k.len=grid*grid;for dy in 0..f.h{for dx in 0..f.w{let src=(dy*f.w+dx)as usize;let dst=((y+dy)*grid+x+dx)as usize;k.words[dst]=f.words[src];}}keys.push(k)}}}
 }keys.sort_unstable();keys.dedup();assert!(!keys.is_empty()&&keys.len()<=FLEX_MAX_VARIANTS);Ok(keys)
}
#[derive(Debug)]struct FlexRule{name:String,normal:Normal,grids:u8,reflect:bool,output_raw:u16,output_count:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]struct NormalIndex{grid:u8,key:Normal,rule:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct FlexMemory{pub exact_registry_bytes:usize,pub logical_names_bytes:usize,pub logical_records_bytes:usize,pub mapping_or_normal_index_bytes:usize}
impl FlexMemory{pub fn retained_backing(self)->usize{self.exact_registry_bytes+self.logical_names_bytes+self.logical_records_bytes+self.mapping_or_normal_index_bytes}}
pub struct ExpandedRegistry<'a>{registry:RecipeRegistry<'a>,names:Vec<String>,variant_rules:Vec<u16>,logical_fingerprint:[u8;32]}
pub struct CompactRegistry<'a>{exact:RecipeRegistry<'a>,rules:Vec<FlexRule>,index:Option<Vec<NormalIndex>>,fingerprint:[u8;32],logical_fingerprint:[u8;32],expanded_count:usize}
pub struct FlexibleCompilation<'a>{pub expanded:ExpandedRegistry<'a>,pub compact:CompactRegistry<'a>,pub documents:Vec<String>}
const NOT_FLEX:u16=u16::MAX;
impl std::fmt::Debug for FlexibleCompilation<'_>{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("FlexibleCompilation").field("expanded",&self.expanded.len()).field("logical",&self.compact.len()).finish()}}
impl ExpandedRegistry<'_>{
 pub fn len(&self)->usize{self.registry.len()}
 pub fn logical_flexible_count(&self)->usize{self.names.len()}
 pub fn fingerprint(&self)->[u8;32]{self.registry.fingerprint()}
 pub fn logical_fingerprint(&self)->[u8;32]{self.logical_fingerprint}
 pub fn pack_fingerprint(&self)->[u8;32]{self.registry.pack_fingerprint()}
 pub fn preferred_path(&self)->MatchPath{self.registry.preferred_path()}
 pub fn memory(&self)->FlexMemory{FlexMemory{exact_registry_bytes:self.registry.memory().retained_backing(),logical_names_bytes:self.names.iter().map(String::capacity).sum(),logical_records_bytes:self.names.capacity()*size_of::<String>(),mapping_or_normal_index_bytes:self.variant_rules.capacity()*size_of::<u16>()}}
 pub fn exact_registry(&self)->&RecipeRegistry<'_>{&self.registry}
 pub fn match_input(&self,input:Input<'_>,path:MatchPath)->R<Option<Match<'_>>>{
    let Some(mut m)=self.registry.match_input(input,path)?else{return Ok(None)};
    let i=self.registry.recipes.binary_search_by(|r|r.name.as_str().cmp(m.name)).expect("actual registry name");let which=self.variant_rules[i];if which!=NOT_FLEX{m.name=&self.names[which as usize];}Ok(Some(m))
 }
 pub fn craft(&self,inventory:&mut Inventory,input:Input<'_>,path:MatchPath)->R<CraftResult>{self.registry.craft(inventory,input,path)}
}
#[derive(Clone,Copy)]struct Choice<'a>{name:&'a str,output_raw:u16,output_count:u8}
impl CompactRegistry<'_>{
 pub fn len(&self)->usize{self.exact.len()+self.rules.len()}
 pub fn expanded_count(&self)->usize{self.expanded_count}
 pub fn logical_flexible_count(&self)->usize{self.rules.len()}
 pub fn fingerprint(&self)->[u8;32]{self.fingerprint}
 pub fn logical_fingerprint(&self)->[u8;32]{self.logical_fingerprint}
 pub fn pack_fingerprint(&self)->[u8;32]{self.exact.pack_fingerprint()}
 pub fn preferred_path(&self)->MatchPath{if self.index.is_some(){MatchPath::Indexed}else{MatchPath::Scan}}
 pub fn memory(&self)->FlexMemory{FlexMemory{exact_registry_bytes:self.exact.memory().retained_backing(),logical_names_bytes:self.rules.iter().map(|r|r.name.capacity()).sum(),logical_records_bytes:self.rules.capacity()*size_of::<FlexRule>(),mapping_or_normal_index_bytes:self.index.as_ref().map_or(0,|v|v.capacity()*size_of::<NormalIndex>())}}
 fn find(&self,q:&Query,path:MatchPath)->R<Option<Choice<'_>>>{
    let existing=self.exact.find(q,path)?.map(|r|Choice{name:&r.name,output_raw:r.output_raw,output_count:r.output_count});
    let flex=if let Some(shape)=q.shape{let size=shape.kind;let key=normalize(size,size,&shape.words[..shape.len as usize])?;
       match path{
        MatchPath::Scan=>{let mut found=None;let reflected=mirror(key);for r in &self.rules{if r.grids&grid_bit(size)!=0&&(r.normal==key||(r.reflect&&r.normal==reflected)){if found.is_some(){return Err(Error::Ambiguous)}found=Some(r)}}found},
        MatchPath::Indexed=>{let idx=self.index.as_ref().ok_or(Error::IndexUnavailable)?;idx.binary_search_by_key(&(size,key),|x|(x.grid,x.key)).ok().map(|i|&self.rules[idx[i].rule as usize])}
       }.map(|r|Choice{name:&r.name,output_raw:r.output_raw,output_count:r.output_count})
    }else{None};
    if existing.is_some()&&flex.is_some(){return Err(Error::Ambiguous)}Ok(existing.or(flex))
 }
 pub fn match_input(&self,input:Input<'_>,path:MatchPath)->R<Option<Match<'_>>>{let q=query(self.exact.pack,input)?;let Some(r)=self.find(&q,path)?else{return Ok(None)};let pack=self.exact.pack;Ok(Some(Match{name:r.name,output:pack.bind_item_raw(r.output_raw,pack.fingerprint())?,output_count:r.output_count,consumed:q.bag.consumed()}))}
 pub fn craft(&self,inventory:&mut Inventory,input:Input<'_>,path:MatchPath)->R<CraftResult>{let pack=self.exact.pack;if inventory.fingerprint()!=pack.fingerprint(){return Err(Error::PackMismatch)}let q=query(pack,input)?;let r=self.find(&q,path)?.ok_or(Error::NoRecipe)?;Ok(inventory.apply_registry_recipe(pack,&q.bag,r.output_raw,r.output_count)?)}
}
struct PlanRule{rule:FlexRule,keys:Vec<Key>}
fn variant_name(name:&str,i:usize)->String{format!("{name}/__flex_v1_{i:02}")}
fn row(pack:&Pack,name:&str,key:&Key,r:&FlexRule)->R<String>{
 use std::fmt::Write;let item=|v:u16|->R<&str>{Ok(&pack.item(pack.bind_item_raw(v,pack.fingerprint())?)?.name)};
 let mut line=format!("recipe\t{name}\tshaped{}\t{}\t{}",key.kind,item(r.output_raw)?,r.output_count);
 for &w in &key.words[..key.len as usize]{if w==0{line.push_str("\t-")}else{write!(&mut line,"\t{}={}",item(raw(w))?,qty(w)).expect("String")}}
 if line.len()>MAX_LINE{return Err(Error::Limit)}Ok(line)
}
/// Compile only exact bounded authored data. Flexible declarations carry
/// the exact Pack fingerprint; all names/counts/dependencies use the pinned
/// validator. No textual pattern wildcards or executable behavior. BOTH
/// grid bits explicit; reject requested grid too small after trimming.
/// Preflight all old/exact+expanded recipe counts/conflicts/merged doc
/// size, then use actual register for final exact registry/DAG authority.
/// Compact candidate keeps equivalent validation evidence/fingerprint and
/// matching scope; it intentionally does not retain expanded variants.
pub fn compile_flexible<'a>(pack:&'a Pack,exact_overlays:&[&str],docs:&[FlexibleDocument<'_>],policy:IndexPolicy)->R<FlexibleCompilation<'a>>{
 if docs.len()>MAX_DOCS{return Err(Error::Limit)}
 // Validate all original exact overlays first, preserving old names,
 // old+exact ambiguity and dependency/cycle rules, no override.
 let mut exact=register(pack,exact_overlays,IndexPolicy::Indexed)?;let o=owners(pack)?;let mut seen_docs=BTreeSet::new();let mut names:BTreeSet<String>=exact.recipes.iter().map(|r|r.name.clone()).collect();
 let mut all_keys:BTreeSet<Key>=exact.recipes.iter().map(|r|r.key).collect();let shapeless:BTreeSet<Key>=exact.recipes.iter().filter(|r|r.key.kind==0).map(|r|r.key).collect();
 let mut plan=Vec::new();let mut total=exact.len();
 for d in docs{
    if d.pack_fingerprint!=pack.fingerprint(){return Err(Error::PackMismatch)}if !ns_ok(d.owner){return Err(Error::Name)}let deps=o.get(d.owner).ok_or(Error::UnknownPackage)?;if !seen_docs.insert(d.owner){return Err(Error::DuplicateDocument)}
    if d.recipes.is_empty(){return Err(Error::Malformed)}if d.recipes.len()>MAX_RECIPES||plan.len()+d.recipes.len()>MAX_RECIPES{return Err(Error::Limit)}
    for r in d.recipes{
        if namespace(r.name)?!=d.owner{return Err(Error::Namespace)}if !names.insert(r.name.to_owned()){return Err(Error::DuplicateRecipe)}
        if !(1..=3).contains(&r.width)||!(1..=3).contains(&r.height)||r.cells.len()!=usize::from(r.width)*usize::from(r.height){return Err(Error::Malformed)}
        let output_raw=resolve(pack,r.output.name,r.output.count,d.owner,deps,true)?;let mut words=[0u32;9];for(i,c)in r.cells.iter().enumerate(){if let Some(v)=c{let id=resolve(pack,v.name,v.count,d.owner,deps,false)?;words[i]=code(id,u16::from(v.count))}}
        let normal=normalize(r.width,r.height,&words[..r.cells.len()])?;if !r.trim&&(normal.w!=r.width||normal.h!=r.height){return Err(Error::Malformed)}let keys=variants(normal,r.grids,r.reflect)?;
        total=total.checked_add(keys.len()).ok_or(Error::Limit)?;if total>MAX_RECIPES{return Err(Error::Limit)}
        for k in &keys{if !all_keys.insert(*k)||shapeless.contains(&k.shape_bag()?){return Err(Error::Ambiguous)}}
        plan.push(PlanRule{rule:FlexRule{name:r.name.to_owned(),normal,grids:r.grids,reflect:r.reflect,output_raw,output_count:r.output.count},keys});
    }
 }
 plan.sort_unstable_by(|a,b|a.rule.name.cmp(&b.rule.name));
 // All logical names are reserved first. Generated variant names must not
 // collide with any existing, logical, or generated name; no prefix guessing.
 let mut map=Vec::with_capacity(total-exact.len());let mut grouped:BTreeMap<String,Vec<String>>=BTreeMap::new();
 for text in exact_overlays{let mut lines=text.lines();let h=fields(lines.next().ok_or(Error::Header)?)?;let owner=h[1];grouped.insert(owner.to_owned(),lines.map(str::to_owned).collect());}
 for(i,r)in plan.iter().enumerate(){let owner=namespace(&r.rule.name)?;let rows=grouped.entry(owner.to_owned()).or_default();for(j,k)in r.keys.iter().enumerate(){let n=variant_name(&r.rule.name,j);namespace(&n)?;if !names.insert(n.clone()){return Err(Error::DuplicateRecipe)}rows.push(row(pack,&n,k,&r.rule)?);map.push((n,i as u16));}}
 if grouped.len()>MAX_DOCS{return Err(Error::Limit)}
 let mut documents=Vec::with_capacity(grouped.len());for(owner,mut rows)in grouped{if rows.is_empty()||1+rows.len()>MAX_LINES{return Err(Error::Limit)}rows.sort_unstable();let header=format!("NRECIPE1\t{owner}\t{}",fingerprint_hex(pack.fingerprint()));let bytes=header.len()+rows.iter().map(|s|1+s.len()).sum::<usize>();if bytes>MAX_DOC_BYTES{return Err(Error::Limit)}let mut doc=String::with_capacity(bytes);doc.push_str(&header);for r in rows{doc.push('\n');doc.push_str(&r)}documents.push(doc)}
 let refs:Vec<_>=documents.iter().map(String::as_str).collect();let expanded=register(pack,&refs,policy)?;assert_eq!(expanded.len(),total);let fingerprint=expanded.fingerprint();
 let mut rules:Vec<_>=plan.into_iter().map(|p|p.rule).collect();
 // Moving smaller rule records can reuse wider PlanRule backing. Explicit
 // cold-only shrink requests only rule count; measure actual capacity.
 rules.shrink_to_fit();let names=rules.iter().map(|r|r.name.clone()).collect();let mut variant_rules=vec![NOT_FLEX;total];
 // Exact authority digest is the unchanged NRECIPE1 expanded registry.
 // Logical presentation has its own identity: hand-authored equivalent
 // exact generated names could share authority bytes but not the mapping.
 map.sort_unstable_by(|a,b|a.0.cmp(&b.0));let mut h=hash::Sha256::new();h.update(b"OpenCore-flex-logical-v1\0");h.update(&fingerprint);h.update(&(map.len()as u32).to_le_bytes());
 for(n,i)in &map{let logical=&rules[*i as usize].name;h.update(&(n.len()as u16).to_le_bytes());h.update(n.as_bytes());h.update(&(logical.len()as u16).to_le_bytes());h.update(logical.as_bytes());}let logical_fingerprint=h.finish();
 for(n,i)in map{let p=expanded.recipes.binary_search_by(|r|r.name.cmp(&n)).expect("compiled actual variant");assert_eq!(variant_rules[p],NOT_FLEX);variant_rules[p]=i;}
 let compact_index=match policy{IndexPolicy::ScanOnly=>false,IndexPolicy::Indexed=>true,IndexPolicy::Adaptive=>exact.len()+rules.len()>=ADAPTIVE_INDEX_MIN};
 let index=if compact_index{let mut idx=Vec::with_capacity(rules.len()*4);for(i,r)in rules.iter().enumerate(){for grid in [2u8,3]{if r.grids&grid_bit(grid)!=0{for key in orientations(r.normal,r.reflect).into_iter().flatten(){idx.push(NormalIndex{grid,key,rule:i as u16})}}}}
    idx.sort_unstable_by_key(|r|(r.grid,r.key));if idx.windows(2).any(|p|(p[0].grid,p[0].key)==(p[1].grid,p[1].key)){return Err(Error::Ambiguous)}idx.shrink_to_fit();Some(idx)
 }else{exact.index=None;exact.memory.index_capacity_bytes=0;None};
 Ok(FlexibleCompilation{expanded:ExpandedRegistry{registry:expanded,names,variant_rules,logical_fingerprint},compact:CompactRegistry{exact,rules,index,fingerprint,logical_fingerprint,expanded_count:total},documents})
}

/// Retain only actual expanded registry + stable logical mapping. The
/// validation-time compact candidate and merged documents drop on return.
pub fn compile_expanded<'a>(pack:&'a Pack,exact:&[&str],docs:&[FlexibleDocument<'_>],policy:IndexPolicy)->R<ExpandedRegistry<'a>>{
    let FlexibleCompilation{expanded,compact,documents}=compile_flexible(pack,exact,docs,policy)?;drop(compact);drop(documents);Ok(expanded)
}
/// Retain only compact normalized candidate + exact base registry. Full
/// expanded authority verification happens first and is released, as are
/// generated documents. Transient peak can exceed either retained form.
pub fn compile_compact<'a>(pack:&'a Pack,exact:&[&str],docs:&[FlexibleDocument<'_>],policy:IndexPolicy)->R<CompactRegistry<'a>>{
    let FlexibleCompilation{expanded,compact,documents}=compile_flexible(pack,exact,docs,policy)?;drop(expanded);drop(documents);Ok(compact)
}
