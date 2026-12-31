// SPDX-License-Identifier: Apache-2.0
//! Compile/link only synthetic probe, NOT a production API or invoked on
//! any physical device. Caller would need owned trusted synthetic dirfd
//! and actual current EGL context. No user files or paths supplied.
include!("modules.rs");
#[path="../streaming-playable-host/mesh.rs"]mod mesh;
#[path="../streaming-playable-host/renderer.rs"]mod renderer;
use std::os::fd::FromRawFd;
#[unsafe(no_mangle)]
pub unsafe extern "C" fn opencore_durable_edit_compile_probe(parent:i32,create:i32,confirm_recovery:i32,generation:u64)->i32{
    if parent<0||!(0..=1).contains(&create)||generation==0{return -1}
    let dir=unsafe{std::fs::File::from_raw_fd(parent)};
    let Ok(reg)=owner::Registry::new(&section_play::ORIGINAL)else{return -2};
    let center=owner::Key{x:-1,z:-1};let Ok(frame)=section_play::Frame::new(center,1,0)else{return -3};
    let ol=owner::Limits{max_owned_payloads:19,max_owned_payload_bytes:18*owner::HOT_BYTES+owner::codec::MAX_BYTES};
    let Ok(dl)=generator::saveable_limits(64)else{return -4};
    let cpu=if create==1{durable::DurableSession::create(dir,&reg,frame,ol,dl,2027,[0x53;16],[15.5,1.01,13.5])}
        else{durable::DurableSession::open(dir,&reg,frame,ol,dl,2027,[0x53;16],[15.5,1.01,13.5])};
    let Ok(cpu)=cpu else{return -5};let Ok(mut rt)=durable::recovery::Runtime::new(cpu)else{return -6};
    if rt.attach(generation).is_err(){return -7}
    if rt.movement(0.,0.,0.,std::f32::consts::FRAC_PI_2,-0.24,false).is_err()||rt.select(7).is_err(){return -8}
    let info=rt.info();if rt.edit_ray(info.live_revision,2).is_err(){return -9}
    let info=rt.info();
    if rt.save(info.live_revision,info.last_verified_digest).is_err(){
        // Exact explicit confirmed recovery branch only if unresolved.
        if confirm_recovery==1{
            let Ok(token)=rt.prepare_recovery_abandon()else{return -10};
            if rt.release(generation).is_err(){return -11}
            return i32::from(rt.abandon_for_recovery(token,true).is_ok());
        }return -12
    }
    let drawn=rt.draw(generation,160,120).is_ok();let released=rt.release(generation).is_ok();
    i32::from(drawn&&released&&rt.try_close().is_ok())
}
