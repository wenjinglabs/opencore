// SPDX-License-Identifier: Apache-2.0
//! Compile/link only actual old and candidate original renderer over same
//! durable CPU owner and synthetic owned directory fd; never invoked on
//! physical phone or actual user data.
include!("modules.rs");
use std::os::fd::FromRawFd;
#[unsafe(no_mangle)]
pub unsafe extern "C" fn opencore_editable_packed_compile_probe(parent:i32,create:i32,packed:i32)->i32{
    if parent<0||!(0..=1).contains(&create)||!(0..=1).contains(&packed){return -1}
    let dir=unsafe{std::fs::File::from_raw_fd(parent)};
    let Ok(reg)=owner::Registry::new(&section_play::ORIGINAL)else{return -2};
    let Ok(frame)=section_play::Frame::new(owner::Key{x:-1,z:-1},1,0)else{return -3};
    let ol=owner::Limits{max_owned_payloads:19,max_owned_payload_bytes:18*owner::HOT_BYTES+owner::codec::MAX_BYTES};
    let Ok(dl)=generator::saveable_limits(delta::MAX_ENTRIES)else{return -4};
    let id=*b"OC_PACKED_DEMO01";let pose=[8.5,1.01,8.5];
    let s=if create==1{durable::DurableSession::create(dir,&reg,frame,ol,dl,2027,id,pose)}else{durable::DurableSession::open(dir,&reg,frame,ol,dl,2027,id,pose)};
    let Ok(mut s)=s else{return -5};
    if s.movement(0.,0.,0.,0.,0.5,false).is_err()||s.select(7).is_err(){return -6}
    let i=s.info();if s.edit_ray(i.live_revision,2).is_err(){return -7}
    let i=s.info();if s.save(i.live_revision,i.last_verified_digest).is_err(){return -8}
    let limits=renderer::Limits{max_sections:9,max_cache_entries:9,max_cached_bytes:2*1024*1024,max_scratch_vertices:mesh::MAX_SECTION_VERTICES};
    let success=if packed==1{
        let Ok(p)=compact_mesh::Palette::new(&reg)else{return -9};
        let Ok(mut r)=compact_renderer::SectionRenderer::new(limits,&p)else{return -10};
        let draw=r.draw(s.game(),&p,160,120).is_ok();let destroy=r.destroy().is_ok();draw&&destroy
    }else{
        let Ok(p)=mesh::Palette::new(&reg)else{return -11};
        let Ok(mut r)=renderer::SectionRenderer::new(limits)else{return -12};
        let draw=r.draw(s.game(),&p,160,120).is_ok();let destroy=r.destroy().is_ok();draw&&destroy
    };
    i32::from(success&&s.try_close().is_ok())
}
