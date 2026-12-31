// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code)]#[path="manifest.rs"]mod manifest;
use manifest::*;
fn hex(x:[u8;32])->String{x.iter().map(|b|format!("{b:02x}")).collect()}
fn bad(text:&str,error:Error){assert!(matches!(assemble(&[text]),Err(e)if e==error),"unexpected result for {text}")}
const DEMO:&str=include_str!("samples/native-demo.nmod");
#[test]fn sample_original_package_registry_items_recipe(){
    let p=assemble(&[DEMO]).unwrap();
    assert_eq!(p.package_order(),&["native_demo"]);assert_eq!(p.items().len(),2);assert_eq!(p.recipes().len(),1);
    assert_eq!(p.registry().len(),117);
    assert_eq!(hex(p.registry().fingerprint()),"a63d3734c68f4c134175b3fc3809c35680bdf01b559a274183f15a76d99fedfd");
    assert_eq!(hex(p.fingerprint()),"09d92d4377e8432e875427b10da6f8d7948c867cddf69422a4fc772b137a5c27");
    let amber=p.item_by_name("native_demo:amber_tile").unwrap();
    let slate=p.item_by_name("native_demo:slate_chunk").unwrap();
    assert_eq!(amber.id().raw(),256);assert_eq!(slate.id().raw(),257);
    assert_eq!(p.item(amber).unwrap().max_stack,32);
    let ItemKind::BlockState(id)=p.item(amber).unwrap().kind else{panic!()};
    assert_eq!(p.registry().canonical(id),Some("native_demo:amber_tile\tfinish=matte"));
    let recipe=p.match_shapeless(&[(slate,2)]).unwrap().unwrap();
    assert_eq!(recipe.output,(amber.id(),1));
    assert_eq!(p.match_shapeless(&[(slate,3)]),Ok(None));
    assert_eq!(p.match_shapeless(&[(slate,1),(slate,1)]),Err(Error::RecipeConflict));
    assert_eq!(p.match_shapeless(&[(slate,0)]),Err(Error::Count));
    assert!(matches!(p.bind_item_raw(1,p.fingerprint()),Err(Error::UnknownItem)));
    assert_eq!(p.bind_item_raw(256,p.fingerprint()),Ok(amber));
    let copy=assemble(&[&p.canonical_packages()[0]]).unwrap();
    assert_eq!(copy.fingerprint(),p.fingerprint());assert_eq!(copy.registry().fingerprint(),p.registry().fingerprint());
}
const SOURCE:&str="NMOD1\tmineral_source\t2.1.0\nitem\tmineral_source:grain\t16\tplain\n";
const CLIENT:&str="NMOD1\tassembler\t1.0.0\ndepends\tmineral_source\t2.1.0\nitem\tassembler:plate\t64\tplain\nrecipe\tassembler:press\tshapeless\tassembler:plate\t1\tmineral_source:grain=3\n";
#[test]fn deterministic_order_dependency_resolution_and_binding(){
    let a=assemble(&[CLIENT,SOURCE]).unwrap();let b=assemble(&[SOURCE,CLIENT]).unwrap();
    assert_eq!(a.fingerprint(),b.fingerprint());assert_eq!(a.package_order(),&["mineral_source","assembler"]);
    assert_eq!(a.items(),b.items());assert_eq!(a.recipes(),b.recipes());
    let grain=a.item_by_name("mineral_source:grain").unwrap();
    assert!(a.match_shapeless(&[(grain,3)]).unwrap().is_some());
    let altered=CLIENT.replace("grain=3","grain=4");
    let c=assemble(&[&altered,SOURCE]).unwrap();
    assert_ne!(a.fingerprint(),c.fingerprint());
    assert_eq!(c.match_shapeless(&[(grain,3)]),Err(Error::PackMismatch));
    assert!(matches!(c.bind_item_raw(grain.id().raw(),a.fingerprint()),Err(Error::PackMismatch)));
    // Canonical state prop order and record order never change pack identity.
    let x="NMOD1\tm\t1.0.0\nblock\tm:x\tstorage_only\nstate\tm:x\tb=2\ta=1\nitem\tm:x\t1\tblock_state\tm:x\ta=1\tb=2\n";
    let y="NMOD1\tm\t1.0.0\nitem\tm:x\t1\tblock_state\tm:x\tb=2\ta=1\nstate\tm:x\ta=1\tb=2\nblock\tm:x\tstorage_only";
    let(x,y)=(assemble(&[x]).unwrap(),assemble(&[y]).unwrap());
    assert_eq!(x.fingerprint(),y.fingerprint());assert_eq!(x.canonical_packages(),y.canonical_packages());
}
#[test]fn package_cycles_versions_unknown_and_duplicates(){
    assert!(matches!(assemble(&[CLIENT]),Err(Error::DependencyMissing)));
    let wrong=SOURCE.replace("2.1.0","2.1.1");assert!(matches!(assemble(&[CLIENT,&wrong]),Err(Error::DependencyVersion)));
    assert!(matches!(assemble(&[SOURCE,SOURCE]),Err(Error::DuplicatePackage)));
    let a="NMOD1\ta\t1.0.0\ndepends\tb\t1.0.0\n";
    let b="NMOD1\tb\t1.0.0\ndepends\ta\t1.0.0\n";
    assert!(matches!(assemble(&[a,b]),Err(Error::DependencyCycle)));
    bad("NMOD1\ta\t1.0.0\ndepends\ta\t1.0.0\n",Error::DependencyCycle);
    bad("NMOD1\ta\t1.0.0\ndepends\tb\t1.0.0\ndepends\tb\t1.0.0\n",Error::DuplicateDependency);
    let no_dep=CLIENT.replace("depends\tmineral_source\t2.1.0\n","");
    assert!(matches!(assemble(&[&no_dep,SOURCE]),Err(Error::UndeclaredDependency)));
}
#[test]fn invalid_block_states_items_and_behaviors(){
    for (body,e) in [
        ("block\ta:x\tjava\n",Error::UnsupportedBehavior),
        ("script\ta:x\tfoo\n",Error::UnsupportedRecord),
        ("block\tminecraft:stone\tstorage_only\n",Error::Namespace),
        ("block\tb:x\tstorage_only\n",Error::Namespace),
        ("state\ta:x\ta=1\n",Error::UnknownBlock),
        ("block\ta:x\tstorage_only\n",Error::MissingBlockState),
        ("block\ta:x\tstorage_only\nblock\ta:x\tstorage_only\n",Error::DuplicateBlock),
        ("block\ta:x\tstorage_only\nstate\ta:x\ta=1\tb=2\nstate\ta:x\tb=2\ta=1\n",Error::DuplicateState),
        ("block\ta:x\tstorage_only\nstate\ta:x\ta=1\ta=2\n",Error::DuplicateState),
        ("item\ta:x\t65\tplain\n",Error::Count),
        ("item\ta:x\t0\tplain\n",Error::Count),
        ("item\ta:x\t01\tplain\n",Error::Number),
        ("item\ta:x\t64\tscript\n",Error::UnsupportedBehavior),
        ("item\ta:x\t64\tplain\nitem\ta:x\t64\tplain\n",Error::DuplicateItem),
        ("item\ta:x\t64\tblock_state\ta:y\n",Error::UnknownBlock),
        ("block\ta:y\tstorage_only\nstate\ta:y\ta=1\nitem\ta:x\t64\tblock_state\ta:y\ta=2\n",Error::MissingBlockState),
    ]{bad(&format!("NMOD1\ta\t1.0.0\n{body}"),e)}
    bad("NMOD1\tminecraft\t1.0.0\n",Error::Namespace);
    bad("NMOD1\topencore\t1.0.0\n",Error::Namespace);
    bad("NMOD1\ta\t01.0.0\n",Error::Version);
    bad("NMOD1\ta\t65536.0.0\n",Error::Version);
    bad("NMOD2\ta\t1.0.0\n",Error::Header);
    bad("NMOD1\ta\t1.0.0\r\n",Error::Malformed);
}
#[test]fn recipe_conflicts_cycles_counts_and_unknown(){
    let base="NMOD1\ta\t1.0.0\nitem\ta:x\t16\tplain\nitem\ta:y\t16\tplain\nitem\ta:z\t16\tplain\n";
    for (recipe,e)in [
        ("recipe\ta:r\tshaped\ta:x\t1\ta:y=1\n",Error::UnsupportedBehavior),
        ("recipe\ta:r\tshapeless\ta:w\t1\ta:y=1\n",Error::UnknownItem),
        ("recipe\ta:r\tshapeless\ta:x\t1\ta:w=1\n",Error::UnknownItem),
        ("recipe\ta:r\tshapeless\ta:x\t17\ta:y=1\n",Error::Count),
        ("recipe\ta:r\tshapeless\ta:x\t1\ta:y=17\n",Error::Count),
        ("recipe\ta:r\tshapeless\ta:x\t1\ta:y=1\ta:y=2\n",Error::RecipeConflict),
        ("recipe\ta:r\tshapeless\tb:x\t1\ta:y=1\n",Error::Namespace),
        ("recipe\ta:r\tshapeless\ta:x\t1\ta:x=1\n",Error::RecipeCycle),
        ("recipe\ta:r\tshapeless\ta:x\t1\ta:y=1\nrecipe\ta:s\tshapeless\ta:y\t1\ta:x=1\n",Error::RecipeCycle),
        ("recipe\ta:r\tshapeless\ta:x\t1\ta:y=1\nrecipe\ta:r\tshapeless\ta:z\t1\ta:y=2\n",Error::DuplicateRecipe),
        ("recipe\ta:r\tshapeless\ta:x\t1\ta:y=1\nrecipe\ta:s\tshapeless\ta:z\t1\ta:y=1\n",Error::RecipeConflict),
        ("recipe\ta:r\tshapeless\ta:x\t1\ta:y=1\ta:z=2\nrecipe\ta:s\tshapeless\ta:x\t2\ta:z=2\ta:y=1\n",Error::RecipeConflict),
    ]{bad(&format!("{base}{recipe}"),e)}
    let p=assemble(&[&format!("{base}recipe\ta:r\tshapeless\ta:x\t1\ta:y=2\ta:z=3\n")]).unwrap();
    let y=p.item_by_name("a:y").unwrap();let z=p.item_by_name("a:z").unwrap();
    assert!(p.match_shapeless(&[(z,3),(y,2)]).unwrap().is_some());
    assert_eq!(p.match_shapeless(&[(z,4),(y,2)]),Ok(None));
}
#[test]fn bounded_aggregate_and_input_limits(){
    assert!(matches!(assemble(&[]),Err(Error::Limit)));
    assert!(matches!(assemble(&vec![DEMO;MAX_PACKAGES+1]),Err(Error::Limit)));
    bad(&"x".repeat(MAX_PACKAGE_BYTES+1),Error::Limit);
    let mut long="NMOD1\ta\t1.0.0\n".to_owned();long.push_str(&"x".repeat(513));bad(&long,Error::Malformed);
    let mut packages=Vec::new();for n in 0..2{let mut p=format!("NMOD1\tp{n}\t1.0.0\n");
        for i in 0..600{p.push_str(&format!("item\tp{n}:i{i}\t1\tplain\n"));}packages.push(p);}
    let refs:Vec<_>=packages.iter().map(String::as_str).collect();assert!(matches!(assemble(&refs),Err(Error::Limit)));
    let mut packages=Vec::new();for n in 0..5{let mut p=format!("NMOD1\tp{n}\t1.0.0\nblock\tp{n}:b\tstorage_only\n");
        for i in 0..900{p.push_str(&format!("state\tp{n}:b\tv={i}\n"));}packages.push(p);}
    let refs:Vec<_>=packages.iter().map(String::as_str).collect();assert!(matches!(assemble(&refs),Err(Error::Limit)));
    bad("NMOD1\ta\t1.0.0\nrecipe\ta:x\tshapeless\ta:x\t1\ta:i0=1\ta:i1=1\ta:i2=1\ta:i3=1\ta:i4=1\ta:i5=1\ta:i6=1\ta:i7=1\ta:i8=1\ta:i9=1\n",Error::Limit);
}
