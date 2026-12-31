// SPDX-License-Identifier: Apache-2.0
// Included only in generated, byte-pinned mesh3. Exact same private view,
// registry and indexed neighbor checks; only output representation differs.
#[repr(transparent)]#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Packed(pub [u8;4]);
impl Palette{
    pub fn exact_colors(&self)->&[[[f32;3];6];8]{&self.colors}
}
const fn corner_word(f:usize)->u32{
    let order=[0,1,2,0,2,3];let mut w=0;let mut j=0;
    while j<6{let p=FACES[f].corners[order[j]];w|=((p[0]as u32)|((p[1]as u32)<<1)|((p[2]as u32)<<2))<<(3*j);j+=1;}w
}
pub const CORNER_WORDS:[u32;6]=[corner_word(0),corner_word(1),corner_word(2),corner_word(3),corner_word(4),corner_word(5)];
// Same vertex budget; each face emits either six packed vertices or one face
// instance. Never split a face; existing retained capacity must fit the cap.
fn reserve_packed<const FACE:bool>(out:&mut Vec<Packed>,limit:usize)->R<()>{
 let step=if FACE{1}else{6};let needed=out.len().checked_add(step).ok_or(Error::Limit)?;
 if needed>limit{return Err(Error::Limit)}if needed<=out.capacity(){return Ok(())}
 let target=out.capacity().max(4).saturating_mul(2).max(needed).min(limit);
 out.try_reserve_exact(target-out.len()).map_err(|_|Error::Allocation)?;
 if out.capacity()>limit{*out=Vec::new();return Err(Error::Limit)}Ok(())
}
pub fn build_packed<const FACE:bool>(o:&PayloadOwner<'_>,p:&Palette,expected:&Signature,out:&mut Vec<Packed>,vertex_limit:usize)->R<Stats>{
 out.clear();if vertex_limit>MAX_SECTION_VERTICES{return Err(Error::Limit)}
 let limit=if FACE{vertex_limit/6}else{vertex_limit};if out.capacity()>limit{return Err(Error::Limit)}
 if expected.policy!=p.fingerprint(){return Err(Error::Policy)}
 let v=views(o,p,expected.center.key)?;if v.signature!=*expected{return Err(Error::Stale)}
 let c=v.center.cells;let ns=&v.neighbors;
 let result=(||{
  let mut st=Stats::default();
  for y in 0..16{for z in 0..16{for x in 0..16{
   let i=y*256+z*16+x;let id=p.classify(c[i]);if id==0{continue}if id==UNSUP{st.unsupported_cells+=1;continue}
   if !(1..=7).contains(&id){return Err(Error::Invariant)}
   for(f,&word)in CORNER_WORDS.iter().enumerate(){
    match raw_indexed(c,ns,i,x,y,z,f).map_or(MISSING,|raw|p.classify(raw)){0=>{},1..=7=>continue,UNSUP|MISSING=>{st.deferred_faces+=1;continue},_=>return Err(Error::Invariant)}
    reserve_packed::<FACE>(out,limit)?;let color=id*6+f as u8;
    if FACE{out.push(Packed([x as u8,y as u8,z as u8,color]));}else{
     out.extend_from_slice(&std::array::from_fn::<_,6,_>(|j|{let bits=(word>>(j*3))as u8;Packed([x as u8+(bits&1),y as u8+((bits>>1)&1),z as u8+((bits>>2)&1),color])}));
    }st.known_faces+=1;
   }
  }}}
  debug_assert_eq!(out.len(),st.known_faces as usize*if FACE{1}else{6});Ok(st)
 })();if result.is_err(){out.clear()}result
}
/// Oracle helper, not the render path. Reject arbitrary bad bytes rather than
/// coercing to known air or relying on shader array bounds. One record expands
/// deterministically to exactly 1 or 6 ordered full f32 vertices.
pub fn expand<const FACE:bool>(p:&Palette,r:Packed)->R<([Vertex;6],usize)>{
 let [x,y,z,c]=r.0;let max=if FACE{15}else{16};if x>max||y>max||z>max||!(6..48).contains(&c){return Err(Error::Invariant)}
 let id=c as usize/6;let f=c as usize%6;let n=if FACE{6}else{1};let color=p.colors[id][f];
 let values=std::array::from_fn(|j|{let v=if FACE{(CORNER_WORDS[f]>>(3*j))as u8}else{0};Vertex{position:[(x+(v&1))as f32,(y+((v>>1)&1))as f32,(z+((v>>2)&1))as f32],color}});
 Ok((values,n))
}
