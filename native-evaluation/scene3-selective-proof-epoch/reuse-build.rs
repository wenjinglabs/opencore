// SPDX-License-Identifier: Apache-2.0
// Reuse *only* exact currently validated center and all six adjacent
// committed stamps/presence, including material policy and full metadata.
// The proof is immutable/complete; no row, vertex or GL handle published
// until the original full checked traversal succeeds.
   let old=previous.and_then(|p|{
    if p.key.frame==key.frame{
     p.rows[i].as_ref().filter(|r|r.key==k)
    }else{
     p.rows.iter().flatten().find(|r|r.key==k)
    }
   }).filter(|r|r.sig==sig);
   let bytes=if let Some(row)=old{
    if row.bytes%(6*24)!=0||row.bytes>self.budget.vertex_limit*24{return Err(RenderError::Mesh)}
    row.bytes
   }else{
    let st=mesh3::build(o,&self.palette,&sig,&mut scratch,self.budget.vertex_limit,Path::Indexed).map_err(|_|RenderError::Mesh)?;
    if scratch.len()!=st.known_faces as usize*6{return Err(RenderError::Mesh)}
    scratch.len().checked_mul(24).ok_or(RenderError::Overflow)?
   };
