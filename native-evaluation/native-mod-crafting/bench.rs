// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
#[path="../native-mod-manifest/manifest.rs"]mod manifest;
mod crafting;
use manifest::{Pack,BoundItem,assemble};
use crafting::*;
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1000000000+t.ns as u64}
fn stack(item:BoundItem,count:u8)->Option<Stack>{Some(Stack{item,count})}
fn wide_pack()->Pack{
    let mut text="NMOD1\twide\t1.0.0\nitem\twide:out\t64\tplain\nitem\twide:filler\t64\tplain\n".to_owned();
    for i in 0..9{text.push_str(&format!("item\twide:i{i}\t64\tplain\n"));}
    text.push_str("recipe\twide:r\tshapeless\twide:out\t4");
    for i in 0..9{text.push_str(&format!("\twide:i{i}=3"));}
    text.push('\n');assemble(&[&text]).unwrap()
}
struct M{cpu:u64,wall:u128,result:Result<CraftResult,Error>,inventory:Inventory}
#[inline(never)]fn timed(base:&Inventory,pack:&Pack,recipe:&str,path:CraftPath,reps:usize)->M{
    let mut inventory=base.clone();let mut result=Err(Error::NoRecipe);
    let t=cpu();let wall=Instant::now();
    for _ in 0..reps{
        inventory=black_box(base).clone();
        result=inventory.craft_named_path(black_box(pack),black_box(recipe),path);
        black_box(&inventory);black_box(&result);
    }
    M{cpu:cpu()-t,wall:wall.elapsed().as_nanos(),result,inventory}
}
fn main(){
    let small=assemble(&[include_str!("../native-mod-manifest/samples/native-demo.nmod")]).unwrap();
    let wide=wide_pack();
    let a=small.item_by_name("native_demo:amber_tile").unwrap();let s=small.item_by_name("native_demo:slate_chunk").unwrap();
    let filler=wide.item_by_name("wide:filler").unwrap();let output=wide.item_by_name("wide:out").unwrap();
    println!("case,round,order,reps,a_scan_cpu_ns,b_index_cpu_ns,a_wall_ns,b_wall_ns,object_bytes,plan_stack_bytes,index_extra_bytes,result,output_count,consumed,digest");
    for name in ["single_early","single_late","single_full_output","nine_early","nine_spread","nine_split","nine_partial","nine_full_output"]{
        let mut slots=[None;64];
        let (pack,recipe)=if name.starts_with("single"){
            match name{
                "single_early"=>{slots[0]=stack(s,64);slots[1]=stack(a,1);}
                "single_late"=>{slots.fill(stack(a,32));slots[63]=stack(s,2);}
                "single_full_output"=>slots.fill(stack(s,64)),
                _=>unreachable!()
            }(&small,"native_demo:make_amber_tile")
        }else{
            slots.fill(stack(filler,64));
            match name{
                "nine_early"=>{for i in 0..9{slots[i]=stack(wide.item_by_name(&format!("wide:i{i}")).unwrap(),6);}slots[9]=stack(output,1);}
                "nine_spread"=>{for i in 0..9{slots[7*i+6]=stack(wide.item_by_name(&format!("wide:i{i}")).unwrap(),3);}}
                "nine_split"=>{for i in 0..9{let k=wide.item_by_name(&format!("wide:i{i}")).unwrap();for j in 0..3{slots[i+18*j+4]=stack(k,1);}}}
                "nine_partial"=>{for i in 0..8{slots[7*i+6]=stack(wide.item_by_name(&format!("wide:i{i}")).unwrap(),3);}}
                "nine_full_output"=>{for i in 0..9{slots[7*i+6]=stack(wide.item_by_name(&format!("wide:i{i}")).unwrap(),64);}}
                _=>unreachable!()
            }(&wide,"wide:r")
        };
        let base=Inventory::from_slots(pack,&slots).unwrap();
        let mut expected=base.clone();let expect_result=expected.craft_named_path(pack,recipe,CraftPath::Scan);
        let mut candidate=base.clone();assert_eq!(candidate.craft_named_path(pack,recipe,CraftPath::Indexed),expect_result);assert_eq!(candidate,expected);
        let digest=expected.save().iter().fold(0u64,|h,&b|h.wrapping_mul(16777619)^b as u64);
        for i in 0..18{
            let reps=4096;
            let (a,b)=if i%2==0{(timed(&base,pack,recipe,CraftPath::Scan,reps),timed(&base,pack,recipe,CraftPath::Indexed,reps))}
                else{let b=timed(&base,pack,recipe,CraftPath::Indexed,reps);let a=timed(&base,pack,recipe,CraftPath::Scan,reps);(a,b)};
            assert_eq!(a.result,expect_result);assert_eq!(b.result,expect_result);assert_eq!(a.inventory,expected);assert_eq!(b.inventory,expected);
            let (res,output,consumed)=match expect_result{Ok(c)=>("ok",c.count,c.consumed),Err(Error::NoRoom)=>("no_room",0,0),Err(Error::Insufficient)=>("insufficient",0,0),_=>panic!()};
            println!("{name},{i},{},{reps},{},{},{},{},{},{},{},{res},{output},{consumed},{digest}",
                if i%2==0{"AB"}else{"BA"},a.cpu,b.cpu,a.wall,b.wall,Inventory::object_bytes(),Inventory::slot_array_bytes(),9*8);
        }
    }
}
