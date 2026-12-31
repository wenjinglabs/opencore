// SPDX-License-Identifier: Apache-2.0
use crate::{core::*,ffi::*,world::*};
fn id(v:u8)->StateId{StateId::from_byte(v).unwrap()}
fn side(o:Origin,cells:Vec<StateId>)->Vec<u8>{StateSection::new(o,cells).unwrap().save()}
#[test]fn safe_core_exact_states_and_mesh_invalidation(){
    let mut c=TypedCore::new(2,1).unwrap();
    assert_eq!(c.get([-1,1,1]),Ok(None));c.insert_uniform([-16,0,0],0).unwrap();
    c.insert_uniform([0,0,0],2).unwrap();assert_eq!(c.get([1,1,1]),Ok(Some(id(2))));
    assert_eq!(c.edit([-1,1,1],999),Err(CoreError::InvalidState));
    assert_eq!(c.edit([-1,1,1],3),Ok(true));assert_eq!(c.edit([-1,1,1],3),Ok(false));
    let info=c.build_mesh([-16,0,0],MeshMode::Greedy).unwrap();assert_eq!(info.quad_count,6);
    assert_eq!(c.mesh_quads().unwrap().len(),6);assert_eq!(c.mesh_info(),Ok(info));
    assert!(c.section_view([-16,0,0]).unwrap().is_some());
    assert_eq!(c.edit([1,1,1],3),Err(CoreError::World(Error::DenseBudget)));
    assert_eq!(c.mesh_info(),Ok(info));assert_eq!(c.edit([-1,1,1],3),Ok(false));assert_eq!(c.mesh_info(),Ok(info));
    c.edit([-1,1,1],40).unwrap();assert_eq!(c.mesh_info(),Err(CoreError::NoMesh));
    assert!(matches!(c.build_raw([-16,0,0],1),Err(CoreError::Unsupported(_))));
    assert_eq!(c.mesh_quad(0),Err(CoreError::NoMesh));
    c.edit([-1,1,1],3).unwrap();c.build_raw([-16,0,0],0).unwrap();
    assert_eq!(c.build_raw([-16,0,0],100),Err(CoreError::InvalidMode));assert_eq!(c.mesh_info(),Err(CoreError::NoMesh));
    assert_eq!(c.get([-1,1,1]),Ok(Some(id(3))));
}
#[test]fn safe_core_snapshot_and_mcsr_atomicity(){
    let cells:Vec<_>=(0..4096).map(|i|id((i%72)as u8)).collect();
    let bytes=side([-16,96,-32],cells);
    let mut c=TypedCore::new(2,1).unwrap();c.import_mcsr(&bytes).unwrap();
    assert_eq!(c.export_mcsr([-16,96,-32]).unwrap(),bytes);
    assert_eq!(c.import_mcsr(&bytes),Err(CoreError::World(Error::Duplicate)));
    assert!(matches!(c.build_raw([-16,96,-32],0),Err(CoreError::Unsupported(_))));
    let saved=c.snapshot().unwrap();let rev=c.revision();
    let mut bad=saved.clone();bad[13]^=1;assert!(c.restore_snapshot(&bad).is_err());assert_eq!(c.revision(),rev);
    assert_eq!(c.snapshot().unwrap(),saved);
    let mut second=TypedCore::new(2,1).unwrap();second.restore_snapshot(&saved).unwrap();
    assert_eq!(second.export_mcsr([-16,96,-32]).unwrap(),bytes);
    let mut too_small=TypedCore::new(1,0).unwrap();assert!(too_small.restore_snapshot(&saved).is_err());assert_eq!(too_small.memory().sections,0);
}
fn ok(r:Reply)->u64{assert_eq!(r.status,0);assert_eq!(r.reserved,0);r.value}
fn err(r:Reply,s:Status){assert_eq!(r.status,s.code());assert_eq!(r.value,0);assert_eq!(r.reserved,0)}
fn download(h:u64,n:usize)->Vec<u8>{
    let mut out=Vec::new();for i in (0..n).step_by(64){
        let b=tc_read_transfer(h,i as u32);assert_eq!(b.status,0);
        let count=(n-i).min(64);assert_eq!(b.len as usize,count);assert!(b.data[count..].iter().all(|&x|x==0));
        out.extend_from_slice(&b.data[..count]);
    }
    let eof=tc_read_transfer(h,n as u32);assert_eq!(eof.status,0);assert_eq!(eof.len,0);assert_eq!(eof.data,[0;64]);
    assert_eq!(tc_read_transfer(h,n as u32+1).status,Status::Range.code());
    assert_eq!(ok(tc_clear_transfer(h)),1);out
}
fn upload(h:u64,kind:u32,data:&[u8]){
    assert_eq!(ok(tc_begin_upload(h,kind,data.len()as u32)),data.len()as u64);
    err(tc_finish_upload(h),Status::Incomplete);
    err(tc_upload_chunk(h,InputChunk{len:65,reserved:0,data:[0;64]}),Status::InvalidArgument);
    err(tc_upload_chunk(h,InputChunk{len:1,reserved:1,data:[0;64]}),Status::InvalidArgument);
    let mut n=0;
    for part in data.chunks(64){
        let mut write=InputChunk{len:part.len()as u32,reserved:0,data:[0;64]};
        write.data[..part.len()].copy_from_slice(part);n+=part.len();
        assert_eq!(ok(tc_upload_chunk(h,write)),n as u64);
    }
    err(tc_upload_chunk(h,InputChunk{len:1,reserved:0,data:[0;64]}),Status::Length);
}
#[test]fn pointer_free_ffi_full_lifecycle_and_global_staging(){
    assert_eq!(tc_abi_version(),1);
    assert_eq!(ok(tc_total_staged_bytes()),0);
    err(tc_get(0,0,0,0),Status::NoHandle);
    err(tc_new(4097,0),Status::SectionBudget);
    let h=ok(tc_new(2,1));let h2=ok(tc_new(2,1));
    err(tc_get(h,0,0,0),Status::Missing);ok(tc_insert_uniform(h,[0;3][0],0,0,0));
    err(tc_insert_uniform(h,0,0,0,1),Status::Duplicate);
    assert_eq!(ok(tc_edit(h,5,5,5,3)),1);assert_eq!(ok(tc_get(h,5,5,5)),3);
    assert_eq!(ok(tc_edit(h,5,5,5,3)),0);
    let m=tc_build_mesh(h,0,0,0,0);assert_eq!((m.status,m.quad_count,m.deferred_count),(0,6,0));
    let out=tc_mesh_chunk(h,0);assert_eq!(out.len,48);assert_eq!(out.status,0);
    for i in 0..6{let q=ok(tc_mesh_quad(h,i));assert_eq!(&q.to_le_bytes(),&out.data[i as usize*8..i as usize*8+8]);}
    assert_eq!(tc_mesh_chunk(h,6).len,0);assert_eq!(tc_mesh_chunk(h,7).status,Status::Range.code());
    err(tc_mesh_deferred_row(h,6,0),Status::Range);err(tc_mesh_quad(h,u32::MAX),Status::Range);
    err(tc_edit(h,5,5,5,u32::MAX),Status::State);assert_eq!(tc_mesh_info(h),m);
    assert_eq!(ok(tc_prepare_mcsr(h,0,0,0)),SECTION_BYTES as u64);
    err(tc_edit(h,5,5,5,2),Status::Busy);
    assert_eq!(tc_build_mesh(h,0,0,0,1).status,Status::Busy.code());assert_eq!(tc_mesh_info(h).status,Status::NoMesh.code());
    let mcsr=download(h,SECTION_BYTES);
    upload(h2,1,&mcsr);err(tc_insert_uniform(h2,16,0,0,0),Status::Busy);
    ok(tc_finish_upload(h2));assert_eq!(ok(tc_get(h2,5,5,5)),3);
    assert_eq!(ok(tc_prepare_mcsr(h2,0,0,0)),SECTION_BYTES as u64);assert_eq!(download(h2,SECTION_BYTES),mcsr);
    upload(h2,1,&mcsr);err(tc_finish_upload(h2),Status::Duplicate);
    let n=ok(tc_prepare_snapshot(h,))as usize;let snapshot=download(h,n);
    ok(tc_edit(h2,5,5,5,40));let unsupported=tc_build_mesh(h2,0,0,0,1);
    assert_eq!(unsupported.status,Status::Unsupported.code());assert_eq!(unsupported.unsupported_state,40);assert_eq!(unsupported.local,[5,5,5]);
    let mut bad=snapshot.clone();bad[13]^=1;upload(h2,2,&bad);
    err(tc_finish_upload(h2),Status::Checksum);assert_eq!(ok(tc_get(h2,5,5,5)),40);
    upload(h2,2,&snapshot);ok(tc_finish_upload(h2));assert_eq!(ok(tc_get(h2,5,5,5)),3);
    assert_eq!(tc_mesh_info(h2).status,Status::NoMesh.code());
    let h3=ok(tc_new(4096,4096));let h4=ok(tc_new(4096,4096));err(tc_new(0,0),Status::HandleLimit);
    let max=16+4096*(13+4096);
    ok(tc_begin_upload(h3,2,max));assert!(ok(tc_staged_bytes(h3))>=max as u64);
    err(tc_begin_upload(h4,2,max),Status::TransferBudget);
    assert!(ok(tc_total_staged_bytes())<=tc_staged_limit());
    ok(tc_free(h3));err(tc_finish_upload(h3),Status::NoHandle);err(tc_free(h3),Status::NoHandle);
    let h5=ok(tc_new(0,0));assert_ne!(h3,h5);err(tc_get(h3,0,0,0),Status::NoHandle);
    ok(tc_begin_upload(h4,2,max));assert!(ok(tc_total_staged_bytes())>=max as u64);
    ok(tc_free(h4));ok(tc_free(h5));ok(tc_free(h2));ok(tc_free(h));assert_eq!(ok(tc_total_staged_bytes()),0);
}
