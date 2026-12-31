include!("bench_core.rs");
// Trusted C shim supplies a single owned distinct writable byte array
// and usize out-length. No pointers from Java, no retained raw pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cold_owner_run(profile:u32,dst:*mut u8,capacity:usize,length:*mut usize)->i32{
 if dst.is_null()||length.is_null()||capacity!=MAX_REPORT{return 4}
 // SAFETY: caller is the bounded C shim; it provides capacity valid
 // bytes and a distinct, aligned usize. Never writes over capacity.
 unsafe{length.write(0)}
 match run_report(profile){
  Ok(report)=>{
   let bytes=report.as_bytes();if bytes.len()>capacity{return 4}
   unsafe{std::ptr::copy_nonoverlapping(bytes.as_ptr(),dst,bytes.len());length.write(bytes.len())}0
  }
  Err(RunError::InvalidProfile)=>1,Err(RunError::Busy)=>2,Err(RunError::Failed)=>3,Err(RunError::Capacity)=>4,
 }
}
