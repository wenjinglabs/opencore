use super::*;
fn pack()->Pack{assemble(&[
 "NMOD1\tsource\t1.0.0\nitem\tsource:remote\t64\tplain",
 "NMOD1\tdep\t1.0.0\ndepends\tsource\t1.0.0\nitem\tdep:grain\t16\tplain",
 "NMOD1\tm\t1.0.0\ndepends\tdep\t1.0.0\nitem\tm:a\t64\tplain\nitem\tm:b\t64\tplain\nitem\tm:c\t64\tplain\nitem\tm:d\t16\tplain\nitem\tm:f\t64\tplain\nitem\tm:o\t16\tplain\nitem\tm:p\t64\tplain\nitem\tm:q\t64\tplain\nitem\tm:tiny\t1\tplain"
]).unwrap()}
fn item(n:&str,count:u8)->AlternativeIngredient<'_>{AlternativeIngredient{choice:IngredientChoice::Item(n),count}}
fn tag(n:&str,count:u8)->AlternativeIngredient<'_>{AlternativeIngredient{choice:IngredientChoice::Tag(n),count}}
fn stack(p:&Pack,n:&str,count:u8)->Stack{Stack{item:p.item_by_name(n).unwrap(),count}}
fn doc<'a>(p:&Pack,tags:&'a[ItemTag<'a>],recipes:&'a[AlternativeRecipe<'a>])->AlternativeDocument<'a>{AlternativeDocument{owner:"m",pack_fingerprint:p.fingerprint(),tags,recipes}}
fn bag<'a>(name:&'a str,input:&'a[AlternativeIngredient<'a>],output:&'a str)->AlternativeRecipe<'a>{AlternativeRecipe{name,output,output_count:1,input:AlternativeInput::Shapeless(input)}}
fn shape<'a>(name:&'a str,width:u8,cells:&'a[Option<AlternativeIngredient<'a>>],output:&'a str)->AlternativeRecipe<'a>{AlternativeRecipe{name,output,output_count:1,input:AlternativeInput::Grid{width,cells}}}
#[test]fn exact_independent_tag_geometry_bag_and_actual_authority(){
 let p=pack();let tags=[ItemTag{name:"m:first",members:&["m:b","m:a"]},ItemTag{name:"m:second",members:&["dep:grain","m:d"]}];
 let in1=[tag("m:first",2),tag("m:second",1)];let cells=[Some(tag("m:first",1)),None,Some(tag("m:first",1)),Some(item("m:c",2))];
 let rr=[bag("m:r",&in1,"m:o"),shape("m:s",2,&cells,"m:p")];
 let x=compile_alternatives(&p,&[],&[doc(&p,&tags,&rr)],IndexPolicy::Indexed).unwrap();assert_eq!(x.expanded.len(),8);assert_eq!(x.compact.len(),2);assert_eq!(x.compact.expanded_count(),8);assert_eq!(x.expanded.fingerprint(),x.compact.fingerprint());assert_eq!(x.expanded.logical_fingerprint(),x.compact.logical_fingerprint());
 let docs:Vec<_>=x.documents.iter().map(String::as_str).collect();assert_eq!(register(&p,&docs,IndexPolicy::Indexed).unwrap().fingerprint(),x.compact.fingerprint());
 let names=["m:a","m:b","m:c","m:d","dep:grain","m:f"];
 let mut checked=0;
 for a in names{for b in names{for ac in 1..=2{for bc in 1..=2{
   let tokens=[stack(&p,a,ac),stack(&p,b,bc)];let input=Input::Shapeless(&tokens);
   let result=[x.expanded.match_input(input,MatchPath::Scan),x.expanded.match_input(input,MatchPath::Indexed),x.compact.match_input(input,MatchPath::Scan),x.compact.match_input(input,MatchPath::Indexed)];
   if a==b{assert!(result.iter().all(|r|*r==Err(Error::Ambiguous)))}else{
    let f=|n:&str,c:u8|(n=="m:a"||n=="m:b")&&c==2;let s=|n:&str,c:u8|(n=="m:d"||n=="dep:grain")&&c==1;
    let expected=((f(a,ac)&&s(b,bc))||(f(b,bc)&&s(a,ac))).then(||Match{name:"m:r",output:p.item_by_name("m:o").unwrap(),output_count:1,consumed:3});
    assert!(result.iter().all(|r|*r==Ok(expected)));
   }
   checked+=1;
 }}}}
 for v in 0..7usize.pow(4){let mut n=v;let mut input=[None;4];let mut chosen=[None;4];for i in 0..4{let z=n%7;n/=7;if z>0{chosen[i]=Some(names[z-1]);input[i]=Some(stack(&p,names[z-1],if i==3{2}else{1}))}}
    let q=Input::Grid{width:2,cells:&input};
    // Shaped exact occupancy/choice; also ordinary shapeless bag may match
    // any exact geometry with aggregate distinct token counts.
    let f=|x:Option<&str>|matches!(x,Some("m:a"|"m:b"));
    let shape=f(chosen[0])&&chosen[1].is_none()&&f(chosen[2])&&chosen[3]==Some("m:c");
    let mut sums=BTreeMap::new();for(i,c)in chosen.iter().enumerate(){if let Some(n)=c{*sums.entry(*n).or_insert(0u8)+=if i==3{2}else{1};}}
    let shapeless=sums.len()==2&&sums.iter().any(|(n,c)|matches!(*n,"m:a"|"m:b")&&*c==2)&&sums.iter().any(|(n,c)|matches!(*n,"m:d"|"dep:grain")&&*c==1);
    let expected=if shape{Some(Match{name:"m:s",output:p.item_by_name("m:p").unwrap(),output_count:1,consumed:4})}else if shapeless{Some(Match{name:"m:r",output:p.item_by_name("m:o").unwrap(),output_count:1,consumed:3})}else{None};
    let got=[x.expanded.match_input(q,MatchPath::Scan),x.expanded.match_input(q,MatchPath::Indexed),x.compact.match_input(q,MatchPath::Scan),x.compact.match_input(q,MatchPath::Indexed)];
    if sums.is_empty(){assert!(got.iter().all(|r|*r==Err(Error::Count)))}else{assert!(got.iter().all(|r|*r==Ok(expected)))}checked+=1;
 }
 assert_eq!(checked,2545);
}
#[test]fn canonical_identity_order_and_logical_distinction(){
 let p=pack();let tags=[ItemTag{name:"m:t",members:&["m:a","m:b"]},ItemTag{name:"m:u",members:&["m:c","m:d"]}];let in1=[tag("m:t",1),tag("m:u",2)];let rr=[bag("m:r",&in1,"m:o")];
 let a=compile_alternatives(&p,&[],&[doc(&p,&tags,&rr)],IndexPolicy::ScanOnly).unwrap();
 let tags2=[ItemTag{name:"m:u",members:&["m:d","m:c"]},ItemTag{name:"m:t",members:&["m:b","m:a"]}];let in2=[tag("m:u",2),tag("m:t",1)];let rr2=[bag("m:r",&in2,"m:o")];let b=compile_alternatives(&p,&[],&[doc(&p,&tags2,&rr2)],IndexPolicy::Indexed).unwrap();
 assert_eq!(a.documents,b.documents);assert_eq!(a.expanded.fingerprint(),b.expanded.fingerprint());assert_eq!(a.compact.logical_fingerprint(),b.compact.logical_fingerprint());
 let tags3=[ItemTag{name:"m:z",members:&["m:a","m:b"]},tags[1]];let in3=[tag("m:z",1),tag("m:u",2)];let rr3=[bag("m:r",&in3,"m:o")];let c=compile_alternatives(&p,&[],&[doc(&p,&tags3,&rr3)],IndexPolicy::Indexed).unwrap();
 assert_eq!(a.expanded.fingerprint(),c.expanded.fingerprint());assert_ne!(a.compact.logical_fingerprint(),c.compact.logical_fingerprint());
 let q=Input::Shapeless(&[stack(&p,"m:a",1),stack(&p,"m:c",2)]);assert_eq!(a.compact.match_input(q,MatchPath::Indexed),Err(Error::IndexUnavailable));assert_eq!(b.compact.match_input(q,MatchPath::Indexed).unwrap().unwrap().name,"m:r");
}
#[test]fn strict_tags_dependencies_limits_and_ambiguity(){
 let p=pack();let base=[ItemTag{name:"m:t",members:&["m:a","m:b"]},ItemTag{name:"m:u",members:&["m:b","m:c"]}];
 let one=[tag("m:t",1)];let rr=[bag("m:r",&one,"m:o")];
 let run=|tags:&[ItemTag<'_>],rr:&[AlternativeRecipe<'_>],exact:&[&str]|compile_alternatives(&p,exact,&[doc(&p,tags,rr)],IndexPolicy::Indexed).err();
 assert!(run(&base,&rr,&[]).is_none());
 let bad=[
  (ItemTag{name:"dep:t",members:&["m:a"]},Error::Namespace),
  (ItemTag{name:"m:t",members:&[]},Error::Limit),
  (ItemTag{name:"m:t",members:&["m:a","m:a"]},Error::Ambiguous),
  (ItemTag{name:"m:t",members:&["m:no"]},Error::UnknownItem),
  (ItemTag{name:"m:t",members:&["source:remote"]},Error::UndeclaredDependency),
  (ItemTag{name:"m:t",members:&["#m:a"]},Error::Name),
  (ItemTag{name:"m:t",members:&["m:a";17]},Error::Limit)
 ];for(t,e)in bad{assert_eq!(run(&[t],&rr,&[]),Some(e));}
 assert_eq!(run(&[base[0],base[0]],&rr,&[]),Some(Error::DuplicateRecipe));
 assert_eq!(run(&base,&[bag("m:r",&[tag("m:t",1),tag("m:u",1)],"m:o")],&[]),Some(Error::Ambiguous));
 assert_eq!(run(&base,&[bag("m:r",&[tag("m:t",1),item("m:a",1)],"m:o")],&[]),Some(Error::Ambiguous));
 assert_eq!(run(&base,&[bag("m:r",&[tag("dep:t",1)],"m:o")],&[]),Some(Error::Namespace));
 assert_eq!(run(&base,&[bag("m:r",&[tag("m:unknown",1)],"m:o")],&[]),Some(Error::UnknownItem));
 let cap=[ItemTag{name:"m:t",members:&["m:a","m:tiny"]}];assert_eq!(run(&cap,&[bag("m:r",&[tag("m:t",2)],"m:o")],&[]),Some(Error::Count));
 assert_eq!(run(&base,&[bag("m:r",&[tag("m:t",0)],"m:o")],&[]),Some(Error::Count));
 assert_eq!(run(&base,&[bag("m:r",&one,"dep:grain")],&[]),Some(Error::Namespace));
 // Overlap across logical recipes and across exact-shaped or bag forms.
 assert_eq!(run(&base,&[rr[0],bag("m:s",&[tag("m:u",1)],"m:p")],&[]),Some(Error::Ambiguous));
 assert_eq!(run(&base,&[rr[0],shape("m:s",2,&[None,None,Some(tag("m:t",1)),None],"m:p")],&[]),Some(Error::Ambiguous));
 let same=fixtures::doc(&p,"m","recipe\tm:exact\tshapeless\tm:p\t1\tm:b=1");
 assert_eq!(run(&base,&rr,&[&same]),Some(Error::Ambiguous));
 let n=fixtures::doc(&p,"m","recipe\tm:r/__alt_v1_0000\tshapeless\tm:p\t1\tm:f=1");
 assert_eq!(run(&base,&rr,&[&n]),Some(Error::DuplicateRecipe));
 let cyc=fixtures::doc(&p,"m","recipe\tm:cycle\tshapeless\tm:a\t1\tm:o=1");
 assert_eq!(run(&base,&rr,&[&cyc]),Some(Error::RecipeCycle));
 assert_eq!(run(&base,&[bag("m:r",&one,"m:b")],&[]),Some(Error::RecipeCycle));
 assert_eq!(run(&base,&[shape("m:s",2,&[Some(tag("m:t",1));3],"m:p")],&[]),Some(Error::Malformed));
 let huge=[Some(tag("m:t",1));9]; // 2^9 valid, 3^9 rejected product preflight.
 let three=[ItemTag{name:"m:t",members:&["m:a","m:b","m:c"]}];assert_eq!(run(&three,&[shape("m:s",3,&huge,"m:p")],&[]),Some(Error::Limit));
 let too_many=vec![base[0];TAG_MAX_SETS+1];assert_eq!(run(&too_many,&rr,&[]),Some(Error::Limit));
 let mut wrong=doc(&p,&base,&rr);wrong.pack_fingerprint[0]^=1;assert_eq!(compile_alternatives(&p,&[],&[wrong],IndexPolicy::Indexed).err(),Some(Error::PackMismatch));
 assert_eq!(compile_alternatives(&p,&[],&[doc(&p,&base,&rr),doc(&p,&base,&rr)],IndexPolicy::Indexed).err(),Some(Error::DuplicateDocument));
}
#[test]fn actual_inventory_transfer_atomic_all_paths(){
 let p=pack();let t=[ItemTag{name:"m:t",members:&["m:a","m:b"]}];let cells=[Some(tag("m:t",2)),None,None,Some(tag("m:t",1))];let rr=[shape("m:r",2,&cells,"m:o")];let x=compile_alternatives(&p,&[],&[doc(&p,&t,&rr)],IndexPolicy::Indexed).unwrap();
 for a in ["m:a","m:b"]{for b in ["m:a","m:b"]{let tokens=[Some(stack(&p,a,2)),None,None,Some(stack(&p,b,1))];
   let q=Input::Grid{width:2,cells:&tokens};for (path,compact)in[(MatchPath::Scan,false),(MatchPath::Indexed,false),(MatchPath::Scan,true),(MatchPath::Indexed,true)]{
    let apply=|i:&mut Inventory|if compact{x.compact.craft(i,q,path)}else{x.expanded.craft(i,q,path)};
    let mut i=Inventory::from_slots(&p,&[Some(stack(&p,a,2)),Some(stack(&p,b,1)),None]).unwrap();let rev=i.revision();assert_eq!(apply(&mut i).unwrap(),CraftResult{output:p.item_by_name("m:o").unwrap(),count:1,consumed:3});assert_eq!(i.revision(),rev+1);assert_eq!(i.get_slot(&p,0),Ok(Some(stack(&p,"m:o",1))));assert_eq!(i.get_slot(&p,1),Ok(None));
    let mut i=Inventory::from_slots(&p,&[Some(stack(&p,a,1))]).unwrap();let old=i.save();let rev=i.revision();assert_eq!(apply(&mut i),Err(Error::Inventory(inventory::Error::Insufficient)));assert_eq!(i.save(),old);assert_eq!(i.revision(),rev);
    let mut i=Inventory::from_slots(&p,&[Some(stack(&p,a,64)),Some(stack(&p,b,64)),Some(stack(&p,"m:o",16))]).unwrap();let old=i.save();let rev=i.revision();assert_eq!(apply(&mut i),Err(Error::Inventory(inventory::Error::NoRoom)));assert_eq!(i.save(),old);assert_eq!(i.revision(),rev);
   }
 }}
}
#[test]fn exact_1024_combined_cap_before_expansion(){
 let p=assemble(&[
   "NMOD1\ta\t1.0.0\nitem\ta:x\t64\tplain\nitem\ta:y\t64\tplain\nitem\ta:z\t64\tplain\nitem\ta:o\t64\tplain",
   "NMOD1\tb\t1.0.0\nitem\tb:x\t64\tplain\nitem\tb:y\t64\tplain\nitem\tb:o\t64\tplain"
 ]).unwrap();
 let ta=[ItemTag{name:"a:t",members:&["a:x","a:y"]}];let tb=[ItemTag{name:"b:t",members:&["b:x","b:y"]}];
 let ca=[Some(tag("a:t",1));9];let cb=[Some(tag("b:t",1));9];let ra=[shape("a:r",3,&ca,"a:o")];let rb=[shape("b:r",3,&cb,"b:o")];
 let docs=[AlternativeDocument{owner:"a",pack_fingerprint:p.fingerprint(),tags:&ta,recipes:&ra},AlternativeDocument{owner:"b",pack_fingerprint:p.fingerprint(),tags:&tb,recipes:&rb}];
 let x=compile_alternatives(&p,&[],&docs,IndexPolicy::Indexed).unwrap();assert_eq!(x.expanded.len(),1024);assert_eq!(x.compact.expanded_count(),1024);
 for owner in ["a","b"]{for mask in 0..512{let a=format!("{owner}:x");let b=format!("{owner}:y");let input=std::array::from_fn::<_,9,_>(|i|Some(stack(&p,if mask&(1usize<<i)==0{&a}else{&b},1)));let q=Input::Grid{width:3,cells:&input};let expected=Some(Match{name:if owner=="a"{"a:r"}else{"b:r"},output:p.item_by_name(&format!("{owner}:o")).unwrap(),output_count:1,consumed:9});assert_eq!(x.expanded.match_input(q,MatchPath::Indexed),Ok(expected));assert_eq!(x.compact.match_input(q,MatchPath::Indexed),Ok(expected));}}
 let exact=fixtures::doc(&p,"a","recipe\ta:extra\tshapeless\ta:o\t1\ta:z=1");assert_eq!(compile_alternatives(&p,&[&exact],&docs,IndexPolicy::Indexed).err(),Some(Error::Limit));
}
