//! Closed Linux x86-64 private metadata pipe. Never publish the stream.
use anvil_container::{Region,MAX_REGION_BYTES};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use anvil_nbt::{parse_chunk,validate_nbt,Chunk};
use std::{fs,io::{self,Read,Write},path::Path};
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
fn str_bytes(out:&mut impl Write, b:&[u8])->io::Result<()>{out.write_all(&(b.len() as u16).to_be_bytes())?;out.write_all(b)}
fn metadata(out:&mut impl Write,chunk:&Chunk<'_>)->Result<(),String>{
    let ioerr=|_:io::Error|"private metadata pipe write failed".to_owned();
    out.write_all(b"NBF1").map_err(ioerr)?;
    let(x,z)=chunk.coordinates();
    out.write_all(&x.to_be_bytes()).map_err(ioerr)?;out.write_all(&z.to_be_bytes()).map_err(ioerr)?;
    if let Some(v)=chunk.data_version(){out.write_all(&[1]).map_err(ioerr)?;out.write_all(&v.to_be_bytes()).map_err(ioerr)?;}else{out.write_all(&[0]).map_err(ioerr)?;}
    out.write_all(&(chunk.sections().len()as u16).to_be_bytes()).map_err(ioerr)?;
    for s in chunk.sections(){
        out.write_all(&[s.y() as u8,u8::from(s.blocks().is_some())]).map_err(ioerr)?;
        if let Some(b)=s.blocks(){
            out.write_all(&(b.palette_len()as u16).to_be_bytes()).map_err(ioerr)?;
            let mut write=Ok(());
            b.visit_palette(|name,props|{
                if write.is_ok(){write=(||{
                    str_bytes(out,name)?;out.write_all(&(props.len()as u16).to_be_bytes())?;
                    for p in props{str_bytes(out,p.key)?;str_bytes(out,p.value)?;}Ok(())
                })();}
            }).map_err(|e|e.to_string())?;
            write.map_err(ioerr)?;
            if let Some(raw)=b.raw_long_data(){
                out.write_all(&[1]).map_err(ioerr)?;out.write_all(&(raw.len()as u32).to_be_bytes()).map_err(ioerr)?;out.write_all(raw).map_err(ioerr)?;
            }else{out.write_all(&[0]).map_err(ioerr)?;}
        }
    }
    out.flush().map_err(ioerr)
}
fn run()->Result<(),String>{
    let a:Vec<String>=std::env::args().collect();
    if a.len()!=7||!matches!(a[1].as_str(),"metadata"|"framing"){return Err("usage: anvil-nbt-probe metadata|framing /private/r.RX.RZ.mca RX RZ CX CZ".into());}
    let parse=|s:&str|s.parse::<i32>().map_err(|_|"coordinate not i32".to_string());
    let(rx,rz,cx,cz)=(parse(&a[3])?,parse(&a[4])?,parse(&a[5])?,parse(&a[6])?);
    let raw=read_closed(Path::new(&a[2]),rx,rz)?;
    let region=Region::parse(&raw,rx,rz).map_err(|e|e.to_string())?;
    let record=region.chunk(cx,cz).map_err(|e|e.to_string())?;
    let nbt=decode_record(&record,MAX_OUTPUT_BYTES).map_err(|e|e.to_string())?;
    let mut out=io::BufWriter::new(io::stdout().lock());
    if a[1]=="framing"{let n=validate_nbt(&nbt).map_err(|e|e.to_string())?;writeln!(out,"{n}").and_then(|_|out.flush()).map_err(|_|"framing output failed".to_owned())}
    else{let view=parse_chunk(&nbt,cx,cz).map_err(|e|e.to_string())?;metadata(&mut out,&view)}
}
fn main(){if let Err(e)=run(){eprintln!("anvil NBT probe failed: {e}");std::process::exit(1);}}
