// SPDX-License-Identifier: Apache-2.0
//! Narrow internal JNI C ABI. No raw mutable world/render handles.
use crate::{bridge as b,original::{Center,Shift}};
#[unsafe(no_mangle)]pub unsafe extern "C" fn es3_open(path:*const u8,n:usize,create:bool,seed:i32,x:i32,y:i32,z:i32,fx:f32,fy:f32,fz:f32,profile:i32)->i64{
 if path.is_null()||n==0||n>4096{return b::BAD.into()}b::scalar(||b::open(unsafe{std::slice::from_raw_parts(path,n)},create,seed,Center{x,layer:y,z},[fx,fy,fz],profile))
}
#[unsafe(no_mangle)]pub extern "C" fn es3_create(s:i64,g:i64,w:i32,h:i32)->i32{b::status(||b::create_renderer(s,g,w,h))}
#[unsafe(no_mangle)]pub extern "C" fn es3_acquire(s:i64,g:i64,w:i32,h:i32)->i64{b::scalar(||b::acquire(s,g,w,h))}
#[unsafe(no_mangle)]pub extern "C" fn es3_control(s:i64,g:i64,r:i64,d:i64,o:i64,k:i32,dt:f32,x:f32,z:f32,yaw:f32,pitch:f32)->i32{b::status(||b::control(s,g,r,d,o,k,dt,x,z,yaw,pitch))}
#[unsafe(no_mangle)]pub extern "C" fn es3_select(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64,m:i32)->i32{b::status(||b::select(s,g,r,d,o,sel,m))}
#[unsafe(no_mangle)]pub extern "C" fn es3_begin_shift(s:i64,g:i64,r:i64,d:i64,o:i64,x:i32,y:i32,z:i32)->i64{b::scalar(||b::begin(s,g,r,d,o,Some(Shift{dx:x,dy:y,dz:z}),Center{x:0,layer:0,z:0},[0.;3]))}
#[unsafe(no_mangle)]pub extern "C" fn es3_begin_teleport(s:i64,g:i64,r:i64,d:i64,o:i64,x:i32,y:i32,z:i32,fx:f32,fy:f32,fz:f32)->i64{
 if ![fx,fy,fz].iter().all(|v|v.is_finite()){return b::BAD.into()}
 b::scalar(||b::begin(s,g,r,d,o,None,Center{x,layer:y,z},[fx,fy,fz]))
}
#[unsafe(no_mangle)]pub extern "C" fn es3_stage(s:i64,g:i64,t:i64,expected:i32)->i32{b::value(||b::stage(s,g,t,expected))}
#[unsafe(no_mangle)]pub extern "C" fn es3_commit(s:i64,g:i64,t:i64,expected:i32)->i32{b::status(||b::commit(s,g,t,expected))}
#[unsafe(no_mangle)]pub extern "C" fn es3_cancel(s:i64,g:i64,t:i64)->i32{b::status(||b::cancel(s,g,t))}
#[unsafe(no_mangle)]pub extern "C" fn es3_teleport(s:i64,g:i64,r:i64,d:i64,o:i64,x:f32,y:f32,z:f32)->i32{b::status(||b::teleport(s,g,r,d,o,[x,y,z]))}
#[unsafe(no_mangle)]pub extern "C" fn es3_draw(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64)->i32{b::status(||b::draw(s,g,r,d,o,sel))}
#[unsafe(no_mangle)]pub extern "C" fn es3_present(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64,front:i64,route:i64,completed:i64)->i32{b::status(||b::swap(s,g,r,d,o,sel,front,route,completed))}
#[unsafe(no_mangle)]pub extern "C" fn es3_edit(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64,m:i32,front:i64,route:i64,swap:i64,attempt:i64,action:i32)->i32{b::value(||b::edit(s,g,r,d,o,sel,m,front,route,swap,attempt,action))}
#[unsafe(no_mangle)]pub unsafe extern "C" fn es3_save(s:i64,g:i64,r:i64,d:i64,o:i64,digest:*const u8,n:usize)->i32{
 if digest.is_null()||n!=32{return b::BAD}b::status(||{let mut bytes=[0u8;32];unsafe{std::ptr::copy_nonoverlapping(digest,bytes.as_mut_ptr(),32)};b::save(s,g,r,d,o,bytes)})
}
#[unsafe(no_mangle)]pub extern "C" fn es3_reconcile(s:i64,g:i64,r:i64,d:i64,o:i64)->i32{b::value(||b::reconcile(s,g,r,d,o))}
#[unsafe(no_mangle)]pub extern "C" fn es3_reset(s:i64,g:i64)->i32{b::status(||b::reset(s,g))}
#[unsafe(no_mangle)]pub extern "C" fn es3_retire(s:i64,g:i64,route:i64)->i32{b::status(||b::retire_route(s,g,route))}
#[unsafe(no_mangle)]pub extern "C" fn es3_release(s:i64,g:i64)->i32{b::status(||b::release(s,g))}
#[unsafe(no_mangle)]pub extern "C" fn es3_context_lost(s:i64,g:i64)->i32{b::status(||b::context_lost(s,g))}
#[unsafe(no_mangle)]pub extern "C" fn es3_close(s:i64,r:i64,d:i64,o:i64)->i32{b::status(||b::close(s,r,d,o))}
#[unsafe(no_mangle)]pub extern "C" fn es3_prepare_discard(s:i64,r:i64,d:i64,o:i64)->i64{b::scalar(||b::prep_discard(s,r,d,o))}
#[unsafe(no_mangle)]pub extern "C" fn es3_discard(s:i64,token:i64,confirmed:bool)->i32{b::status(||b::discard(s,token,confirmed))}
#[unsafe(no_mangle)]pub extern "C" fn es3_prepare_close_recovery(s:i64,r:i64,d:i64,o:i64,rejected:i64)->i64{b::scalar(||b::prep_close_recovery(s,r,d,o,rejected))}
#[unsafe(no_mangle)]pub extern "C" fn es3_confirm_close_recovery(s:i64,token:i64,yes:bool)->i32{b::status(||b::confirm_close_recovery(s,token,yes))}
#[unsafe(no_mangle)]pub unsafe extern "C" fn es3_info(s:i64,out:*mut i64,n:usize)->i32{
 if out.is_null()||n!=b::INFO_LEN{return b::BAD}b::status(||{let v=b::info(s)?;unsafe{std::ptr::copy_nonoverlapping(v.as_ptr(),out,n)};Ok(())})
}
#[cfg(scene_edit_jni_test)]
#[unsafe(no_mangle)]pub extern "C" fn es3_test_inject(s:i64,g:i64,kind:i32,exit:bool)->i32{b::status(||b::test_inject(s,g,kind,exit))}
#[cfg(scene_edit_jni_test)]
#[unsafe(no_mangle)]pub unsafe extern "C" fn es3_test_snapshot(s:i64,g:i64,kind:i32,out:*mut u8,n:usize)->i32{
 if out.is_null()||!matches!((kind,n),(0|1,153600)|(2,76800)){return b::BAD}
 b::status(||{let p=if kind==2{b::test_color(s,g)?}else{b::test_snapshot(s,g,kind==1)?};if p.len()!=n{return Err(b::BAD)}unsafe{std::ptr::copy_nonoverlapping(p.as_ptr(),out,n)};Ok(())})
}
