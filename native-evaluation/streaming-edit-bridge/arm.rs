// SPDX-License-Identifier: Apache-2.0
//! Actual source bridge + GLES compile/link probe, not executed on device.
include!("modules.rs");
#[path="../streaming-playable-host/mesh.rs"]mod mesh;
#[path="../streaming-playable-host/renderer.rs"]mod renderer;
#[unsafe(no_mangle)]pub extern "C" fn opencore_edit_bridge_compile_probe(seed:i32)->i32{
    let Ok(reg)=owner::Registry::new(&section_play::ORIGINAL)else{return -1};
    let center=owner::Key{x:-1,z:-1};let Ok(f)=section_play::Frame::new(center,1,0)else{return -2};
    let limits=owner::Limits{max_owned_payloads:19,max_owned_payload_bytes:18*owner::HOT_BYTES+owner::codec::MAX_BYTES};
    let Ok(dl)=generator::saveable_limits(64)else{return -3};
    let Ok(mut s)=section_play::Session::<true>::create(&reg,f,limits,dl,seed,[0x53;16],[8.5,1.01,8.5])else{return -4};
    if s.movement(0.,0.,0.,0.,1.3,false).is_err(){return -5}
    let Ok(Some(edit))=s.edit_ray(1,1)else{return -6};
    if edit.after!=0||s.verify_resident().is_err(){return -7}
    let Ok(plan)=s.prepare_save(edit.delta_revision)else{return -8};
    if s.save_ack_memory_bound(&plan,plan.bytes().len()).is_err(){return -9}
    if s.move_window(owner::Key{x:0,z:-1},section_play::MoveMode::KeepPose)!=Err(section_play::Error::Dirty){return -10}
    // No synthetic acknowledgment in this link; no physical durability claim.
    let Ok(p)=mesh::Palette::new(&reg)else{return -11};
    let lim=renderer::Limits{max_sections:9,max_cache_entries:9,max_cached_bytes:2*1024*1024,max_scratch_vertices:mesh::MAX_SECTION_VERTICES};
    let Ok(mut r)=renderer::SectionRenderer::new(lim)else{return -12};
    let drawn=r.draw(&s,&p,160,120).is_ok();let cleaned=r.destroy().is_ok();
    i32::from(drawn&&cleaned)
}
