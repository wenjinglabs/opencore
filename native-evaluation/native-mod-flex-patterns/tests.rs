use super::*;
use fixtures::{representative_pack,doc,stack};
const OWNER:&str="native_demo";const ROD:&str="native_demo:rod";const GRAIN:&str="garden:grain";const PANEL:&str="native_demo:panel";const FRAME:&str="native_demo:frame";
fn ing(name:&str,count:u8)->Ingredient<'_>{Ingredient{name,count}}
fn recipe<'a>(name:&'a str,cells:&'a[Option<Ingredient<'a>>],w:u8,h:u8,grids:u8,reflect:bool,trim:bool)->FlexibleRecipe<'a>{FlexibleRecipe{name,output:ing(PANEL,2),width:w,height:h,cells,grids,trim,reflect}}
fn docs<'a>(p:&Pack,rs:&'a[FlexibleRecipe<'a>])->[FlexibleDocument<'a>;1]{[FlexibleDocument{owner:OWNER,pack_fingerprint:p.fingerprint(),recipes:rs}]}
#[test]fn exhaustive_two_and_three_grid_exact_oracle(){
 let p=representative_pack();let r=[Some(ing(ROD,1)),Some(ing(GRAIN,2))];let recipes=[recipe("native_demo:flex",&r,2,1,3,true,false)];let flex=compile_flexible(&p,&[],&docs(&p,&recipes),IndexPolicy::Indexed).unwrap();assert_eq!(flex.expanded.len(),17);assert_eq!(flex.compact.len(),2);assert_eq!(flex.expanded.fingerprint(),flex.compact.fingerprint());
 for width in [2usize,3]{let n=width*width;for val in 0..3usize.pow(n as u32){let mut digits=val;let mut a=[0u8;9];let mut g=[None;9];for i in 0..n{a[i]=(digits%3)as u8;digits/=3;g[i]=match a[i]{1=>Some(stack(&p,ROD,1)),2=>Some(stack(&p,GRAIN,2)),_=>None};}
    // Independent exact placement: require every cell equals the explicit
    // two-token horizontal source or its horizontal mirror at some offset.
    let mut hit=false;for y in 0..width{for x in 0..width-1{for (u,v)in [(1,2),(2,1)]{let mut want=[0u8;9];want[y*width+x]=u;want[y*width+x+1]=v;if a==want{hit=true}}}}
    let input=Input::Grid{width:width as u8,cells:&g[..n]};if val==0{for path in [MatchPath::Scan,MatchPath::Indexed]{assert_eq!(flex.expanded.match_input(input,path),Err(Error::Count));assert_eq!(flex.compact.match_input(input,path),Err(Error::Count))}continue}
    for path in [MatchPath::Scan,MatchPath::Indexed]{let x=flex.expanded.match_input(input,path).unwrap();let y=flex.compact.match_input(input,path).unwrap();assert_eq!(x,y);assert_eq!(x.is_some(),hit);if let Some(m)=x{assert_eq!(m.name,"native_demo:flex");assert_eq!(m.output,p.item_by_name(PANEL).unwrap());assert_eq!((m.output_count,m.consumed),(2,3))}}
 }}
 let bag=[stack(&p,ROD,1),stack(&p,GRAIN,2)];assert_eq!(flex.expanded.match_input(Input::Shapeless(&bag),MatchPath::Indexed),Ok(None));assert_eq!(flex.compact.match_input(Input::Shapeless(&bag),MatchPath::Indexed),Ok(None));
}
#[test]fn explicit_trim_symmetric_mirror_grid_masks_and_permutation(){
 let p=representative_pack();let a=[None,None,None,None,Some(ing(ROD,2)),None,None,None,None];let b=[Some(ing(GRAIN,3)),None,Some(ing(ROD,3)),Some(ing(GRAIN,2))];
 let mut ra=recipe("native_demo:a",&a,3,3,3,true,true);let mut rb=recipe("native_demo:b",&b,2,2,FLEX_GRID3,false,false);rb.output=ing(FRAME,1);
 let exact=doc(&p,OWNER,"recipe\tnative_demo:exact_rod\tshapeless\tnative_demo:tool\t1\tnative_demo:rod=4");
 let first=compile_flexible(&p,&[&exact],&docs(&p,&[ra,rb]),IndexPolicy::Indexed).unwrap();let second=compile_flexible(&p,&[&exact],&docs(&p,&[rb,ra]),IndexPolicy::ScanOnly).unwrap();
 assert_eq!(first.expanded.fingerprint(),second.expanded.fingerprint());assert_eq!(first.documents,second.documents);assert_eq!(first.expanded.len(),19);assert_eq!(first.compact.len(),4);assert_eq!(first.compact.fingerprint(),first.expanded.fingerprint());
 // Generated exact documents remain parseable by unmodified registry.
 let refs:Vec<_>=first.documents.iter().map(String::as_str).collect();assert_eq!(register(&p,&refs,IndexPolicy::Indexed).unwrap().fingerprint(),first.expanded.fingerprint());assert_eq!(first.expanded.logical_fingerprint(),first.compact.logical_fingerprint());assert_eq!(first.expanded.logical_fingerprint(),second.expanded.logical_fingerprint());let no_flex=compile_flexible(&p,&refs,&[],IndexPolicy::Indexed).unwrap();assert_eq!(no_flex.expanded.fingerprint(),first.expanded.fingerprint());assert_ne!(no_flex.expanded.logical_fingerprint(),first.expanded.logical_fingerprint());
 let g=[None,None,None,Some(stack(&p,ROD,2))];let req=Input::Grid{width:2,cells:&g};assert_eq!(first.compact.match_input(req,MatchPath::Indexed).unwrap().unwrap().name,"native_demo:a");
 let g=[Some(stack(&p,GRAIN,3)),None,Some(stack(&p,ROD,3)),Some(stack(&p,GRAIN,2))];let req=Input::Grid{width:2,cells:&g};assert_eq!(first.expanded.match_input(req,MatchPath::Indexed),Ok(None));assert_eq!(first.compact.match_input(req,MatchPath::Indexed),Ok(None));
 let g=[None,None,None,None,Some(stack(&p,GRAIN,3)),None,None,Some(stack(&p,ROD,3)),Some(stack(&p,GRAIN,2))];let req=Input::Grid{width:3,cells:&g};assert_eq!(first.expanded.match_input(req,MatchPath::Indexed).unwrap().unwrap().name,"native_demo:b");assert_eq!(first.expanded.match_input(req,MatchPath::Indexed),first.compact.match_input(req,MatchPath::Indexed));
 let reversed=[None,None,None,None,None,Some(stack(&p,GRAIN,3)),None,Some(stack(&p,GRAIN,2)),Some(stack(&p,ROD,3))];assert_eq!(first.compact.match_input(Input::Grid{width:3,cells:&reversed},MatchPath::Indexed),Ok(None));
 let s=[stack(&p,ROD,4)];assert_eq!(first.compact.match_input(Input::Shapeless(&s),MatchPath::Indexed).unwrap().unwrap().name,"native_demo:exact_rod");let adaptive=compile_flexible(&p,&[&exact],&docs(&p,&[ra,rb]),IndexPolicy::Adaptive).unwrap();assert_eq!(adaptive.expanded.preferred_path(),MatchPath::Scan);assert_eq!(adaptive.compact.preferred_path(),MatchPath::Scan);assert_eq!(adaptive.compact.fingerprint(),first.compact.fingerprint());assert_eq!(second.compact.match_input(req,MatchPath::Indexed),Err(Error::IndexUnavailable));
 ra.trim=false;assert_eq!(compile_flexible(&p,&[],&docs(&p,&[ra]),IndexPolicy::ScanOnly).unwrap_err(),Error::Malformed);
}
#[test]fn ambiguity_identity_dependency_cycle_and_hostile_declarations(){
 let p=representative_pack();let cells=[Some(ing(ROD,1)),Some(ing(GRAIN,2))];let r=recipe("native_demo:flex",&cells,2,1,3,true,false);
 let exact=doc(&p,OWNER,"recipe\tnative_demo:other\tshaped2\tnative_demo:frame\t1\tnative_demo:rod=1\tgarden:grain=2\t-\t-");
 assert_eq!(compile_flexible(&p,&[&exact],&docs(&p,&[r]),IndexPolicy::Indexed).unwrap_err(),Error::Ambiguous);
 let exact=doc(&p,OWNER,"recipe\tnative_demo:other\tshapeless\tnative_demo:frame\t1\tnative_demo:rod=1\tgarden:grain=2");
 assert_eq!(compile_flexible(&p,&[&exact],&docs(&p,&[r]),IndexPolicy::Indexed).unwrap_err(),Error::Ambiguous);
 let exact=doc(&p,OWNER,"recipe\tnative_demo:flex/__flex_v1_00\tshapeless\tnative_demo:frame\t1\tnative_demo:rod=5");
 assert_eq!(compile_flexible(&p,&[&exact],&docs(&p,&[r]),IndexPolicy::Indexed).unwrap_err(),Error::DuplicateRecipe);
 let exact=doc(&p,OWNER,"recipe\tnative_demo:flex\tshapeless\tnative_demo:frame\t1\tnative_demo:rod=5");assert_eq!(compile_flexible(&p,&[&exact],&docs(&p,&[r]),IndexPolicy::Indexed).unwrap_err(),Error::DuplicateRecipe);
 let mut other=r;other.name="native_demo:other";assert_eq!(compile_flexible(&p,&[],&docs(&p,&[r,other]),IndexPolicy::Indexed).unwrap_err(),Error::Ambiguous);
 let mut bad=r;bad.grids=0;assert_eq!(compile_flexible(&p,&[],&docs(&p,&[bad]),IndexPolicy::Indexed).unwrap_err(),Error::Malformed);
 let w=[Some(ing(ROD,1));3];bad=recipe("native_demo:bad",&w,3,1,FLEX_GRID2,false,false);assert_eq!(compile_flexible(&p,&[],&docs(&p,&[bad]),IndexPolicy::Indexed).unwrap_err(),Error::Malformed);
 let blank=[None;4];bad=recipe("native_demo:bad",&blank,2,2,3,false,true);assert_eq!(compile_flexible(&p,&[],&docs(&p,&[bad]),IndexPolicy::Indexed).unwrap_err(),Error::Count);
 for (name,count,err) in [("source_pack:fiber",1,Error::UndeclaredDependency),("native_demo:missing",1,Error::UnknownItem),(GRAIN,17,Error::Count),(ROD,0,Error::Count),("#tag",1,Error::Name)]{let v=[Some(ing(name,count))];let bad=recipe("native_demo:bad",&v,1,1,3,false,false);assert_eq!(compile_flexible(&p,&[],&docs(&p,&[bad]),IndexPolicy::Indexed).unwrap_err(),err)}
 let mut bad=r;bad.output=ing(GRAIN,1);assert_eq!(compile_flexible(&p,&[],&docs(&p,&[bad]),IndexPolicy::Indexed).unwrap_err(),Error::Namespace);bad.output=ing(ROD,1);assert_eq!(compile_flexible(&p,&[],&docs(&p,&[bad]),IndexPolicy::Indexed).unwrap_err(),Error::RecipeCycle);
 let rr=[r];let mut d=docs(&p,&rr);d[0].pack_fingerprint=[0;32];assert_eq!(compile_flexible(&p,&[],&d,IndexPolicy::Indexed).unwrap_err(),Error::PackMismatch);let d=docs(&p,&rr);assert_eq!(compile_flexible(&p,&[],&[d[0],d[0]],IndexPolicy::Indexed).unwrap_err(),Error::DuplicateDocument);
}
#[test]fn actual_craft_transactions_success_rollback_and_foreign_bound(){
 let p=representative_pack();let v=[Some(ing(ROD,1)),Some(ing(GRAIN,2))];let r=[recipe("native_demo:flex",&v,2,1,3,true,false)];let d=docs(&p,&r);let a=compile_expanded(&p,&[],&d,IndexPolicy::Indexed).unwrap();let b=compile_compact(&p,&[],&d,IndexPolicy::Indexed).unwrap();assert_eq!(a.fingerprint(),b.fingerprint());
 let req=[None,None,Some(stack(&p,GRAIN,2)),Some(stack(&p,ROD,1))];let input=Input::Grid{width:2,cells:&req};for path in [MatchPath::Scan,MatchPath::Indexed]{
    let mut s=Inventory::from_slots(&p,&[Some(stack(&p,ROD,1)),Some(stack(&p,GRAIN,2))]).unwrap();let mut t=s.clone();assert_eq!(a.craft(&mut s,input,path),b.craft(&mut t,input,path));assert_eq!(s,t);assert_eq!(s.total(&p,p.item_by_name(PANEL).unwrap()).unwrap(),2);assert_eq!(s.total(&p,p.item_by_name(ROD).unwrap()).unwrap(),0);assert_eq!(s.total(&p,p.item_by_name(GRAIN).unwrap()).unwrap(),0);
    for(initial,err)in [([Some(stack(&p,ROD,2)),Some(stack(&p,GRAIN,3))],inventory::Error::NoRoom),([Some(stack(&p,ROD,1)),Some(stack(&p,GRAIN,1))],inventory::Error::Insufficient)]{let mut s=Inventory::from_slots(&p,&initial).unwrap();let old=s.clone();let mut t=s.clone();assert_eq!(a.craft(&mut s,input,path),Err(Error::Inventory(err)));assert_eq!(b.craft(&mut t,input,path),Err(Error::Inventory(err)));assert_eq!(s,old);assert_eq!(t,old)}
    let other=assemble(&["NMOD1\tx\t1.0.0\nitem\tx:i\t64\tplain"]).unwrap();let mut inv=Inventory::new(&other,2).unwrap();let before=inv.clone();assert_eq!(b.craft(&mut inv,input,path),Err(Error::PackMismatch));assert_eq!(a.craft(&mut inv,input,path),Err(Error::PackMismatch));assert_eq!(inv,before);let g=[None,None,Some(stack(&p,GRAIN,2)),Some(stack(&other,"x:i",1))];assert_eq!(b.match_input(Input::Grid{width:2,cells:&g},path),Err(Error::PackMismatch));
 }
}
#[test]fn combined_cap_exact_and_document_line_limits(){
 fn pkg(owner:&str,n:usize)->String{let mut s=format!("NMOD1\t{owner}\t1.0.0\nitem\t{owner}:o\t64\tplain\n");for i in 0..n{s.push_str(&format!("item\t{owner}:i{i:02}\t64\tplain\n"))}s}
 let a=pkg("a",39);let b=pkg("b",39);let p=assemble(&[&a,&b]).unwrap();let item:Vec<_>=(0..78).map(|i|format!("{}:i{:02}",if i<39{"a"}else{"b"},i%39)).collect();let names:Vec<_>=(0..78).map(|i|format!("{}:r{:02}",if i<39{"a"}else{"b"},i%39)).collect();let cells:Vec<_>=item.iter().map(|s|[Some(ing(s,1))]).collect();let rs:Vec<_>=(0..78).map(|i|FlexibleRecipe{name:&names[i],output:ing(if i<39{"a:o"}else{"b:o"},1),width:1,height:1,cells:&cells[i],grids:3,trim:false,reflect:true}).collect();let ds=[FlexibleDocument{owner:"a",pack_fingerprint:p.fingerprint(),recipes:&rs[..39]},FlexibleDocument{owner:"b",pack_fingerprint:p.fingerprint(),recipes:&rs[39..]}];
 let extra=|n:usize|doc(&p,"a",&(0..n).map(|i|format!("recipe\ta:e{i:02}\tshapeless\ta:o\t1\ta:i{i:02}=2")).collect::<Vec<_>>().join("\n"));
 let x=extra(10);let reg=compile_flexible(&p,&[&x],&ds,IndexPolicy::Indexed).unwrap();assert_eq!(reg.expanded.len(),1024);assert_eq!(reg.compact.expanded_count(),1024);let x=extra(11);assert_eq!(compile_flexible(&p,&[&x],&ds,IndexPolicy::Indexed).unwrap_err(),Error::Limit);
 let long=format!("x:{}","i".repeat(80));let long_pkg=format!("NMOD1\tx\t1.0.0\nitem\t{long}\t64\tplain\nitem\tx:o\t64\tplain");let q=assemble(&[&long_pkg]).unwrap();let cells=[Some(ing(&long,1));9];let rs=[FlexibleRecipe{name:"x:r",output:ing("x:o",1),width:3,height:3,cells:&cells,grids:FLEX_GRID3,trim:false,reflect:false}];let docs=[FlexibleDocument{owner:"x",pack_fingerprint:q.fingerprint(),recipes:&rs}];assert_eq!(compile_flexible(&q,&[],&docs,IndexPolicy::ScanOnly).unwrap_err(),Error::Limit);
 // 1014 exact rows fit count cap but long generated names exceed 64KiB one owner.
 let pkg=pkg("z",78);let q=assemble(&[&pkg]).unwrap();let ins:Vec<_>=(0..78).map(|i|format!("z:i{i:02}")).collect();let names:Vec<_>=(0..78).map(|i|format!("z:{}{i:02}","r".repeat(63))).collect();let cells:Vec<_>=ins.iter().map(|s|[Some(ing(s,1))]).collect();let rs:Vec<_>=(0..78).map(|i|FlexibleRecipe{name:&names[i],output:ing("z:o",1),width:1,height:1,cells:&cells[i],grids:3,trim:false,reflect:false}).collect();let ds=[FlexibleDocument{owner:"z",pack_fingerprint:q.fingerprint(),recipes:&rs}];assert_eq!(compile_flexible(&q,&[],&ds,IndexPolicy::Indexed).unwrap_err(),Error::Limit);
}
