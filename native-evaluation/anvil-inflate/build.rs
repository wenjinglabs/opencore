use std::{env,path::PathBuf,process::Command};
fn run(program: &str, args: &[&std::ffi::OsStr]) {
    let status=Command::new(program).args(args).status().expect("native build tool unavailable");
    assert!(status.success(),"native build tool failed: {program}");
}
fn main() {
    let target=env::var("TARGET").expect("Cargo TARGET");
    let host=env::var("HOST").expect("Cargo HOST");
    let key=target.replace('-',"_");
    let get=|name:&str|env::var(format!("{name}_{key}")).or_else(|_|env::var(name)).ok();
    // Do not accidentally compile host C object into a cross-target build.
    let cc=get("CC").unwrap_or_else(||{assert_eq!(target,host,"set target CC explicitly for cross compile");"cc".into()});
    let ar=get("AR").unwrap_or_else(||{assert_eq!(target,host,"set target AR explicitly for cross compile");"ar".into()});
    let out=PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    let obj=out.join("anvil_inflate_shim.o"); let lib=out.join("libanvil_inflate_shim.a");
    use std::ffi::OsStr;
    run(&cc,&[OsStr::new("-std=c11"),OsStr::new("-O2"),OsStr::new("-fPIC"),OsStr::new("-Wall"),OsStr::new("-Wextra"),OsStr::new("-Werror"),OsStr::new("-c"),OsStr::new("src/zlib_shim.c"),OsStr::new("-o"),obj.as_os_str()]);
    run(&ar,&[OsStr::new("rcs"),lib.as_os_str(),obj.as_os_str()]);
    println!("cargo:rustc-link-search=native={}",out.display());
    println!("cargo:rustc-link-lib=static=anvil_inflate_shim");
    println!("cargo:rustc-link-lib=z");
    println!("cargo:rerun-if-changed=src/zlib_shim.c");
    println!("cargo:rerun-if-changed=src/zlib_shim.h");
    for name in ["CC","AR"] { println!("cargo:rerun-if-env-changed={name}");println!("cargo:rerun-if-env-changed={name}_{key}"); }
}
