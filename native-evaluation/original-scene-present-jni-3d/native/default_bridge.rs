// SPDX-License-Identifier: Apache-2.0
// Generated child in the exact single scene bridge. A lease over the
// caller's actual current EGL default surface, NOT a screen/display claim.
use crate::presenter::{DefaultSurface,SwapReceipt,SwapCounters,SwapError};
const NO_SURFACE:i32=-16;const CONFIG:i32=-17;const PRESENT_INFO_LEN:usize=132;
#[derive(Clone,Copy)]struct DefaultInfo{serial:i64,config:i32,size:Surface,counters:SwapCounters,receipt:Option<SwapReceipt>}
fn se(e:SwapError)->i32{match e{
 SwapError::Copy(e)=>ec(e),SwapError::Surface|SwapError::Retired=>NO_SURFACE,
 SwapError::Config=>CONFIG,SwapError::Size=>BAD,SwapError::Fault=>FAULT,
 SwapError::Gl|SwapError::Egl(_)=>UNCERTAIN,SwapError::Overflow=>INTERNAL,
}}
fn default_ambiguous(e:SwapError)->bool{matches!(e,SwapError::Gl|SwapError::Egl(_)|SwapError::Copy(CopyError::Gl|CopyError::SourceAttachment|CopyError::TargetAttachment))}
fn default_fault(a:&mut Active,gl:&mut Gl){
 if let Some(m)=a.default.as_mut(){m.receipt=None;}copy_fault(a,gl);
}
fn acquire_default(s:i64,g:i64,w:i32,h:i32)->R<i64>{
 let size=Surface{width:w,height:h};if !(1..=512).contains(&w)||!(1..=512).contains(&h){return Err(BAD)}
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  if a.surface!=Some(size){return Err(BAD)}if gl.uncertain{return Err(UNCERTAIN)}
  if a.default.is_some()||gl.default.is_some(){return Err(BUSY)}
  let serial=a.next_default;let next=serial.checked_add(1).ok_or(INTERNAL)?;
  let(ctx,p)=(gl.copy_context.as_ref().ok_or(INTERNAL)?,gl.presenter.as_mut().ok_or(INTERNAL)?);
  match p.acquire_default_surface(ctx,size){
   Ok(route)=>{a.default=Some(DefaultInfo{serial,config:route.config().config_id,size,counters:route.counters(),receipt:None});gl.default=Some(route);a.next_default=next;Ok(serial)},
   Err(e)=>{snapshot_front(a,p);if default_ambiguous(e){default_fault(a,gl)}Err(se(e))}
  }
 })
}
fn swap_default(s:i64,g:i64,r:i64,sequence:i64,route_id:i64,expected_completed:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  rev(a,r)?;if gl.uncertain{return Err(UNCERTAIN)}
  let m=a.default.filter(|d|d.serial==route_id&&route_id>0).ok_or(STALE_TICKET)?;
  if u64::try_from(expected_completed)!=Ok(m.counters.completed){return Err(STALE_TICKET)}
  let next=expected_completed.checked_add(1).ok_or(INTERNAL)? as u64;
  let f=a.front.ok_or(NO_FRONT)?;
  if u64::try_from(sequence)!=Ok(f.sequence)||f.scene_revision!=a.cpu.revision()||f.owner_epoch!=a.cpu.epoch()||f.owner_id!=a.cpu.owner_id(){return Err(STALE_REV)}
  if !a.copy_ready{return Err(NO_FRONT)}
  let(ctx,p,d)=(gl.copy_context.as_ref().ok_or(INTERNAL)?,gl.presenter.as_mut().ok_or(INTERNAL)?,gl.default.as_mut().ok_or(INTERNAL)?);
  let front=p.front_copy_token(ctx,&a.cpu).map_err(ec)?;
  let t=d.token();let result=p.present_default(ctx,&a.cpu,front,d,t);
  let counters=d.counters();let last=d.last_swap(ctx,t);snapshot_front(a,p);
  let a_default=a.default.as_mut().ok_or(INTERNAL)?;a_default.counters=counters;a_default.receipt=last;
  match result{
   Ok(receipt)=>{
    let traffic=m.size.width as usize*m.size.height as usize*8;
    if last!=Some(receipt)||receipt.source!=f||receipt.surface!=m.size||receipt.surface_id==0||
       m.receipt.is_some_and(|old|old.surface_id!=receipt.surface_id)||receipt.swap_sequence!=next||
       counters.completed!=next||receipt.copy_color_read_write_bytes!=traffic{
      default_fault(a,gl);return Err(UNCERTAIN)
    }Ok(())
   },
   Err(e)=>{
    if matches!(e,SwapError::Copy(CopyError::SourceAttachment)){a.front=None;}
    if default_ambiguous(e)||counters.completed!=m.counters.completed{default_fault(a,gl);return Err(UNCERTAIN)}
    Err(se(e))
   }
  }
 })
}
fn retire_default(s:i64,g:i64,route_id:i64)->R<()>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  if gl.uncertain{return Err(UNCERTAIN)}
  if !a.default.is_some_and(|d|d.serial==route_id&&route_id>0){return Err(STALE_TICKET)}
  let(ctx,d)=(gl.copy_context.as_ref().ok_or(INTERNAL)?,gl.default.as_mut().ok_or(INTERNAL)?);
  // Metadata only. A caller must retire this opaque lease before destroying
  // or replacing its EGLSurface; this is not actual EGL teardown evidence.
  d.retire(ctx,d.token()).map_err(se)?;
  gl.default=None;a.default=None;Ok(())
 })
}
fn present_info(s:i64)->R<[i64;PRESENT_INFO_LEN]>{
 let mut state=lock()?;let a=active(&mut state,s)?;
 let mut v=[0;PRESENT_INFO_LEN];v[..INFO_LEN].copy_from_slice(&info_active(s,a)?);
 v[112]=1;
 if let Some(m)=a.default{
  v[113..118].copy_from_slice(&[1,m.serial,m.size.width.into(),m.size.height.into(),m.config.into()]);
  if let Some(sr)=m.receipt{
   let f=sr.source;
   // Only CPU/source receipt horizon, not EGL surface liveness or display.
   let current=v[108]==1&&a.fault==0&&a.front==Some(f);
   v[118..127].copy_from_slice(&[1,i64::from(current),q(sr.swap_sequence)?,q(sr.surface_id)?,q(f.sequence)?,q(f.owner_id)?,q(f.owner_epoch)?,q(f.scene_revision)?,sr.copy_color_read_write_bytes as i64]);
  }
  let c=m.counters;v[127..132].copy_from_slice(&[ct(c.requests),ct(c.blit_attempts),ct(c.swap_attempts),ct(c.completed),ct(c.refused)]);
 }
 Ok(v)
}
#[unsafe(no_mangle)]pub extern "C" fn scene3_default_acquire(s:i64,g:i64,w:i32,h:i32)->i64{scalar(||acquire_default(s,g,w,h))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_present_default(s:i64,g:i64,r:i64,seq:i64,route:i64,completed:i64)->i32{status(||swap_default(s,g,r,seq,route,completed))}
#[unsafe(no_mangle)]pub extern "C" fn scene3_default_retire(s:i64,g:i64,route:i64)->i32{status(||retire_default(s,g,route))}
#[unsafe(no_mangle)]pub unsafe extern "C" fn scene3_present_info(s:i64,d:*mut i64,n:usize)->i32{
 if d.is_null()||n!=PRESENT_INFO_LEN{return BAD}
 status(||{let v=present_info(s)?;unsafe{std::ptr::copy_nonoverlapping(v.as_ptr(),d,n)};Ok(())})
}
#[cfg(service_fault)]
#[unsafe(no_mangle)]pub extern "C" fn scene3_test_present_inject(s:i64,g:i64,route:i64,kind:i32)->i32{status(||{
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  if !a.default.is_some_and(|d|d.serial==route){return Err(STALE_TICKET)}
  if gl.uncertain{return Err(UNCERTAIN)}
  let d=gl.default.as_mut().ok_or(INTERNAL)?;
  match kind{0=>d.capture_color_for_test(),1=>d.inject_gl_after_blit(),2=>d.inject_actual_swap_error(),_=>return Err(BAD)}Ok(())
 })
})}
#[cfg(service_fault)]
#[unsafe(no_mangle)]pub unsafe extern "C" fn scene3_test_present_color(s:i64,g:i64,route:i64,ptr:*mut u8,n:usize)->i32{status(||{
 if ptr.is_null()||n!=160*120*4{return Err(BAD)}
 let mut state=lock()?;let a=active(&mut state,s)?;
 with_gl(a,g,|a,gl|{
  if !a.default.is_some_and(|d|d.serial==route&&d.receipt.is_some()){return Err(STALE_TICKET)}
  let d=gl.default.as_mut().ok_or(INTERNAL)?;let b=d.take_preswap_color().ok_or(NO_FRONT)?;
  if b.len()!=n{return Err(BAD)}unsafe{std::ptr::copy_nonoverlapping(b.as_ptr(),ptr,n)};Ok(())
 })
})}
