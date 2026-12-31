// Original explicit finite item alternative recipe experiment, appended to
// pinned NRECIPE1. No Minecraft implicit tags or arbitrary script/behavior.
pub const TAG_MAX_SETS:usize=128;
pub const TAG_MAX_MEMBERS:usize=16;
#[derive(Clone,Copy,Debug)]pub struct ItemTag<'a>{pub name:&'a str,pub members:&'a[&'a str]}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum IngredientChoice<'a>{Item(&'a str),Tag(&'a str)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct AlternativeIngredient<'a>{pub choice:IngredientChoice<'a>,pub count:u8}
#[derive(Clone,Copy,Debug)]pub enum AlternativeInput<'a>{Shapeless(&'a[AlternativeIngredient<'a>]),Grid{width:u8,cells:&'a[Option<AlternativeIngredient<'a>>]}}
#[derive(Clone,Copy,Debug)]pub struct AlternativeRecipe<'a>{pub name:&'a str,pub output:&'a str,pub output_count:u8,pub input:AlternativeInput<'a>}
#[derive(Clone,Copy,Debug)]pub struct AlternativeDocument<'a>{pub owner:&'a str,pub pack_fingerprint:[u8;32],pub tags:&'a[ItemTag<'a>],pub recipes:&'a[AlternativeRecipe<'a>]}
#[derive(Debug)]struct ResolvedTag{name:String,members:Vec<u16>}
#[repr(C)]#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,PartialOrd,Ord)]struct Atom{value:u16,count:u8,kind:u8}
const _:()=assert!(size_of::<Atom>()==4);
impl Atom{
 fn is_empty(self)->bool{self.kind==0}
 fn members<'a>(&'a self,tags:&'a[ResolvedTag])->&'a[u16]{match self.kind{0=>&[],1=>std::slice::from_ref(&self.value),2=>&tags[self.value as usize].members,_=>unreachable!()}}
 fn matches(&self,word:u32,tags:&[ResolvedTag])->bool{if self.is_empty(){word==0}else{word!=0&&qty(word)==u16::from(self.count)&&self.members(tags).binary_search(&raw(word)).is_ok()}}
 fn alternatives(&self,tags:&[ResolvedTag])->usize{self.members(tags).len().max(1)}
}
#[derive(Debug)]struct AltRule{name:String,kind:u8,len:u8,atoms:[Atom;9],output_raw:u16,output_count:u8}
impl AltRule{
 fn atoms(&self)->&[Atom]{&self.atoms[..self.len as usize]}
 fn matches(&self,q:&Query,tags:&[ResolvedTag])->bool{
    if self.kind==0{if q.bag.len!=self.len{return false}
        // Compilation rejects every potential duplicate-ID shapeless
        // assignment: atom member sets pairwise disjoint. Exact number of
        // tokens and one match per atom => complete bijection.
        self.atoms().iter().all(|a|q.bag.words[..q.bag.len()].iter().any(|&w|a.matches(w,tags)))
    }else{q.shape.as_ref().is_some_and(|s|s.kind==self.kind&&s.len==self.len&&self.atoms().iter().zip(&s.words).all(|(a,&w)|a.matches(w,tags)))}
 }
 fn combinations(&self,tags:&[ResolvedTag])->R<usize>{self.atoms().iter().try_fold(1usize,|p,a|p.checked_mul(a.alternatives(tags)).filter(|&v|v<=MAX_RECIPES).ok_or(Error::Limit))}
 fn variants(&self,tags:&[ResolvedTag],combinations:usize)->R<Vec<Key>>{
    let mut result=Vec::with_capacity(combinations);
    for variant in 0..combinations{
        let mut remain=variant;let mut k=Key::new(self.kind);if self.kind!=0{k.len=self.len}
        for (i,a)in self.atoms().iter().enumerate(){
            let members=a.members(tags);if members.is_empty(){continue}
            let id=members[remain%members.len()];remain/=members.len();
            if self.kind==0{k.insert(id,u16::from(a.count),true)?}else{k.words[i]=code(id,u16::from(a.count));}
        }
        assert_eq!(remain,0);result.push(k);
    }
    result.sort_unstable();if result.windows(2).any(|p|p[0]==p[1]){return Err(Error::Ambiguous)}
    Ok(result)
 }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]#[repr(C)]struct Anchor{word:u32,kind:u8,slot:u8,rule:u16}
