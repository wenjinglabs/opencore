// Tests only, appended to a copy of the candidate module to access private helper.
#[cfg(test)]
mod qa_internal {
 #[test]
 fn scratch_boundary_many_distinct_ids(){
   use super::palette_ids;
   for size in [65_534usize,65_535,65_536,65_537]{
      let values:Vec<_>=(0..size).map(|i|((i*311+23)%65_536) as u32).collect();
      let (p,idx)=palette_ids(&values);
      let mut map=std::collections::HashMap::new();let mut expected=Vec::new();
      for (i,&x) in values.iter().enumerate(){
          let id=map.entry(x).or_insert_with(||{expected.push(x);expected.len()-1});
          assert_eq!(idx[i] as usize,*id);assert_eq!(p[*id],x);
      }
      assert_eq!(p,expected);
   }
 }
}
