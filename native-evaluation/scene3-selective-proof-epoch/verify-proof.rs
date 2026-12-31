// SPDX-License-Identifier: Apache-2.0
// Actual independent proof guard and counted-build test, appended only to
// specially instrumented generated B module. No normal build/test hooks.
pub(crate) fn directed_proof_check(r:&crate::owner::Registry){
 use crate::{fixtures,owner::Shape};
 let f=Frame::new(Shape::new(1,2).unwrap(),-1,-1,-2).unwrap();
 let mut o=fixtures::load(r,f,|x,y,z|fixtures::shape("vertical",17,x,y,z));
 let foreign=fixtures::load(r,f,|x,y,z|fixtures::shape("vertical",17,x,y,z));
 fn key(o:&PayloadOwner<'_>)->ProofKey{ProofKey{owner_id:o.entry(o.frame().keys().next().unwrap()).unwrap().owner_id,epoch:o.epoch(),frame:o.frame()}}
 let b=RenderBudget{vertex_limit:16384,proof_scratch_bytes:393216,diagnostic_scratch_bytes:393216,diagnostic_old_new_gpu_bytes:786432,cache_cpu_bytes:512*1024,cache_gpu_bytes:2*1024*1024,attachment_bytes:307200};
 let surf=Surface{width:160,height:120};let mut p=Presenter::new(r,surf,b).unwrap();
 fn check(p:&mut Presenter,o:&PayloadOwner<'_>,label:&str)->(usize,usize){
  let current=key(o);
  let same=p.proof.as_ref().is_some_and(|x|x.key==current);
  let expected=if same{0}else{o.frame().keys().filter(|&k|{
   let sig=mesh3::signature(o,&p.palette,k).unwrap();
   p.proof.as_ref().is_some_and(|prior|prior.key.owner_id==current.owner_id&&prior.key.epoch<current.epoch&&prior.rows.iter().flatten().any(|r|r.key==k&&r.sig==sig))
  }).count()};
  crate::proof_metrics::reset();p.prove(o,current).unwrap();
  let (reused,built)=crate::proof_metrics::counts();
  assert_eq!((reused,built),(expected,if same{0}else{18-expected}),"{label}");
  let q=p.proof.as_ref().unwrap();assert_eq!(q.key,current);
  let mut total=0;
  for(i,k)in o.frame().keys().enumerate(){let row=q.rows[i].as_ref().unwrap();
   assert_eq!((row.key,row.sig),(k,mesh3::signature(o,&p.palette,k).unwrap()));
   let(v,st,_)=crate::reference::section(o,k);assert_eq!(v.len(),st.known_faces as usize*6);assert_eq!(row.bytes,v.len()*24);total+=row.bytes;
  }
  assert_eq!(q.total,total);
  println!("ACTUAL_PROOF,{label},epoch={},reused={reused},built={built},bytes={total}",o.epoch());
  (reused,built)
 }
 assert_eq!(check(&mut p,&o,"initial"),(0,18));assert_eq!(check(&mut p,&o,"same_epoch"),(0,0));
 assert_eq!(check(&mut p,&foreign,"foreign_same_frame"),(0,18));assert_eq!(check(&mut p,&o,"original_again"),(0,18));
 // Center of 3x2x3 has four horizontal neighbors and one Y neighbor.
 // All six complete signatures mentioning the changed stamp must rebuild.
 let k=Key{x:-1,y:-2,z:-1};let v=o.view(k).unwrap();let old=v.cells[0];let stamp=v.stamp;
 let ids=fixtures::ids(r);let next=if old==ids[0]{1}else{0};
 o.edit(stamp,0,old,o.bound_line(crate::materials::ORIGINAL[next]).unwrap()).unwrap();
 assert_eq!(check(&mut p,&o,"center_edit"),(12,6));
 let s=o.entry(k).unwrap();let exact=o.snapshot(s).unwrap();o.acknowledge_saved(s,exact.bytes()).unwrap();
 assert_eq!(check(&mut p,&o,"exact_metadata_ack"),(12,6));
 let s=o.entry(k).unwrap();o.set_pin(s,true).unwrap();
 assert_eq!(check(&mut p,&o,"pin_metadata"),(12,6));
 let s=o.entry(k).unwrap();o.set_pin(s,false).unwrap();
 assert_eq!(check(&mut p,&o,"unpin_metadata"),(12,6));
 // Corner edit invalidates self and only three in-window neighbors.
 let corner=f.keys().next().unwrap();let v=o.view(corner).unwrap();let raw=v.cells[4095];let stamp=v.stamp;
 let next=if raw==ids[0]{1}else{0};o.edit(stamp,4095,raw,o.bound_line(crate::materials::ORIGINAL[next]).unwrap()).unwrap();
 assert_eq!(check(&mut p,&o,"corner_edit"),(14,4));
 let s=o.entry(corner).unwrap();let exact=o.snapshot(s).unwrap();o.acknowledge_saved(s,exact.bytes()).unwrap();
 assert_eq!(check(&mut p,&o,"corner_ack"),(14,4));
 // Several actual committed changes may occur between proof requests.
 // Reverting raw cells to original does NOT revert their epoch/stamp.
 let old_epoch=o.epoch();let v=o.view(k).unwrap();let old=v.cells[1000];let st=v.stamp;
 let raw=if old==ids[0]{ids[1]}else{ids[0]};
 let line=if raw==ids[0]{crate::materials::ORIGINAL[0]}else{crate::materials::ORIGINAL[1]};
 let st=o.edit(st,1000,old,o.bound_line(line).unwrap()).unwrap();
 let oldline=r.canonical(r.from_raw(old).unwrap()).unwrap();
 o.edit(st,1000,raw,o.bound_line(oldline).unwrap()).unwrap();
 let v=o.view(corner).unwrap();let prior=v.cells[100];let st=v.stamp;
 let other=if prior==ids[0]{1}else{0};
 o.edit(st,100,prior,o.bound_line(crate::materials::ORIGINAL[other]).unwrap()).unwrap();
 assert_eq!(o.epoch(),old_epoch+3);
 let (reuse,build)=check(&mut p,&o,"multi_epoch_revert_and_edit");assert!(reuse>0&&build>=6&&reuse+build==18);
 for key in [k,corner]{let st=o.entry(key).unwrap();let snap=o.snapshot(st).unwrap();o.acknowledge_saved(st,snap.bytes()).unwrap();}
 let (reuse,build)=check(&mut p,&o,"multi_epoch_ack");assert!(reuse>0&&build>=6&&reuse+build==18);
 let epoch=o.epoch();let st=o.entry(k).unwrap();assert_eq!(o.set_pin(st,false).unwrap(),st);assert_eq!(o.epoch(),epoch);
 assert_eq!(check(&mut p,&o,"no_op_pin"),(0,0));
 // Signed horizontal shift of radius1 changes a missing/present neighbor
 // on both old retained columns, so no row is eligible despite overlap.
 let target=Frame::new(Shape::new(1,2).unwrap(),0,-1,-2).unwrap();
 for commit in [false,true]{
  let t=o.begin(target).unwrap();let incoming=o.incoming(t).unwrap().to_vec();
  for k in incoming{let raw=fixtures::section(r,k,|x,y,z|fixtures::shape("vertical",29,x,y,z));o.stage(t,k,raw.bytes()).unwrap();}
  assert_eq!(check(&mut p,&o,"staged_committed_only"),(0,0));
  if commit{o.commit(t).unwrap();assert_eq!(check(&mut p,&o,"committed_overlap"),(0,18));}
  else{o.cancel(t).unwrap();assert_eq!(check(&mut p,&o,"cancel"),(0,0));}
 }
 // Actual different frame/epoch no partial publication on forged private
 // key (normal callers never get to supply this key).
 let prior=p.proof.as_ref().unwrap().key;
 let bad=ProofKey{epoch:prior.epoch+1,..prior};assert_eq!(p.prove(&o,bad),Err(RenderError::Mesh));assert_eq!(p.proof.as_ref().unwrap().key,prior);
 p.close().unwrap();

 // Real late changed-row cap failure: old all-air proof fits six vertices;
 // then a solid at last section interior requires36. Old proof, row stamps,
 // total and counters remain exact after some previously completed reuse.
 let mut tiny=fixtures::load(r,f,|_,_,_|0);
 let mut q=Presenter::new(r,surf,RenderBudget{vertex_limit:6,..b}).unwrap();
 assert_eq!(check(&mut q,&tiny,"tiny_initial"),(0,18));
 let prior=q.proof.as_ref().unwrap().key;let old_rows=q.proof.as_ref().unwrap().rows;let proofs=q.counters.proofs;
 let late=f.keys().last().unwrap();let v=tiny.view(late).unwrap();let s=v.stamp;let raw=v.cells[7+16*7+256*7];
 tiny.edit(s,7+16*7+256*7,raw,tiny.bound_line(crate::materials::ORIGINAL[1]).unwrap()).unwrap();
 crate::proof_metrics::reset();
 assert_eq!(q.prove(&tiny,key(&tiny)),Err(RenderError::Mesh));let (reused,built)=crate::proof_metrics::counts();
 assert!(reused>0&&built>0);
 let after=q.proof.as_ref().unwrap();assert_eq!(after.key,prior);assert_eq!(after.total,0);assert_eq!(q.counters.proofs,proofs);
 for(a,b)in after.rows.iter().zip(old_rows.iter()){let a=a.as_ref().unwrap();let b=b.as_ref().unwrap();assert_eq!((a.key,a.sig,a.bytes),(b.key,b.sig,b.bytes));}
 assert!(q.front.is_none());q.close().unwrap();println!("PASS late cap failure after {reused} reused/{built} attempted builds preserves prior proof exactly");
}
