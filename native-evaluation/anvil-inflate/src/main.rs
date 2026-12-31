//! Linux x86-64 closed-file private probe. `decoded` mode is only for a local
//! independent hash process; never output private raw bytes to a public turn.
use anvil_container::{Region,MAX_REGION_BYTES};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use std::{borrow::Cow,fs,io::{self,Read,Write},path::Path};

#[cfg(all(target_os="linux",target_arch="x86_64"))]
fn read_closed(path:&Path,rx:i32,rz:i32)->Result<Vec<u8>,String>{
    use std::os::unix::fs::{MetadataExt,OpenOptionsExt};
    const O_NONBLOCK:i32=0o4000;const O_NOFOLLOW:i32=0o400000;
    if path.file_name().and_then(|x|x.to_str())!=Some(format!("r.{rx}.{rz}.mca").as_str()){return Err("region basename mismatch".into());}
    let m=fs::symlink_metadata(path).map_err(|_|"region metadata failed")?;
    if !m.file_type().is_file()||m.len()>MAX_REGION_BYTES as u64{return Err("not bounded regular region".into());}
    let f=fs::OpenOptions::new().read(true).custom_flags(O_NONBLOCK|O_NOFOLLOW).open(path).map_err(|_|"region open failed")?;let a=f.metadata().map_err(|_|"region metadata failed")?;
    if !a.is_file()||a.len()!=m.len()||a.dev()!=m.dev()||a.ino()!=m.ino(){return Err("region changed before read".into());}
    let mut data=Vec::new();(&f).take(MAX_REGION_BYTES as u64+1).read_to_end(&mut data).map_err(|_|"region read failed")?;let b=f.metadata().map_err(|_|"region metadata failed")?;
    if data.len()as u64!=a.len()||data.len()>MAX_REGION_BYTES||a.len()!=b.len()||a.mtime()!=b.mtime()||a.mtime_nsec()!=b.mtime_nsec()||a.ctime()!=b.ctime()||a.ctime_nsec()!=b.ctime_nsec(){return Err("region changed during read".into());}Ok(data)
}
#[cfg(not(all(target_os="linux",target_arch="x86_64")))]
fn read_closed(_path:&Path,_rx:i32,_rz:i32)->Result<Vec<u8>,String>{Err("closed-file probe Linux x86-64 only".into())}
fn run()->Result<(),String>{
    let a:Vec<String>=std::env::args().collect();if a.len()!=8||!matches!(a[1].as_str(),"metadata"|"decoded"){return Err("usage: anvil-inflate-probe metadata|decoded /private/r.RX.RZ.mca RX RZ CX CZ OUTPUT_LIMIT".into());}
    let parse=|s:&str|s.parse::<i32>().map_err(|_|"coordinate not i32".to_string());let(rx,rz,cx,cz)=(parse(&a[3])?,parse(&a[4])?,parse(&a[5])?,parse(&a[6])?);let limit=a[7].parse::<usize>().map_err(|_|"bad output limit")?;
    if limit>MAX_OUTPUT_BYTES{return Err("output limit exceeds cap".into());}
    let data=read_closed(Path::new(&a[2]),rx,rz)?;let region=Region::parse(&data,rx,rz).map_err(|e|e.to_string())?;let rec=region.chunk(cx,cz).map_err(|e|e.to_string())?;let decoded=decode_record(&rec,limit).map_err(|e|e.to_string())?;
    if a[1]=="decoded"{let mut out=io::stdout().lock();out.write_all(&decoded).and_then(|_|out.flush()).map_err(|_|"private decoded pipe write failed")?;}
    else{println!("{{\"codec\":{},\"payload_bytes\":{},\"decoded_bytes\":{},\"allocated_bytes\":{},\"borrowed\":{}}}",rec.codec.id(),rec.payload.len(),decoded.len(),rec.allocated_bytes(),matches!(decoded,Cow::Borrowed(_)));}Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("anvil inflate probe failed: {e}");std::process::exit(1);}}
