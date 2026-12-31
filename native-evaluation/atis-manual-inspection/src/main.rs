// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]
use std::{ffi::OsStr,io::{self,Write},path::Path};
fn main(){
    let mut args=std::env::args_os().skip(1);
    // No arbitrary stdin stream or path discovery. Explicit one selected path.
    let Some(first)=args.next()else{usage()};
    let checksum=first==OsStr::new("--checksum");
    let path=if checksum{args.next().unwrap_or_else(||usage())}else{first};
    if args.next().is_some(){usage()}
    match atis_manual_inspection::inspect_selected_file(Path::new(&path)){
        Ok(report)=>{
            let body=report.json(checksum);
            let mut out=io::stdout().lock();
            if writeln!(&mut out,"{body}").and_then(|_|out.flush()).is_err(){std::process::exit(1)}
        },
        Err(error)=>{eprintln!("ATIS inspection refused: {}",error.code());std::process::exit(1)}
    }
}
fn usage()->!{eprintln!("Usage: atis-manual-inspection [--checksum] <selected-file>");std::process::exit(2)}
