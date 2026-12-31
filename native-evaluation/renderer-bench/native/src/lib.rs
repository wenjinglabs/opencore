// SPDX-License-Identifier: Apache-2.0
use std::ffi::{c_char,CString};
pub fn run(suite:i32,profile:i32)->Result<String,&'static str>{
    let label=match profile{0=>"quick",1=>"full",_=>return Err("invalid_profile")};
    if !matches!(suite,0|1){return Err("invalid_suite")}
    // Prior CLI assertion failures abort the CLI before emitting valid reports.
    // Here recover into an error report at the FFI boundary; no global hooks.
    let payload=std::panic::catch_unwind(|| match suite{
        0=>paddingbench::report(label),
        1=>sidesbench::report(label),
        _=>unreachable!(),
    }).map_err(|_|"native_oracle_or_clock_failure")?;
    if payload.len()>128*1024 || !payload.is_ascii() || payload.contains('\0'){
        return Err("invalid_native_payload")
    }
    Ok(payload)
}
pub fn error_json(e:&str)->String{
    format!(r#"{{"schema_version":1,"status":"error","error":"{e}"}}"#)
}
#[unsafe(no_mangle)]
pub extern "C" fn renderer_bench_run(suite:i32,profile:i32)->*mut c_char{
    let data=run(suite,profile).unwrap_or_else(error_json);
    CString::new(data).map_or(std::ptr::null_mut(),CString::into_raw)
}
/// # Safety
/// Pass null or the exact still-owned pointer returned by renderer_bench_run, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn renderer_bench_free(p:*mut c_char){if !p.is_null(){drop(unsafe{CString::from_raw(p)})}}
