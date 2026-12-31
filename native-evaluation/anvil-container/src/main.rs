//! Local-only host probe. `payload` writes opaque private bytes to stdout for
//! an independent local hash oracle; never put them in a user-facing report.
use anvil_container::{MAX_REGION_BYTES, Region};
use std::{fs, io::{self, Read, Write}, path::Path};

// The host probe is Linux x86-64 only; hardcoded open flags are target ABI specific. Final path component is opened no-follow
// and nonblocking, and fstat identity is compared to lstat. This is not a
// live mutable world snapshot API; callers must still supply closed files.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn read_bounded(path: &Path, rx: i32, rz: i32) -> Result<Vec<u8>, String> {
    use std::os::unix::fs::{OpenOptionsExt, MetadataExt};
    const O_NONBLOCK: i32 = 0o4000;
    const O_NOFOLLOW: i32 = 0o400000;
    let expected = format!("r.{rx}.{rz}.mca");
    if path.file_name().and_then(|s| s.to_str()) != Some(expected.as_str()) { return Err("region basename mismatch".into()); }
    let m=fs::symlink_metadata(path).map_err(|_|"region metadata failed")?;
    if !m.file_type().is_file() || m.len() > MAX_REGION_BYTES as u64 { return Err("not bounded regular region".into()); }
    let f=fs::OpenOptions::new().read(true).custom_flags(O_NONBLOCK|O_NOFOLLOW).open(path).map_err(|_|"region open failed")?;
    let before=f.metadata().map_err(|_|"region metadata failed")?;
    if !before.is_file() || before.len()!=m.len() || before.dev()!=m.dev() || before.ino()!=m.ino() { return Err("region changed before read".into()); }
    let mut data=Vec::new();
    (&f).take(MAX_REGION_BYTES as u64+1).read_to_end(&mut data).map_err(|_|"region read failed")?;
    let after=f.metadata().map_err(|_|"region metadata failed")?;
    if data.len() as u64 != before.len() || data.len()>MAX_REGION_BYTES || before.len()!=after.len() || before.mtime()!=after.mtime() || before.mtime_nsec()!=after.mtime_nsec() || before.ctime()!=after.ctime() || before.ctime_nsec()!=after.ctime_nsec() {
        return Err("region changed during read or exceeds cap".into());
    }
    Ok(data)
}
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn read_bounded(_path: &Path, _rx: i32, _rz: i32) -> Result<Vec<u8>, String> {
    Err("bounded closed-file probe requires Linux x86-64".into())
}

fn run() -> Result<(), String> {
    let args: Vec<String>=std::env::args().collect();
    if args.len()!=7 || !matches!(args[1].as_str(),"metadata"|"payload"|"bench") {
        return Err("usage: anvil-container-probe metadata|payload|bench /private/r.RX.RZ.mca RX RZ CX CZ".into());
    }
    let parse=|x:&str|x.parse::<i32>().map_err(|_|"coordinate not i32".to_string());
    let (rx,rz,cx,cz)=(parse(&args[3])?,parse(&args[4])?,parse(&args[5])?,parse(&args[6])?);
    let bytes=read_bounded(Path::new(&args[2]),rx,rz)?;
    let region=Region::parse(&bytes,rx,rz).map_err(|e|e.to_string())?;
    let c=region.chunk(cx,cz).map_err(|e|e.to_string())?;
    if args[1]=="bench" {
        // Resident-byte container validation + one lookup, no I/O or codec.
        // A bounded microbenchmark, not performance of a real world import.
        const REPS: usize = 300;
        let expected=(c.payload.len()+usize::from(c.codec.id()))*REPS;
        let mut samples=[0u128;7];
        for sample in &mut samples {
            let begin=std::time::Instant::now(); let mut check=0usize;
            for _ in 0..REPS {
                let rg=std::hint::black_box(Region::parse(std::hint::black_box(bytes.as_slice()),rx,rz).map_err(|e|e.to_string())?);
                let rec=std::hint::black_box(rg.chunk(cx,cz).map_err(|e|e.to_string())?);
                check+=rec.payload.len()+usize::from(rec.codec.id());
            }
            *sample=begin.elapsed().as_nanos();
            if std::hint::black_box(check)!=expected {return Err("benchmark result differs".into());}
        }
        println!("{{\"iterations\":{REPS},\"samples_ns\":{:?},\"check\":{expected}}}",samples);
    } else if args[1]=="payload" {
        io::stdout().lock().write_all(c.payload).map_err(|_|"payload pipe write failed".to_string())?;
    } else {
        println!("{{\"codec\":{},\"payload_bytes\":{},\"record_length\":{},\"allocated_bytes\":{},\"occupied_records_validated\":{}}}",c.codec.id(),c.payload.len(),c.record_length(),c.allocated_bytes(),region.occupied_chunks());
    }
    Ok(())
}
fn main() { if let Err(e)=run() { eprintln!("anvil container probe failed: {e}"); std::process::exit(1); } }
