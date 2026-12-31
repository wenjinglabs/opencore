// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code)]#[path="../native-mod-manifest/manifest.rs"]mod manifest;
mod crafting;
use manifest::{Pack,BoundItem,Recipe,assemble};
use crafting::*;
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
fn stack(item:BoundItem,count:u8)->Option<Stack>{Some(Stack{item,count})}
fn bindings(p:&Pack)->(BoundItem,BoundItem){(p.item_by_name("native_demo:amber_tile").unwrap(),p.item_by_name("native_demo:slate_chunk").unwrap())}
fn crc32(bytes:&[u8])->u32{let mut s=!0u32;for &b in bytes{s^=b as u32;for _ in 0..8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1));}}!s}
fn repair(b:&mut [u8]){let n=b.len()-4;let crc=crc32(&b[..n]);b[n..].copy_from_slice(&crc.to_le_bytes());}
#[test]fn actual_sample_recipe_exact_multiset_and_output(){
    let p=assemble(&[DEMO]).unwrap();let(a,s)=bindings(&p);
    let mut i=Inventory::from_slots(&p,&[stack(s,1),stack(s,1),stack(a,31),None]).unwrap();
    let before=i.clone();
    assert_eq!(i.craft_exact(&p,&[(s,3)]),Err(Error::NoRecipe));assert_eq!(i,before);
    assert!(i.craft_exact(&p,&[(s,1),(s,1)]).is_err());assert_eq!(i,before);
    assert_eq!(i.craft_exact(&p,&[(s,2)]),Ok(CraftResult{output:a,count:1,consumed:2}));
    assert_eq!(i.get_slot(&p,0),Ok(None));assert_eq!(i.get_slot(&p,1),Ok(None));
    assert_eq!(i.get_slot(&p,2),Ok(stack(a,32)));assert_eq!(i.total(&p,s),Ok(0));assert_eq!(i.total(&p,a),Ok(32));
    assert_eq!(i.revision(),before.revision()+1);
}
#[test]fn full_output_partial_input_and_freed_slot_commit(){
    let p=assemble(&[DEMO]).unwrap();let(a,s)=bindings(&p);
    let mut full=Inventory::from_slots(&p,&[stack(s,64),stack(s,64)]).unwrap();
    let before=full.clone();
    for path in [CraftPath::Scan,CraftPath::Indexed]{
        assert_eq!(full.craft_named_path(&p,"native_demo:make_amber_tile",path),Err(Error::NoRoom));assert_eq!(full,before);
    }
    let mut one=Inventory::from_slots(&p,&[stack(s,1),None]).unwrap();let before=one.clone();
    assert_eq!(one.craft_named(&p,"native_demo:make_amber_tile"),Err(Error::Insufficient));assert_eq!(one,before);
    let mut frees=Inventory::from_slots(&p,&[stack(s,2),stack(s,64)]).unwrap();
    assert_eq!(frees.craft_named(&p,"native_demo:make_amber_tile").unwrap(),CraftResult{output:a,count:1,consumed:2});
    assert_eq!(frees.get_slot(&p,0),Ok(stack(a,1)));assert_eq!(frees.get_slot(&p,1),Ok(stack(s,64)));
    let mut fills=Inventory::from_slots(&p,&[stack(a,32),stack(s,2),stack(s,64)]).unwrap();
    assert!(fills.craft_named(&p,"native_demo:make_amber_tile").is_ok());
    assert_eq!(fills.get_slot(&p,0),Ok(stack(a,32)));assert_eq!(fills.get_slot(&p,1),Ok(stack(a,1)));
}
#[test]fn deterministic_insert_remove_and_transfer_atomic(){
    let p=assemble(&[DEMO]).unwrap();let(a,s)=bindings(&p);
    let mut src=Inventory::from_slots(&p,&[None,stack(s,60),stack(s,32),stack(a,32)]).unwrap();
    src.insert(&p,s,8).unwrap();assert_eq!(src.get_slot(&p,0),Ok(None));assert_eq!(src.get_slot(&p,1),Ok(stack(s,64)));assert_eq!(src.get_slot(&p,2),Ok(stack(s,36)));
    src.remove(&p,s,65).unwrap();assert_eq!(src.get_slot(&p,1),Ok(None));assert_eq!(src.get_slot(&p,2),Ok(stack(s,35)));
    let mut dst=Inventory::from_slots(&p,&[stack(s,63),stack(a,32)]).unwrap();
    let(old_src,old_dst)=(src.clone(),dst.clone());
    assert_eq!(src.transfer_to(&mut dst,&p,s,2),Err(Error::NoRoom));assert_eq!(src,old_src);assert_eq!(dst,old_dst);
    assert_eq!(src.transfer_to(&mut dst,&p,s,36),Err(Error::Insufficient));assert_eq!(src,old_src);assert_eq!(dst,old_dst);
    assert_eq!(src.transfer_to(&mut dst,&p,s,1),Ok(1));
    assert_eq!(src.total(&p,s),Ok(34));assert_eq!(dst.total(&p,s),Ok(64));
    assert_eq!(src.transfer_to(&mut dst,&p,s,0),Err(Error::Count));
    assert_eq!(src.insert(&p,a,4097),Err(Error::Count));
    assert_eq!(src.remove(&p,a,4096),Err(Error::Insufficient));
}
#[test]fn maximum_counts_and_empty_inventory(){
    let p=assemble(&[DEMO]).unwrap();let(a,s)=bindings(&p);
    let mut all=Inventory::new(&p,64).unwrap();
    all.insert(&p,s,4096).unwrap();assert_eq!(all.total(&p,s),Ok(4096));
    let prev=all.clone();assert_eq!(all.insert(&p,s,1),Err(Error::NoRoom));assert_eq!(all,prev);
    assert_eq!(all.insert(&p,a,1),Err(Error::NoRoom));assert_eq!(all,prev);
    let mut empty=Inventory::new(&p,64).unwrap();
    assert_eq!(all.transfer_to(&mut empty,&p,s,4096),Ok(4096));assert!(all.is_empty());assert_eq!(empty.total(&p,s),Ok(4096));
    empty.remove(&p,s,4096).unwrap();assert!(empty.is_empty());
    let mut none=Inventory::new(&p,0).unwrap();assert_eq!(none.insert(&p,s,1),Err(Error::NoRoom));assert_eq!(none.get_slot(&p,0),Err(Error::SlotRange));
    assert!(matches!(Inventory::new(&p,65),Err(Error::SlotLimit)));
    assert!(matches!(Inventory::from_slots(&p,&[stack(a,33)]),Err(Error::Count)));
    assert!(matches!(Inventory::from_slots(&p,&[stack(s,0)]),Err(Error::Count)));
}
#[test]fn cross_pack_fingerprint_and_recipe_cycles(){
    let p=assemble(&[DEMO]).unwrap();let(a,s)=bindings(&p);
    let other=DEMO.replace("slate_chunk=2","slate_chunk=3");
    let q=assemble(&[&other]).unwrap();let(qa,qs)=bindings(&q);
    let mut inv=Inventory::from_slots(&p,&[stack(s,3),None]).unwrap();let before=inv.clone();
    assert_eq!(inv.insert(&p,qs,1),Err(Error::PackMismatch));
    assert_eq!(inv.insert(&q,qa,1),Err(Error::PackMismatch));
    assert_eq!(inv.craft_exact(&p,&[(qs,3)]),Err(Error::PackMismatch));assert_eq!(inv, before);
    let mut dst=Inventory::new(&q,2).unwrap();let old=dst.clone();
    assert_eq!(inv.transfer_to(&mut dst,&p,a,1),Err(Error::PackMismatch));assert_eq!(dst,old);assert_eq!(inv,before);
    assert!(matches!(Inventory::from_slots(&p,&[stack(qa,1)]),Err(Error::PackMismatch)));
    let same="NMOD1\ta\t1.0.0\nitem\ta:x\t64\tplain\nrecipe\ta:r\tshapeless\ta:x\t1\ta:x=1\n";
    assert!(matches!(assemble(&[same]),Err(manifest::Error::RecipeCycle)));
    let cycle="NMOD1\ta\t1.0.0\nitem\ta:x\t64\tplain\nitem\ta:y\t64\tplain\nrecipe\ta:r\tshapeless\ta:x\t1\ta:y=1\nrecipe\ta:s\tshapeless\ta:y\t1\ta:x=1\n";
    assert!(matches!(assemble(&[cycle]),Err(manifest::Error::RecipeCycle)));
}
#[test]fn exact_persistence_fingerprint_and_corruption_rollback(){
    let p=assemble(&[DEMO]).unwrap();let(a,s)=bindings(&p);
    let mut i=Inventory::from_slots(&p,&[None,stack(a,31),stack(s,64),None,stack(s,2)]).unwrap();
    let data=i.save();assert_eq!(data.len(),44+4*5);
    let loaded=Inventory::load(&p,&data).unwrap();assert_eq!(loaded.save(),data);
    for k in 0..5{assert_eq!(loaded.get_slot(&p,k),i.get_slot(&p,k));}
    let before=i.clone();assert_eq!(i.restore(&p,&data),Ok(false));assert_eq!(i,before);
    let q=assemble(&[&DEMO.replace("slate_chunk=2","slate_chunk=3")]).unwrap();
    assert_eq!(Inventory::load(&q,&data),Err(Error::PackMismatch));assert_eq!(i.restore(&q,&data),Err(Error::PackMismatch));
    for n in 0..data.len(){assert!(i.restore(&p,&data[..n]).is_err());assert_eq!(i,before)}
    let mut trailing=data.clone();trailing.push(0);assert_eq!(i.restore(&p,&trailing),Err(Error::Length));
    for x in [0,4,5,6,7,8,39,40,45,data.len()-1]{
        let mut bad=data.clone();bad[x]^=1;assert!(i.restore(&p,&bad).is_err());assert_eq!(i,before);
    }
    for (offset,bytes) in [(40,[0,0,1,0]),(40,[1,1,0,0]),(40,[0,0,0,1]),(44,[0,1,33,0]),(44,[255,255,1,0])]{
        let mut bad=data.clone();bad[offset..offset+4].copy_from_slice(&bytes);repair(&mut bad);
        assert!(i.restore(&p,&bad).is_err());assert_eq!(i,before);
    }
    let mut small=Inventory::new(&p,4).unwrap();assert_eq!(small.restore(&p,&data),Err(Error::SlotLimit));
    i.remove(&p,a,1).unwrap();let rev=i.revision();assert_eq!(i.restore(&p,&data),Ok(true));assert_eq!(i.revision(),rev+1);assert_eq!(i.save(),data);
}
fn wide_pack()->Pack{
    let mut text="NMOD1\twide\t1.0.0\nitem\twide:out\t64\tplain\nitem\twide:filler\t64\tplain\n".to_owned();
    for k in 0..9{text.push_str(&format!("item\twide:i{k}\t64\tplain\n"));}
    text.push_str("recipe\twide:r\tshapeless\twide:out\t4");
    for k in 0..9{text.push_str(&format!("\twide:i{k}=3"));}
    text.push('\n');assemble(&[&text]).unwrap()
}
fn rng(x:&mut u64)->u64{*x^=*x<<13;*x^=*x>>7;*x^=*x<<17;*x}
/// Independent oracle uses public slot values instead of implementation's
/// masks/raw arrays. Removals then output inserts in specified order.
fn oracle(mut a:Vec<Option<Stack>>,p:&Pack,recipe:&Recipe)->RResult{
    for &(raw,n)in &recipe.ingredients{
        let item=p.bind_item_raw(raw.raw(),p.fingerprint()).unwrap();let mut left=n;
        for slot in &mut a{if let Some(s)=slot{if s.item==item{let k=s.count.min(left);s.count-=k;left-=k;if s.count==0{*slot=None;}if left==0{break}}}}
        if left!=0{return Err(Error::Insufficient)}
    }
    let item=p.bind_item_raw(recipe.output.0.raw(),p.fingerprint()).unwrap();let mut left=recipe.output.1;let lim=p.item(item).unwrap().max_stack;
    for slot in &mut a{if let Some(s)=slot{if s.item==item{let k=left.min(lim-s.count);s.count+=k;left-=k;}}}
    for slot in &mut a{if left!=0&&slot.is_none(){let k=left.min(lim);*slot=stack(item,k);left-=k;}}
    if left==0{Ok(a)}else{Err(Error::NoRoom)}
}
type RResult=Result<Vec<Option<Stack>>,Error>;
#[test]fn scan_index_independent_slot_oracle_randomized(){
    let p=wide_pack();let mut r=0xb127f21_u64;
    let items:Vec<_>=p.items().iter().map(|x|p.item_by_name(&x.name).unwrap()).collect();
    for k in 0..12000{
        let len=(rng(&mut r)%65)as usize;
        let initial:Vec<_>=(0..len).map(|_|{
            if rng(&mut r)%7==0{None}else{
                let item=items[(rng(&mut r)%items.len()as u64)as usize];
                let count=if k%3==0{((rng(&mut r)%5)+1)as u8}else{((rng(&mut r)%64)+1)as u8};stack(item,count)
            }
        }).collect();
        let mut a=Inventory::from_slots(&p,&initial).unwrap();let mut b=a.clone();let before=a.clone();
        let expect=oracle(initial,&p,p.recipe_by_name("wide:r").unwrap());
        let ra=a.craft_named_path(&p,"wide:r",CraftPath::Scan);
        let rb=b.craft_named_path(&p,"wide:r",CraftPath::Indexed);assert_eq!(ra,rb);assert_eq!(a,b);
        match expect{Ok(slots)=>{assert!(ra.is_ok());assert_eq!(ra.unwrap().consumed,27);assert_eq!(ra.unwrap().count,4);
            for(i,s)in slots.iter().enumerate(){assert_eq!(a.get_slot(&p,i),Ok(*s));}},
            Err(e)=>{assert_eq!(ra,Err(e));assert_eq!(a,before);}
        }
    }
}
