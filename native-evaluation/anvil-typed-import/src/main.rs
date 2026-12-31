//! Closed Linux x86-64 private typed-section metadata pipe. No raw publication.
use anvil_container::{Region,MAX_REGION_BYTES};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use anvil_nbt::parse_chunk;
use anvil_typed_import::{Builtins,ImportedSection,Mapping,import_section,checked_origin};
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
fn write_u16(out:&mut impl Write,v:usize)->io::Result<()>{out.write_all(&(v as u16).to_be_bytes())}
fn write_u32(out:&mut impl Write,v:usize)->io::Result<()>{out.write_all(&(v as u32).to_be_bytes())}
fn section(out:&mut impl Write,s:&ImportedSection)->io::Result<()>{
    for v in s.origin(){out.write_all(&v.to_be_bytes())?;}
    write_u16(out,s.source_palette_len())?;write_u16(out,s.palette_len())?;
    out.write_all(&[s.bits()])?;
    out.write_all(&s.palette_fingerprint())?;out.write_all(&s.section_fingerprint())?;
    let m=s.memory();
    for v in [m.canonical_bytes,m.canonical_capacity,m.palette_capacity_bytes,m.packed_bytes,m.packed_capacity,m.scratch_capacity_bytes,m.build_peak_capacity_bytes]{write_u32(out,v)?;}
    let c=s.coverage();
    for v in [c.exact_builtin_cells,c.unsupported_cells,c.exact_builtin_entries,c.unsupported_entries]{write_u16(out,v)?;}
    for i in 0..s.palette_len(){
        let state=s.state(i as u16).expect("validated palette");let key=state.identity_key();
        write_u32(out,key.len())?;out.write_all(key)?;
        let code=match state.mapping(){Mapping::ExactBuiltin(id)=>id.raw(),Mapping::Unsupported=>u16::MAX};
        out.write_all(&code.to_be_bytes())?;
    }
    write_u32(out,s.packed_indices().len())?;out.write_all(s.packed_indices())?;
    Ok(())
}
fn run()->Result<(),String>{
    let a:Vec<String>=std::env::args().collect();
    if a.len()!=6{return Err("usage: anvil-typed-import-probe /private/r.RX.RZ.mca RX RZ CX CZ".into());}
    let parse=|s:&str|s.parse::<i32>().map_err(|_|"coordinate not i32".to_string());
    let(rx,rz,cx,cz)=(parse(&a[2])?,parse(&a[3])?,parse(&a[4])?,parse(&a[5])?);
    let raw=read_closed(Path::new(&a[1]),rx,rz)?;
    let region=Region::parse(&raw,rx,rz).map_err(|e|e.to_string())?;
    let record=region.chunk(cx,cz).map_err(|e|e.to_string())?;
    let nbt=decode_record(&record,MAX_OUTPUT_BYTES).map_err(|e|e.to_string())?;
    let view=parse_chunk(&nbt,cx,cz).map_err(|e|e.to_string())?;
    let builtins=Builtins::new().map_err(|e|e.to_string())?;
    // QA pipe only: collect complete imports before writing anything.
    // Production API imports one section at a time with bounded scratch.
    checked_origin(cx,0,cz).map_err(|e|e.to_string())?;
    let mut imported=Vec::new();imported.try_reserve_exact(view.sections().len()).map_err(|_|"metadata capacity failed")?;
    for s in view.sections(){
        let item=if s.blocks().is_some(){Some(import_section(&view,s.y(),&builtins).map_err(|e|e.to_string())?)}else{None};
        imported.push((s.y(),item));
    }
    let mut out=io::BufWriter::new(io::stdout().lock());
    let pipe=(||->io::Result<()>{
        out.write_all(b"ATI1")?;out.write_all(&builtins.fingerprint())?;
        write_u32(&mut out,builtins.backing_capacity_bytes())?;write_u16(&mut out,imported.len())?;
        for(y,s)in &imported{out.write_all(&[*y as u8,u8::from(s.is_some())])?;if let Some(s)=s{section(&mut out,s)?;}}
        out.flush()
    })();
    pipe.map_err(|_|"private typed metadata pipe failed".into())
}
fn main(){if let Err(e)=run(){eprintln!("anvil typed import probe failed: {e}");std::process::exit(1);}}
