// SPDX-License-Identifier: Apache-2.0
// Original generator-specific only. Generic Delta::materialize remains the
// checked materializer for arbitrary caller-supplied generators.
#[inline]fn valid_original_key(k:delta::Key)->bool{
 (-1_875_000..=1_875_000).contains(&k.x)&&(-64..=63).contains(&k.y)&&(-1_875_000..=1_875_000).contains(&k.z)&&(k.cell as usize)<HOT_CELLS
}
#[inline]fn raw_at(seed:i32,k:delta::Key)->u8{
 let i=k.cell as usize;
 crate::original::terrain_material(seed as u32,k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32)
}
pub fn base(id:Identity,k:delta::Key)->u8{
 if id.generator!=GENERATOR_FINGERPRINT||!valid_original_key(k){return 255}
 raw_at(id.seed,k)
}
#[inline]fn fill_gap(seed:i32,k:Key,ids:&[u16;8],start:usize,out:&mut[u16]){
 for(i,v)in out.iter_mut().enumerate(){
  let j=start+i;
  *v=ids[raw_at(seed,delta::Key{x:k.x,y:k.y,z:k.z,cell:j as u16})as usize];
 }
}
pub fn materialized(d:&delta::Delta,k:Key,ids:&[u16;8],out:&mut[u16;HOT_CELLS])->Result<(),delta::Error>{
 // Match generic materializer Bounds before Base, even for a noncanonical
 // caller-authored Delta identity. The checked signed section guarantees
 // every 0..4095 cell valid and all world coordinate arithmetic fits i32.
 let first=delta::Key{x:k.x,y:k.y,z:k.z,cell:0};
 if !valid_original_key(first){return Err(delta::Error::Bounds)}
 let id=d.identity();if id.generator!=GENERATOR_FINGERPRINT{return Err(delta::Error::Base)}
 // Exact original terrain_material is pure and returns 0..7 for all
 // checked coordinates. Delta entries are private sorted/checked; repeat
 // exact authored-base checks over the relevant range BEFORE any write.
 let entries=d.entries();let begin=entries.partition_point(|e|e.key<first);
 let n=entries[begin..].iter().take_while(|e|(e.key.x,e.key.y,e.key.z)==(k.x,k.y,k.z)).count();
 let edits=&entries[begin..begin+n];let mut last=None;
 for &e in edits{
  if base(id,e.key)!=e.base{return Err(delta::Error::Base)}
  if e.value>7{return Err(delta::Error::State)}
  let i=usize::from(e.key.cell);
  if i>=HOT_CELLS{return Err(delta::Error::Bounds)}
  if last.is_some_and(|v|v>=i){return Err(delta::Error::Order)}
  last=Some(i);
 }
 // All fallible checks complete. No [u8;4096] intermediate or second
 // full mapping pass. Fill only nonedited contiguous gaps, using the SAME
 // raw generator helper; edited cells' base already generated exactly once
 // in preflight, so no second terrain calculation. All slices/indexes are
 // proven by above validated strictly ascending 0..4095 edit indices.
 let mut cursor=0;
 for &e in edits{
  let i=usize::from(e.key.cell);
  fill_gap(id.seed,k,ids,cursor,&mut out[cursor..i]);
  out[i]=ids[e.value as usize];cursor=i+1;
 }
 fill_gap(id.seed,k,ids,cursor,&mut out[cursor..]);
 Ok(())
}
