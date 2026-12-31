// SPDX-License-Identifier: Apache-2.0
// Link-only bounded actual original pack probe; no JNI/production export.
use crate::{manifest,crafting::{Inventory,Stack},finite::Session,owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES},generator,pair,original::Center};
#[unsafe(no_mangle)]pub extern "C" fn multi_y_finite_pair_probe()->i64{
 let demo=include_str!("native-mod-manifest/samples/native-demo.nmod");
 let Ok(p)=manifest::assemble(&[demo])else{return -1};
 let Some(slate)=p.item_by_name("native_demo:slate_chunk")else{return -2};
 let Some(amber)=p.item_by_name("native_demo:amber_tile")else{return -3};
 let Ok(inv)=Inventory::from_slots(&p,&[Some(Stack{item:slate,count:2}),None])else{return -4};
 let mut lines=crate::adapter::ORIGINAL.to_vec();lines.push(crate::materials::UNSUPPORTED);
 let Ok(reg)=Registry::new(&lines)else{return -5};let b=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};
 let l=generator::limits(32).unwrap();let c=Center{x:-1,layer:-2,z:-1};let f=[8.2,16.001,12.2];let w=*b"finite-world-v2!";
 let Ok(mut s)=Session::new(&p,&reg,41,w,c,f,b,l,inv)else{return -6};
 if s.craft_named(s.horizon(),"native_demo:make_amber_tile").is_err(){return -7}
 if s.look(s.horizon(),-std::f32::consts::FRAC_PI_2,s.game().pose()[4]+0.9).is_err(){return -8}
 let Ok(Some(edit))=s.place_ray(s.horizon(),amber)else{return -9};
 let Ok((wire,_))=s.snapshot(s.horizon())else{return -10};
 let Ok(info)=pair::validate(&p,&reg,41,w,l,&wire)else{return -11};
 let Ok(q)=Session::load(&p,&reg,41,w,c,f,b,l,&wire)else{return -12};
 if q.snapshot(q.horizon()).map(|x|x.0)!=Ok(wire)||edit.remaining!=0{return -13}
 i64::try_from(info.generation).unwrap_or(-14)
}
