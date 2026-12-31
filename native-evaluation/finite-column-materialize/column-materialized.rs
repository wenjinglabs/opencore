// SPDX-License-Identifier: Apache-2.0
// Original generator specialization. Generic Delta remains untouched.
pub fn materialized(d:&delta::Delta,k:Key,ids:&[u16;8],out:&mut[u16;HOT_CELLS])->Result<(),delta::Error>{
 // Exact generic Bounds before Base; all coordinates/lane values bounded.
 if !(-1_875_000..=1_875_000).contains(&k.x)||!(-64..=63).contains(&k.y)||!(-1_875_000..=1_875_000).contains(&k.z){return Err(delta::Error::Bounds)}
 let id=d.identity();if id.generator!=GENERATOR_FINGERPRINT{return Err(delta::Error::Base)}
 // Shared scalar column law, one calculation per local x/z, fixed 1024B
 // scoped stack only (four u8/bool fields), no heap or retained backing.
 let columns:[crate::original::TerrainColumn;256]=std::array::from_fn(|i|crate::original::terrain_column(id.seed as u32,k.x*16+(i%16)as i32,k.z*16+(i/16)as i32));
 let base_y=k.y.rem_euclid(2)*16;
 let first=delta::Key{x:k.x,y:k.y,z:k.z,cell:0};
 let entries=d.entries();let at=entries.partition_point(|e|e.key<first);
 let n=entries[at..].iter().take_while(|e|(e.key.x,e.key.y,e.key.z)==(k.x,k.y,k.z)).count();
 let edits=&entries[at..at+n];let mut last=None;
 // Exact relevant authored base, no writes before all checks.
 for &e in edits{
  let i=usize::from(e.key.cell);if i>=HOT_CELLS{return Err(delta::Error::Bounds)}
  if columns[i%256].material(base_y+(i/256)as i32)!=e.base{return Err(delta::Error::Base)}
  if e.value>7{return Err(delta::Error::State)}
  if last.is_some_and(|v|v>=i){return Err(delta::Error::Order)}
  last=Some(i);
 }
 // Original generator height >=12 and <=16, protrusions only above
 // height up to +4. Thus ly<10 always material3, ly>20 always air0.
 // These are exact pinned formula facts, not a quality approximation.
 for (y,plane) in out.chunks_exact_mut(256).enumerate(){
  let ly=base_y+y as i32;
  if ly<10{plane.fill(ids[3]);}
  else if ly>20{plane.fill(ids[0]);}
  else{for (v,c) in plane.iter_mut().zip(columns.iter()){*v=ids[c.material(ly)as usize];}}
 }
 for &e in edits{out[e.key.cell as usize]=ids[e.value as usize];}
 Ok(())
}
