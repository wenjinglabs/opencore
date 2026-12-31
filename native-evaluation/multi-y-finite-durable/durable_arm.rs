// SPDX-License-Identifier: Apache-2.0
// Link-only isolated actual store probe, not a production JNI API. Caller
// must supply owned ordinary trusted private framework directory fd.
#[unsafe(no_mangle)]pub unsafe extern "C" fn finite_pair_durable_probe(fd:i32)->i64{
 use std::{fs::File,os::fd::FromRawFd};
 use crate::{manifest,crafting::{Inventory,Stack},owner::{Registry,BudgetLimits,HOT_BYTES,WIRE_BYTES},generator,original::Center,pair_durable::Durable};
 if fd<0{return -1}let parent=unsafe{File::from_raw_fd(fd)};
 let Ok(p)=manifest::assemble(&[include_str!("native-mod-manifest/samples/native-demo.nmod")])else{return -2};
 let Some(slate)=p.item_by_name("native_demo:slate_chunk")else{return -3};
 let Some(amber)=p.item_by_name("native_demo:amber_tile")else{return -4};
 let Ok(inv)=Inventory::from_slots(&p,&[Some(Stack{item:slate,count:2}),None])else{return -5};
 let mut lines=crate::adapter::ORIGINAL.to_vec();lines.push(crate::materials::UNSUPPORTED);
 let Ok(reg)=Registry::new(&lines)else{return -6};
 let budget=BudgetLimits{bytes:36*HOT_BYTES+3*WIRE_BYTES,slots:39,jobs:2};let limits=generator::limits(32).unwrap();
 let Ok(mut d)=Durable::create(parent,&p,&reg,41,*b"finite-world-v2!",Center{x:-1,layer:-2,z:-1},[8.2,16.001,12.2],budget,limits,inv)else{return -7};
 if d.craft_named(d.horizon(),"native_demo:make_amber_tile").is_err(){return -8}
 if d.look(d.horizon(),-std::f32::consts::FRAC_PI_2,d.game().pose()[4]+0.9).is_err(){return -9}
 let Ok(Some(_))=d.place_ray(d.horizon(),amber)else{return -10};
 let i=d.info();let Ok(s)=d.save(i.finite.horizon,i.operation,i.prior_digest)else{return -11};
 let i=d.info();if d.close(i.finite.horizon,i.operation).is_err(){return -12}
 i64::try_from(s.generation).unwrap_or(-13)
}
