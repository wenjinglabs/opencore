// SPDX-License-Identifier: Apache-2.0
#[path="manifest.rs"]mod manifest;
use manifest::*;
fn hx(x:[u8;32])->String{x.iter().map(|x|format!("{x:02x}")).collect()}
fn err(inputs:&[&str],expect:Error){match assemble(inputs){Err(e)=>assert_eq!(e,expect,"{inputs:?}"),Ok(_)=>panic!("accepted bad package")}}
fn main(){
 let a="NMOD1\talpha\t1.2.3\nblock\talpha:stone\tstorage_only\nstate\talpha:stone\tz=2\ta=1\nstate\talpha:stone\tz=3\ta=1\nitem\talpha:ore\t64\tplain\nitem\talpha:block\t16\tblock_state\talpha:stone\tz=2\ta=1\n";
 let b="NMOD1\tbeta\t2.0.1\ndepends\talpha\t1.2.3\nitem\tbeta:tool\t1\tplain\nitem\tbeta:dust\t64\tplain\nrecipe\tbeta:craft\tshapeless\tbeta:tool\t1\tbeta:dust=2\talpha:ore=3\n";
 let c="NMOD1\tgamma\t65535.0.0\ndepends\tbeta\t2.0.1\nitem\tgamma:done\t4\tplain\nrecipe\tgamma:finish\tshapeless\tgamma:done\t2\tbeta:tool=1\n";
 let p=assemble(&[c,a,b]).unwrap();assert_eq!(p.package_order(),&["alpha","beta","gamma"]);
 let a2="NMOD1\talpha\t1.2.3\nitem\talpha:block\t16\tblock_state\talpha:stone\ta=1\tz=2\nstate\talpha:stone\ta=1\tz=3\nitem\talpha:ore\t64\tplain\nstate\talpha:stone\ta=1\tz=2\nblock\talpha:stone\tstorage_only\n";
 let b2="NMOD1\tbeta\t2.0.1\nrecipe\tbeta:craft\tshapeless\tbeta:tool\t1\talpha:ore=3\tbeta:dust=2\nitem\tbeta:dust\t64\tplain\ndepends\talpha\t1.2.3\nitem\tbeta:tool\t1\tplain\n";
 let q=assemble(&[a2,b2,c]).unwrap();assert_eq!(p.fingerprint(),q.fingerprint());assert_eq!(p.registry().fingerprint(),q.registry().fingerprint());
 assert_eq!(p.canonical_packages(),q.canonical_packages());assert_eq!(p.items(),q.items());assert_eq!(p.recipes(),q.recipes());
 let names=["alpha:block","alpha:ore","beta:dust","beta:tool","gamma:done"];
 for (i,item) in p.items().iter().enumerate(){assert_eq!(item.name,names[i]);assert_eq!(item.id.raw(),256+i as u16);assert_eq!(p.item(p.item_by_name(names[i]).unwrap()).unwrap(),item);
  assert_eq!(p.item(p.bind_item_raw(item.id.raw(),p.fingerprint()).unwrap()).unwrap(),item);}
 assert!(p.item_by_name("minecraft:stone").is_none());assert!(p.bind_item_raw(255,p.fingerprint()).is_err());assert!(p.bind_item_raw(261,p.fingerprint()).is_err());
 let st=p.registry().parse_line("alpha:stone\tz=2\ta=1").unwrap();assert_eq!(st.raw(),256);assert_eq!(p.items()[0].kind,ItemKind::BlockState(st));
 let ore=p.item_by_name("alpha:ore").unwrap();let dust=p.item_by_name("beta:dust").unwrap();
 assert_eq!(p.match_shapeless(&[(dust,2),(ore,3)]).unwrap().unwrap().name,"beta:craft");
 assert_eq!(p.match_shapeless(&[(ore,3),(dust,2)]).unwrap().unwrap().name,"beta:craft");
 assert!(p.match_shapeless(&[(ore,2),(dust,2)]).unwrap().is_none());
 assert_eq!(p.match_shapeless(&[(ore,1),(ore,2),(dust,2)]),Err(Error::RecipeConflict));
 assert_eq!(p.match_shapeless(&[(ore,0)]),Err(Error::Count));assert_eq!(p.match_shapeless(&[(ore,65)]),Err(Error::Count));
 assert_eq!(p.match_shapeless(&[]),Err(Error::Limit));
 let changed=b.replace("beta:dust\t64","beta:dust\t16");let r=assemble(&[a,&changed,c]).unwrap();assert_ne!(r.fingerprint(),p.fingerprint());assert_eq!(r.registry().fingerprint(),p.registry().fingerprint());
 assert_eq!(r.item(ore),Err(Error::PackMismatch));assert_eq!(r.bind_item_raw(257,p.fingerprint()),Err(Error::PackMismatch));assert_eq!(r.match_shapeless(&[(ore,3),(dust,2)]),Err(Error::PackMismatch));
 println!("F\tregistry\t{}",hx(p.registry().fingerprint()));println!("F\tpack\t{}",hx(p.fingerprint()));
 if let Some(out)=std::env::args().nth(1){for(i,canonical)in p.canonical_packages().iter().enumerate(){std::fs::write(std::path::Path::new(&out).join(format!("p{i}.txt")),canonical).unwrap();}}
 // Independent negative parser/dependency/behavior/order/cycle/identity cases.
 err(&[],Error::Limit);err(&[a,a],Error::DuplicatePackage);err(&[b],Error::DependencyMissing);
 err(&[a,&b.replace("1.2.3","1.2.4")],Error::DependencyVersion);
 err(&[a,&b.replace("depends\talpha\t1.2.3\n","")],Error::UndeclaredDependency);
 let a_cycle=a.replace("NMOD1\talpha\t1.2.3\n","NMOD1\talpha\t1.2.3\ndepends\tbeta\t2.0.1\n");
 err(&[&a_cycle,b],Error::DependencyCycle);
 err(&["NMOD1\tminecraft\t1.0.0\n"],Error::Namespace);err(&["NMOD1\topencore\t1.0.0\n"],Error::Namespace);
 err(&["NMOD1\tx\t01.0.0\n"],Error::Version);err(&["NMOD1\tx\t65536.0.1\n"],Error::Version);
 err(&["NMOD1\tx\t1.0.0\nblock\tx:b\tbehavior\n"],Error::UnsupportedBehavior);
 err(&["NMOD1\tx\t1.0.0\nscript\tx:run\n"],Error::UnsupportedRecord);
 err(&["NMOD1\tx\t1.0.0\nstate\tx:missing\n"],Error::UnknownBlock);
 err(&["NMOD1\tx\t1.0.0\nblock\tx:b\tstorage_only\n"],Error::MissingBlockState);
 err(&["NMOD1\tx\t1.0.0\nblock\ty:b\tstorage_only\n"],Error::Namespace);
 err(&["NMOD1\tx\t1.0.0\nblock\tx:b\tstorage_only\nstate\tx:b\tz=2\ta=1\nstate\tx:b\ta=1\tz=2\n"],Error::DuplicateState);
 err(&["NMOD1\tx\t1.0.0\nitem\tx:a\t65\tplain\n"],Error::Count);
 err(&["NMOD1\tx\t1.0.0\nitem\tx:a\t64\tplain\nrecipe\tx:r\tshapeless\tx:a\t1\tx:a=1\n"],Error::RecipeCycle);
 err(&["NMOD1\tx\t1.0.0\nitem\tx:a\t64\tplain\nitem\tx:b\t64\tplain\nrecipe\tx:r\tshapeless\tx:b\t1\tx:a=1\nrecipe\tx:s\tshapeless\tx:a\t1\tx:b=1\n"],Error::RecipeCycle);
 err(&["NMOD1\tx\t1.0.0\nitem\tx:a\t64\tplain\nitem\tx:b\t64\tplain\nitem\tx:c\t64\tplain\nrecipe\tx:r\tshapeless\tx:b\t1\tx:a=1\nrecipe\tx:s\tshapeless\tx:c\t1\tx:a=1\n"],Error::RecipeConflict);
 err(&["NMOD1\tx\t1.0.0\nitem\tx:a\t64\tplain\nitem\tx:b\t1\tplain\nrecipe\tx:r\tshapeless\tx:b\t2\tx:a=1\n"],Error::Count);
 err(&["NMOD1\tx\t1.0.0\nitem\tx:a\t64\tplain\nitem\tx:b\t64\tplain\nrecipe\tx:r\tshapeless\tx:b\t1\tx:a=1\tx:a=2\n"],Error::RecipeConflict);
 let trans="NMOD1\tgamma\t1.0.0\ndepends\tbeta\t2.0.1\nitem\tgamma:out\t64\tplain\nrecipe\tgamma:r\tshapeless\tgamma:out\t1\talpha:ore=1\n";
 err(&[a,b,trans],Error::UndeclaredDependency);
 let mut declarations=Vec::new();for i in 0..33{declarations.push(format!("NMOD1\tm{i}\t1.0.0\n"));}
 let refs:Vec<_>=declarations.iter().map(String::as_str).collect();err(&refs,Error::Limit);
 let max=assemble(&refs[..32]).unwrap();assert_eq!(max.package_order().len(),32);
 // Max item cap across two ≤1024-line manifests.
 let make=|ns:&str,n:usize|{let mut s=format!("NMOD1\t{ns}\t1.0.0\n");for i in 0..n{s.push_str(&format!("item\t{ns}:i{i:04}\t64\tplain\n"));}s};
 let x=make("x",512);let y=make("y",512);let full=assemble(&[&x,&y]).unwrap();assert_eq!(full.items().len(),1024);assert_eq!(full.items().last().unwrap().id.raw(),1279);
 let y=make("y",513);err(&[&x,&y],Error::Limit);
 eprintln!("PASS deterministic canonical manifest/dependency/item/state/fingerprint/multiset semantics + 25 negative/limit tests");
}