const _:()=assert!(size_of::<Anchor>()==8);
impl Anchor{fn key(self)->(u8,u8,u32){(self.kind,self.slot,self.word)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct AlternativeMemory{pub registry_bytes:usize,pub name_bytes:usize,pub rule_bytes:usize,pub tag_record_bytes:usize,pub tag_member_bytes:usize,pub index_or_mapping_bytes:usize}
impl AlternativeMemory{pub fn retained_backing(self)->usize{self.registry_bytes+self.name_bytes+self.rule_bytes+self.tag_record_bytes+self.tag_member_bytes+self.index_or_mapping_bytes}}
pub struct ExpandedAlternatives<'a>{registry:RecipeRegistry<'a>,names:Vec<String>,mapping:Vec<u16>,logical_fingerprint:[u8;32]}
pub struct CompactAlternatives<'a>{exact:RecipeRegistry<'a>,tags:Vec<ResolvedTag>,rules:Vec<AltRule>,anchors:Option<Vec<Anchor>>,fingerprint:[u8;32],logical_fingerprint:[u8;32],expanded_count:usize}
pub struct AlternativeCompilation<'a>{pub expanded:ExpandedAlternatives<'a>,pub compact:CompactAlternatives<'a>,pub documents:Vec<String>}
impl std::fmt::Debug for AlternativeCompilation<'_>{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("AlternativeCompilation").field("expanded",&self.expanded.len()).field("logical",&self.compact.len()).finish()}}
const NOT_ALT:u16=u16::MAX;
impl ExpandedAlternatives<'_>{
 pub fn len(&self)->usize{self.registry.len()}
 pub fn logical_alternative_count(&self)->usize{self.names.len()}
 pub fn fingerprint(&self)->[u8;32]{self.registry.fingerprint()}
 pub fn logical_fingerprint(&self)->[u8;32]{self.logical_fingerprint}
 pub fn preferred_path(&self)->MatchPath{self.registry.preferred_path()}
 pub fn pack_fingerprint(&self)->[u8;32]{self.registry.pack_fingerprint()}
 pub fn memory(&self)->AlternativeMemory{AlternativeMemory{registry_bytes:self.registry.memory().retained_backing(),name_bytes:self.names.iter().map(String::capacity).sum(),rule_bytes:self.names.capacity()*size_of::<String>(),tag_record_bytes:0,tag_member_bytes:0,index_or_mapping_bytes:self.mapping.capacity()*size_of::<u16>()}}
 pub fn exact_registry(&self)->&RecipeRegistry<'_>{&self.registry}
 pub fn match_input(&self,input:Input<'_>,path:MatchPath)->R<Option<Match<'_>>>{
    let Some(mut m)=self.registry.match_input(input,path)?else{return Ok(None)};
    let pos=self.registry.recipes.binary_search_by(|r|r.name.as_str().cmp(m.name)).expect("verified registry");
    if self.mapping[pos]!=NOT_ALT{m.name=&self.names[self.mapping[pos]as usize]}Ok(Some(m))
 }
 pub fn craft(&self,inv:&mut Inventory,input:Input<'_>,path:MatchPath)->R<CraftResult>{self.registry.craft(inv,input,path)}
}
#[derive(Clone,Copy)]struct AltChoice<'a>{name:&'a str,output_raw:u16,output_count:u8}
impl CompactAlternatives<'_>{
 pub fn len(&self)->usize{self.exact.len()+self.rules.len()}
 pub fn expanded_count(&self)->usize{self.expanded_count}
 pub fn logical_alternative_count(&self)->usize{self.rules.len()}
 pub fn fingerprint(&self)->[u8;32]{self.fingerprint}
 pub fn logical_fingerprint(&self)->[u8;32]{self.logical_fingerprint}
 pub fn pack_fingerprint(&self)->[u8;32]{self.exact.pack_fingerprint()}
 pub fn preferred_path(&self)->MatchPath{if self.anchors.is_some(){MatchPath::Indexed}else{MatchPath::Scan}}
 pub fn memory(&self)->AlternativeMemory{AlternativeMemory{registry_bytes:self.exact.memory().retained_backing(),name_bytes:self.rules.iter().map(|r|r.name.capacity()).sum::<usize>()+self.tags.iter().map(|t|t.name.capacity()).sum::<usize>(),rule_bytes:self.rules.capacity()*size_of::<AltRule>(),tag_record_bytes:self.tags.capacity()*size_of::<ResolvedTag>(),tag_member_bytes:self.tags.iter().map(|t|t.members.capacity()*size_of::<u16>()).sum(),index_or_mapping_bytes:self.anchors.as_ref().map_or(0,|v|v.capacity()*size_of::<Anchor>())}}
 fn find(&self,q:&Query,path:MatchPath)->R<Option<AltChoice<'_>>>{
    let mut found=self.exact.find(q,path)?.map(|r|AltChoice{name:&r.name,output_raw:r.output_raw,output_count:r.output_count});
    let mut consider=|i:usize|->R<()>{
        let r=&self.rules[i];if r.matches(q,&self.tags){if found.is_some(){return Err(Error::Ambiguous)}found=Some(AltChoice{name:&r.name,output_raw:r.output_raw,output_count:r.output_count})}Ok(())
    };
    match path{
      MatchPath::Scan=>for i in 0..self.rules.len(){consider(i)?},
      MatchPath::Indexed=>{
        let entries=self.anchors.as_ref().ok_or(Error::IndexUnavailable)?;
        // Every rule has exactly one fixed anchor atom, chosen at compile.
        // A query visits each bag word exactly once (unique raw), or each
        // shaped slot exactly once; no duplicate consideration of one rule.
        let mut visit=|key:(u8,u8,u32)|->R<()>{let start=entries.partition_point(|a|a.key()<key);let end=entries.partition_point(|a|a.key()<=key);for a in &entries[start..end]{consider(a.rule as usize)?}Ok(())};
        for &word in &q.bag.words[..q.bag.len()]{visit((0,0,word))?}
        if let Some(s)=q.shape{for(i,&word)in s.words[..s.len()].iter().enumerate(){if word!=0{visit((s.kind,i as u8,word))?}}}
      }
    }Ok(found)
 }
 pub fn match_input(&self,input:Input<'_>,path:MatchPath)->R<Option<Match<'_>>>{let pack=self.exact.pack;let q=query(pack,input)?;let Some(m)=self.find(&q,path)?else{return Ok(None)};Ok(Some(Match{name:m.name,output:pack.bind_item_raw(m.output_raw,pack.fingerprint())?,output_count:m.output_count,consumed:q.bag.consumed()}))}
 pub fn craft(&self,inv:&mut Inventory,input:Input<'_>,path:MatchPath)->R<CraftResult>{let pack=self.exact.pack;if inv.fingerprint()!=pack.fingerprint(){return Err(Error::PackMismatch)}let q=query(pack,input)?;let m=self.find(&q,path)?.ok_or(Error::NoRecipe)?;Ok(inv.apply_registry_recipe(pack,&q.bag,m.output_raw,m.output_count)?)}
}
fn resolve_atom(pack:&Pack,owner:&str,deps:&BTreeSet<&str>,tags:&[ResolvedTag],i:AlternativeIngredient<'_>)->R<Atom>{
    match i.choice{
        IngredientChoice::Item(n)=>Ok(Atom{value:resolve(pack,n,i.count,owner,deps,false)?,count:i.count,kind:1}),
        IngredientChoice::Tag(n)=>{
            if namespace(n)?!=owner{return Err(Error::Namespace)}
            let ix=tags.binary_search_by(|t|t.name.as_str().cmp(n)).map_err(|_|Error::UnknownItem)?;
            // Every allowed alternative must meet the per-cell stack cap.
            for &raw in &tags[ix].members{let item=pack.bind_item_raw(raw,pack.fingerprint())?;validate_bound(pack,Stack{item,count:i.count})?;}
            Ok(Atom{value:ix as u16,count:i.count,kind:2})
        }
    }
}
fn rule_row(pack:&Pack,name:&str,k:&Key,r:&AltRule)->R<String>{
    use std::fmt::Write;
    let item=|v:u16|->R<&str>{Ok(&pack.item(pack.bind_item_raw(v,pack.fingerprint())?)?.name)};
    let kind=match k.kind{0=>"shapeless",2=>"shaped2",3=>"shaped3",_=>unreachable!()};
    let mut line=format!("recipe\t{name}\t{kind}\t{}\t{}",item(r.output_raw)?,r.output_count);
    for &word in &k.words[..k.len()]{if word==0{line.push_str("\t-")}else{write!(&mut line,"\t{}={}",item(raw(word))?,qty(word)).expect("String")}}
    if line.len()>MAX_LINE{return Err(Error::Limit)}Ok(line)
}
fn frame_name(h:&mut hash::Sha256,n:&str){h.update(&(n.len()as u16).to_le_bytes());h.update(n.as_bytes())}
/// Explicit bounded declarations; authority remains actual immutable
/// NRECIPE1 after expansion, including pre-existing pack and exact overlays.
/// Only exact local tags, no wildcard/nesting/partial filtered crossproduct.
pub fn compile_alternatives<'a>(pack:&'a Pack,exact_overlays:&[&str],docs:&[AlternativeDocument<'_>],policy:IndexPolicy)->R<AlternativeCompilation<'a>>{
    if docs.len()>MAX_DOCS{return Err(Error::Limit)}
    let mut exact=register(pack,exact_overlays,IndexPolicy::Indexed)?;
    let o=owners(pack)?;let mut seen_docs=BTreeSet::new();let mut tag_names=BTreeSet::new();let mut tags=Vec::new();
    let mut logical_total=0usize;
    for d in docs{
        if d.pack_fingerprint!=pack.fingerprint(){return Err(Error::PackMismatch)}if !ns_ok(d.owner){return Err(Error::Name)}
        let deps=o.get(d.owner).ok_or(Error::UnknownPackage)?;
        if !seen_docs.insert(d.owner){return Err(Error::DuplicateDocument)}
        if d.tags.is_empty()&&d.recipes.is_empty(){return Err(Error::Malformed)}
        if tags.len().checked_add(d.tags.len()).filter(|&n|n<=TAG_MAX_SETS).is_none(){return Err(Error::Limit)}
        logical_total=logical_total.checked_add(d.recipes.len()).filter(|&n|n<=MAX_RECIPES).ok_or(Error::Limit)?;
        for t in d.tags{
            if namespace(t.name)?!=d.owner{return Err(Error::Namespace)}
            if !tag_names.insert(t.name){return Err(Error::DuplicateRecipe)}
            if !(1..=TAG_MAX_MEMBERS).contains(&t.members.len()){return Err(Error::Limit)}
            let mut members=Vec::with_capacity(t.members.len());for &name in t.members{members.push(resolve(pack,name,1,d.owner,deps,false)?);}
            members.sort_unstable();if members.windows(2).any(|p|p[0]==p[1]){return Err(Error::Ambiguous)}
            tags.push(ResolvedTag{name:t.name.to_owned(),members});
        }
    }
    tags.sort_unstable_by(|a,b|a.name.cmp(&b.name));tags.shrink_to_fit();
    let mut names:BTreeSet<String>=exact.recipes.iter().map(|r|r.name.clone()).collect();
    let mut rules=Vec::with_capacity(logical_total);let mut total=exact.len();
    for d in docs{let deps=o.get(d.owner).expect("checked owner");
        for r in d.recipes{
            if namespace(r.name)?!=d.owner{return Err(Error::Namespace)}
            if !names.insert(r.name.to_owned()){return Err(Error::DuplicateRecipe)}
            let output_raw=resolve(pack,r.output,r.output_count,d.owner,deps,true)?;
            let(mut atoms,kind,len)=match r.input{
                AlternativeInput::Shapeless(input)=>{
                    if !(1..=9).contains(&input.len()){return Err(Error::Limit)}
                    let mut atoms=[Atom::default();9];
                    for(i,&item)in input.iter().enumerate(){atoms[i]=resolve_atom(pack,d.owner,deps,&tags,item)?;}
                    atoms[..input.len()].sort_unstable(); // exact shapeless declaration order irrelevant
                    // Entire cartesian product must be valid: a duplicate
                    // raw item in any assignment violates NRECIPE1 unique
                    // shapeless token policy. Refuse, never merge/filter.
                    for i in 0..input.len(){for j in 0..i{if atoms[i].members(&tags).iter().any(|x|atoms[j].members(&tags).binary_search(x).is_ok()){return Err(Error::Ambiguous)}}}
                    (atoms,0,input.len()as u8)
                }
                AlternativeInput::Grid{width,cells}=>{
                    if !matches!(width,2|3)||cells.len()!=usize::from(width).pow(2){return Err(Error::Malformed)}
                    let mut atoms=[Atom::default();9];for(i,c)in cells.iter().enumerate(){if let Some(c)=c{atoms[i]=resolve_atom(pack,d.owner,deps,&tags,*c)?}}
                    if atoms.iter().all(|a|a.is_empty()){return Err(Error::Count)}(atoms,width,cells.len()as u8)
                }
            };
            // Canonical zero padding.
            atoms[len as usize..].fill(Atom::default());
            let rule=AltRule{name:r.name.to_owned(),kind,len,atoms,output_raw,output_count:r.output_count};
            let product=rule.combinations(&tags)?;
            total=total.checked_add(product).filter(|&n|n<=MAX_RECIPES).ok_or(Error::Limit)?;
            rules.push(rule);
        }
    }
    rules.sort_unstable_by(|a,b|a.name.cmp(&b.name));
    // Count budget verified for all rules BEFORE materializing any variant.
    // Merge rows only within each exact owner, preserving old overlay rows.
    let mut grouped:BTreeMap<String,Vec<String>>=BTreeMap::new();
    for text in exact_overlays{let mut lines=text.lines();let h=fields(lines.next().ok_or(Error::Header)?)?;grouped.insert(h[1].to_owned(),lines.map(str::to_owned).collect());}
    let mut map=Vec::with_capacity(total-exact.len());
    for(i,r)in rules.iter().enumerate(){
        let owner=namespace(&r.name)?;let rows=grouped.entry(owner.to_owned()).or_default();
        let product=r.combinations(&tags)?;
        for(j,k)in r.variants(&tags,product)?.iter().enumerate(){
            let n=format!("{}/__alt_v1_{j:04}",r.name);namespace(&n)?;
            if !names.insert(n.clone()){return Err(Error::DuplicateRecipe)}
            rows.push(rule_row(pack,&n,k,r)?);map.push((n,i as u16));
        }
    }
    if grouped.len()>MAX_DOCS{return Err(Error::Limit)}
    let mut documents=Vec::with_capacity(grouped.len());
    for(owner,mut rows)in grouped{
        if rows.is_empty()||1+rows.len()>MAX_LINES{return Err(Error::Limit)}rows.sort_unstable();
        let header=format!("NRECIPE1\t{owner}\t{}",fingerprint_hex(pack.fingerprint()));
        let bytes=header.len()+rows.iter().map(|s|1+s.len()).sum::<usize>();if bytes>MAX_DOC_BYTES{return Err(Error::Limit)}
        let mut doc=String::with_capacity(bytes);doc.push_str(&header);for r in rows{doc.push('\n');doc.push_str(&r)}documents.push(doc);
    }
    // Actual authority rejects repeated exact keys (even same output),
    // shaped↔shapeless ambiguity and all dependency graph cycles.
    let refs:Vec<_>=documents.iter().map(String::as_str).collect();
    let expanded=register(pack,&refs,policy)?;assert_eq!(expanded.len(),total);
    let fingerprint=expanded.fingerprint();
    // Separate logical identity binds all declared tag names/members, exact
    // rule references and the expanded variant→logical map. Reordering
    // declarations, member order or shapeless atom order is nonsemantic.
    let mut h=hash::Sha256::new();h.update(b"OpenCore-native-alt-logical-v1\0");h.update(&fingerprint);
    h.update(&(tags.len()as u32).to_le_bytes());for t in &tags{frame_name(&mut h,&t.name);h.update(&(t.members.len()as u16).to_le_bytes());for &id in &t.members{h.update(&id.to_le_bytes())}}
    h.update(&(rules.len()as u32).to_le_bytes());for r in &rules{frame_name(&mut h,&r.name);h.update(&[r.kind,r.len,r.output_count]);h.update(&r.output_raw.to_le_bytes());for a in r.atoms(){h.update(&[a.kind,a.count]);h.update(&a.value.to_le_bytes())}}
    map.sort_unstable_by(|a,b|a.0.cmp(&b.0));h.update(&(map.len()as u32).to_le_bytes());for(n,i)in &map{frame_name(&mut h,n);frame_name(&mut h,&rules[*i as usize].name)}
    let logical_fingerprint=h.finish();
    let logical_names=rules.iter().map(|r|r.name.clone()).collect();
    let mut mapping=vec![NOT_ALT;total];for(n,i)in map{let p=expanded.recipes.binary_search_by(|r|r.name.cmp(&n)).expect("compiled actual variant");assert_eq!(mapping[p],NOT_ALT);mapping[p]=i;}
    let build_index=match policy{IndexPolicy::Indexed=>true,IndexPolicy::ScanOnly=>false,IndexPolicy::Adaptive=>exact.len()+rules.len()>=ADAPTIVE_INDEX_MIN};
    let anchors=if build_index{let mut entries=Vec::new();
        for(i,r)in rules.iter().enumerate(){
            let (pos,atom)=r.atoms().iter().enumerate().filter(|(_,a)|!a.is_empty()).min_by_key(|(pos,a)|(a.members(&tags).len(),*pos)).expect("nonempty rule");
            let slot=if r.kind==0{0}else{pos as u8};for &id in atom.members(&tags){entries.push(Anchor{word:code(id,u16::from(atom.count)),kind:r.kind,slot,rule:i as u16})}
        }
        // At most per-rule product, hence bounded by checked total variants.
        assert!(entries.len()<=total-exact.len());entries.sort_unstable_by_key(|a|(a.key(),a.rule));entries.shrink_to_fit();Some(entries)
    }else{exact.index=None;exact.memory.index_capacity_bytes=0;None};
    Ok(AlternativeCompilation{expanded:ExpandedAlternatives{registry:expanded,names:logical_names,mapping,logical_fingerprint},compact:CompactAlternatives{exact,tags,rules,anchors,fingerprint,logical_fingerprint,expanded_count:total},documents})
}
pub fn compile_expanded_alternatives<'a>(pack:&'a Pack,exact:&[&str],docs:&[AlternativeDocument<'_>],policy:IndexPolicy)->R<ExpandedAlternatives<'a>>{
    let AlternativeCompilation{expanded,compact,documents}=compile_alternatives(pack,exact,docs,policy)?;drop(compact);drop(documents);Ok(expanded)
}
pub fn compile_compact_alternatives<'a>(pack:&'a Pack,exact:&[&str],docs:&[AlternativeDocument<'_>],policy:IndexPolicy)->R<CompactAlternatives<'a>>{
    let AlternativeCompilation{expanded,compact,documents}=compile_alternatives(pack,exact,docs,policy)?;drop(expanded);drop(documents);Ok(compact)
}
