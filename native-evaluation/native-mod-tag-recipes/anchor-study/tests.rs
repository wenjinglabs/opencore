use super::*;
fn stack(p:&Pack,n:&str,count:u8)->Stack{Stack{item:p.item_by_name(n).unwrap(),count}}
fn exact(n:&str,count:u8)->AlternativeIngredient<'_>{AlternativeIngredient{choice:IngredientChoice::Item(n),count}}
fn tag(n:&str,count:u8)->AlternativeIngredient<'_>{AlternativeIngredient{choice:IngredientChoice::Tag(n),count}}
#[test]fn actual_overlap_profiles_and_exact_transactions(){
 let p=assemble(&["NMOD1\tm\t1.0.0\nitem\tm:a\t64\tplain\nitem\tm:b\t64\tplain\nitem\tm:c\t64\tplain\nitem\tm:d\t64\tplain\nitem\tm:e\t64\tplain\nitem\tm:anchor\t64\tplain\nitem\tm:out\t64\tplain"]).unwrap();
 let t=[ItemTag{name:"m:t1",members:&["m:a","m:b"]},ItemTag{name:"m:t2",members:&["m:c","m:d"]}];let a=[exact("m:anchor",1),tag("m:t1",2)];let b=[tag("m:t2",2),exact("m:anchor",1)];
 let r=[AlternativeRecipe{name:"m:r1",output:"m:out",output_count:1,input:AlternativeInput::Shapeless(&a)},AlternativeRecipe{name:"m:r2",output:"m:out",output_count:1,input:AlternativeInput::Shapeless(&b)}];
 let d=[AlternativeDocument{owner:"m",pack_fingerprint:p.fingerprint(),tags:&t,recipes:&r}];
 let base=compile_compact_alternatives(&p,&[],&d,IndexPolicy::Indexed).unwrap();let(exp,report)=compile_collision_aware(&p,&[],&d).unwrap();let authority=compile_expanded_alternatives(&p,&[],&d,IndexPolicy::Indexed).unwrap();
 assert_eq!(report,CollisionBuild{original:AnchorProfile{entries:2,buckets:1,largest_bucket:2,squared_bucket_entries:4},selected:AnchorProfile{entries:4,buckets:4,largest_bucket:1,squared_bucket_entries:4},potential_occurrences:6,changed_anchors:2});
 assert_eq!(base.fingerprint(),exp.fingerprint());assert_eq!(base.logical_fingerprint(),exp.logical_fingerprint());assert_eq!(base.fingerprint(),authority.fingerprint());assert_eq!(exp.anchor_profile(),Some(report.selected));assert_eq!(base.anchor_profile(),Some(report.original));
 let mut hits=0;let mut calls=0;
 for n in ["m:a","m:b","m:c","m:d","m:e","m:anchor"]{for j in 1..=4{
   let tokens=[stack(&p,"m:anchor",1),stack(&p,n,j)];let input=Input::Shapeless(&tokens);let expected=if n=="m:anchor"{Err(Error::Ambiguous)}else{let name=if j==2{match n{"m:a"|"m:b"=>Some("m:r1"),"m:c"|"m:d"=>Some("m:r2"),_=>None}}else{None};Ok(name.map(|name|Match{name,output:p.item_by_name("m:out").unwrap(),output_count:1,consumed:3}))};
   let g=[base.match_input(input,MatchPath::Indexed),base.match_input_single_bound(input),exp.match_input(input,MatchPath::Indexed),exp.match_input_single_bound(input),authority.match_input(input,MatchPath::Indexed),exp.match_input(input,MatchPath::Scan)];assert!(g.iter().all(|v|*v==expected));calls+=g.len();hits+=usize::from(matches!(expected,Ok(Some(_))));
   if matches!(expected,Ok(Some(_))){
      for (compact,single)in [(&base,false),(&base,true),(&exp,false),(&exp,true)]{
        let craft=|i:&mut Inventory|if single{compact.craft_single_bound(i,input)}else{compact.craft(i,input,MatchPath::Indexed)};
        let mut i=Inventory::from_slots(&p,&[Some(tokens[0]),Some(tokens[1]),None]).unwrap();let rev=i.revision();assert_eq!(craft(&mut i).unwrap().consumed,3);assert_eq!(i.revision(),rev+1);assert_eq!(i.get_slot(&p,0),Ok(Some(stack(&p,"m:out",1))));
        let mut i=Inventory::from_slots(&p,&[Some(tokens[0])]).unwrap();let old=i.save();let rev=i.revision();assert_eq!(craft(&mut i),Err(Error::Inventory(inventory::Error::Insufficient)));assert_eq!(i.save(),old);assert_eq!(i.revision(),rev);
      }
   }
 }}
 assert_eq!(hits,4);assert_eq!(calls,144);
 // Shared singleton anchor retained in base index, absent input error
 // propagation and index unavailable behavior unchanged.
 let noidx=compile_compact_alternatives(&p,&[],&d,IndexPolicy::ScanOnly).unwrap();let q=Input::Shapeless(&[stack(&p,"m:a",1)]);assert_eq!(noidx.match_input_single_bound(q),Err(Error::IndexUnavailable));
 let other=assemble(&["NMOD1\tn\t1.0.0\nitem\tn:a\t64\tplain"]).unwrap();let foreign=[stack(&other,"n:a",1)];assert_eq!(exp.match_input_single_bound(Input::Shapeless(&foreign)),Err(Error::PackMismatch));
}
#[test]fn empty_exact_and_repeated_geometry_no_identity_change(){
 let p=assemble(&["NMOD1\tm\t1.0.0\nitem\tm:a\t64\tplain\nitem\tm:b\t64\tplain\nitem\tm:o\t64\tplain"]).unwrap();
 let(a,r)=compile_collision_aware(&p,&[],&[]).unwrap();assert_eq!(r,CollisionBuild::default());let q=Input::Shapeless(&[stack(&p,"m:a",1)]);assert_eq!(a.match_input_single_bound(q),Ok(None));
 let t=[ItemTag{name:"m:t",members:&["m:a","m:b"]}];let cells=[Some(tag("m:t",1)),None,None,Some(tag("m:t",2))];let r=[AlternativeRecipe{name:"m:r",output:"m:o",output_count:1,input:AlternativeInput::Grid{width:2,cells:&cells}}];let d=[AlternativeDocument{owner:"m",pack_fingerprint:p.fingerprint(),tags:&t,recipes:&r}];
 let(base,proof)=compile_collision_aware(&p,&[],&d).unwrap();assert_eq!(proof.potential_occurrences,4);assert_eq!(proof.changed_anchors,0);
 for left in ["m:a","m:b"]{for right in ["m:a","m:b"]{
   let a=[Some(stack(&p,left,1)),None,None,Some(stack(&p,right,2))];let q=Input::Grid{width:2,cells:&a};assert_eq!(base.match_input(q,MatchPath::Indexed),base.match_input_single_bound(q));assert_eq!(base.match_input_single_bound(q).unwrap().unwrap().consumed,3);
 }}
}
#[test]fn input_and_authority_reject_before_reindex(){
 let p=assemble(&["NMOD1\tm\t1.0.0\nitem\tm:a\t64\tplain\nitem\tm:b\t64\tplain\nitem\tm:o\t64\tplain"]).unwrap();
 let t=[ItemTag{name:"m:t",members:&["m:a","m:b"]}];let cells=[tag("m:t",1),exact("m:a",1)];
 let r=[AlternativeRecipe{name:"m:r",output:"m:o",output_count:1,input:AlternativeInput::Shapeless(&cells)}];let d=[AlternativeDocument{owner:"m",pack_fingerprint:p.fingerprint(),tags:&t,recipes:&r}];
 assert_eq!(compile_collision_aware(&p,&[],&d).err(),Some(Error::Ambiguous));
}
