// Optional cold derived-index experiment over the exact original compiler.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct AnchorProfile{pub entries:usize,pub buckets:usize,pub largest_bucket:usize,pub squared_bucket_entries:usize}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct CollisionBuild{pub original:AnchorProfile,pub selected:AnchorProfile,pub potential_occurrences:usize,pub changed_anchors:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]#[repr(C)]struct PotentialKey{kind:u8,slot:u8,reserved:u16,word:u32}
const _:()=assert!(size_of::<PotentialKey>()==8);
fn potential(r:&AltRule,pos:usize,id:u16)->PotentialKey{PotentialKey{kind:r.kind,slot:if r.kind==0{0}else{pos as u8},reserved:0,word:code(id,r.atoms[pos].count as u16)}}
fn anchor_profile(entries:&[Anchor])->AnchorProfile{
 let mut p=AnchorProfile{entries:entries.len(),..Default::default()};
 let mut i=0;while i<entries.len(){let key=entries[i].key();let mut j=i+1;while j<entries.len()&&entries[j].key()==key{j+=1}let n=j-i;p.buckets+=1;p.largest_bucket=p.largest_bucket.max(n);p.squared_bucket_entries+=n*n;i=j}p
}
#[derive(Clone,Copy,Debug)]struct Score{max:usize,sum:usize,n:usize,pos:usize}
impl Score{
 fn cmp(&self,b:&Self)->std::cmp::Ordering{
    self.max.cmp(&b.max).then_with(||(self.sum*b.n).cmp(&(b.sum*self.n))).then(self.n.cmp(&b.n)).then(self.pos.cmp(&b.pos))
 }
}
impl CompactAlternatives<'_>{
 pub fn anchor_profile(&self)->Option<AnchorProfile>{self.anchors.as_ref().map(|a|anchor_profile(a))}
 fn rebuild_collision_index(&mut self)->R<CollisionBuild>{
    let original=self.anchors.as_ref().ok_or(Error::IndexUnavailable)?;let original_profile=anchor_profile(original);
    let variants=self.expanded_count.checked_sub(self.exact.len()).ok_or(Error::Limit)?;
    // One position has |S| possible member keys; each nonempty rule
    // product dominates |S|. There are max9 positions, so potential
    // incidence ≤9×validated expanded variants ≤9216.
    let potential_cap=variants.checked_mul(MAX_TOKENS).filter(|&n|n<=MAX_RECIPES*MAX_TOKENS).ok_or(Error::Limit)?;
    let mut count=0usize;for r in &self.rules{for a in r.atoms(){count=count.checked_add(a.members(&self.tags).len()).filter(|&n|n<=potential_cap).ok_or(Error::Limit)?;}}
    let mut incidence=Vec::new();incidence.try_reserve_exact(count).map_err(|_|Error::Limit)?;
    if incidence.capacity()!=count{return Err(Error::Limit)}
    for r in &self.rules{for(pos,a)in r.atoms().iter().enumerate(){for &m in a.members(&self.tags){incidence.push(potential(r,pos,m));}}}
    incidence.sort_unstable();
    let mut positions=Vec::new();positions.try_reserve_exact(self.rules.len()).map_err(|_|Error::Limit)?;
    if positions.capacity()!=self.rules.len(){return Err(Error::Limit)}
    let(mut needed,mut changed)=(0usize,0usize);
    for r in &self.rules{
        let mut best=None;
        let base=r.atoms().iter().enumerate().filter(|(_,a)|!a.is_empty()).min_by_key(|(pos,a)|(a.members(&self.tags).len(),*pos)).ok_or(Error::Count)?.0;
        for(pos,a)in r.atoms().iter().enumerate(){
            let members=a.members(&self.tags);if members.is_empty(){continue}
            let mut score=Score{max:0,sum:0,n:members.len(),pos};
            for &m in members{
                let key=potential(r,pos,m);let lo=incidence.partition_point(|k|*k<key);let hi=incidence.partition_point(|k|*k<=key);let frequency=hi-lo;
                // Incidence counts each possible atom key once per rule:
                // shape slot in key and disjoint same-rule shapeless members.
                // This is an upper bound on selected anchor collisions,
                // not a runtime frequency or real workload probability.
                if frequency==0||frequency>self.rules.len(){return Err(Error::Ambiguous)}
                score.max=score.max.max(frequency);score.sum+=frequency;
            }
            if best.as_ref().is_none_or(|s|score.cmp(s).is_lt()){best=Some(score)}
        }
        let b=best.ok_or(Error::Count)?;needed=needed.checked_add(b.n).filter(|&n|n<=variants).ok_or(Error::Limit)?;changed+=usize::from(b.pos!=base);positions.push(b.pos as u8);
    }
    let mut next=Vec::new();next.try_reserve_exact(needed).map_err(|_|Error::Limit)?;
    if next.capacity()!=needed{return Err(Error::Limit)}
    for(i,(&pos,r))in positions.iter().zip(&self.rules).enumerate(){for &m in r.atoms[pos as usize].members(&self.tags){let k=potential(r,pos as usize,m);next.push(Anchor{word:k.word,kind:k.kind,slot:k.slot,rule:i as u16});}}
    next.sort_unstable_by_key(|a|(a.key(),a.rule));
    if next.len()!=needed||next.windows(2).any(|w|w[0]==w[1]){return Err(Error::Ambiguous)}
    let selected=anchor_profile(&next);
    // No fallible work after replacement; if any preflight fails, old
    // authority, rules, old index and receipts remain unchanged.
    self.anchors=Some(next);
    Ok(CollisionBuild{original:original_profile,selected,potential_occurrences:count,changed_anchors:changed})
 }
 fn find_single_bound(&self,q:&Query)->R<Option<AltChoice<'_>>>{
    let mut found=self.exact.find(q,MatchPath::Indexed)?.map(|r|AltChoice{name:&r.name,output_raw:r.output_raw,output_count:r.output_count});
    let entries=self.anchors.as_ref().ok_or(Error::IndexUnavailable)?;
    // Existing key order and exact match preserved. One lower bound and
    // contiguous equal-key iteration instead of two partition points.
    let mut visit=|key:(u8,u8,u32)|->R<()>{
        let start=entries.partition_point(|a|a.key()<key);
        for a in &entries[start..]{
            if a.key()!=key{break}
            let r=&self.rules[a.rule as usize];if r.matches(q,&self.tags){if found.is_some(){return Err(Error::Ambiguous)}found=Some(AltChoice{name:&r.name,output_raw:r.output_raw,output_count:r.output_count});}
        }Ok(())
    };
    for &word in &q.bag.words[..q.bag.len()]{visit((0,0,word))?}
    if let Some(s)=q.shape{for(i,&word)in s.words[..s.len()].iter().enumerate(){if word!=0{visit((s.kind,i as u8,word))?}}}
    Ok(found)
 }
 pub fn match_input_single_bound(&self,input:Input<'_>)->R<Option<Match<'_>>>{
    let pack=self.exact.pack;let q=query(pack,input)?;let Some(m)=self.find_single_bound(&q)?else{return Ok(None)};
    Ok(Some(Match{name:m.name,output:pack.bind_item_raw(m.output_raw,pack.fingerprint())?,output_count:m.output_count,consumed:q.bag.consumed()}))
 }
 pub fn craft_single_bound(&self,inv:&mut Inventory,input:Input<'_>)->R<CraftResult>{
    let pack=self.exact.pack;if inv.fingerprint()!=pack.fingerprint(){return Err(Error::PackMismatch)}let q=query(pack,input)?;let m=self.find_single_bound(&q)?.ok_or(Error::NoRecipe)?;
    Ok(inv.apply_registry_recipe(pack,&q.bag,m.output_raw,m.output_count)?)
 }
}
/// Cold optional constructor: full actual compiler first and original
/// min-cardinality anchor index retained until all replacement allocation
/// and validity gates pass. Fingerprints and recipe declaration unchanged.
pub fn compile_collision_aware<'a>(pack:&'a Pack,exact:&[&str],docs:&[AlternativeDocument<'_>])->R<(CompactAlternatives<'a>,CollisionBuild)>{
    let mut compact=compile_compact_alternatives(pack,exact,docs,IndexPolicy::Indexed)?;
    let report=compact.rebuild_collision_index()?;Ok((compact,report))
}
