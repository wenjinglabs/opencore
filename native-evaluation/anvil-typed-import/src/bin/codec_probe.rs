//! Private closed-file import roundtrip and bounded stdin codec test pipe.
use anvil_container::{Region,MAX_REGION_BYTES};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use anvil_nbt::parse_chunk;
use anvil_typed_import::{Builtins,ImportedSection,import_section,checked_origin};
use anvil_typed_import::codec::{encode,decode,MAX_ENCODED_BYTES};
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
fn equivalent(a:&ImportedSection,b:&ImportedSection)->bool{
    a.origin()==b.origin()&&a.palette_len()==b.palette_len()&&a.bits()==b.bits()&&
    a.builtin_fingerprint()==b.builtin_fingerprint()&&a.palette_fingerprint()==b.palette_fingerprint()&&
    a.section_fingerprint()==b.section_fingerprint()&&a.coverage()==b.coverage()&&a.packed_indices()==b.packed_indices()&&
    (0..a.palette_len()).all(|i|{let x=a.state(i as u16).unwrap();let y=b.state(i as u16).unwrap();x.identity_key()==y.identity_key()&&x.mapping()==y.mapping()})&&
    (0..4096).all(|i|{let x=a.at(i).unwrap();let y=b.at(i).unwrap();x.identity_key()==y.identity_key()&&x.mapping()==y.mapping()})
}
struct Variant{bytes:Vec<u8>,decoded_cap:usize,decoded_peak:usize,reencode_cap:usize}
fn roundtrip(s:&ImportedSection,claims:bool,builtins:&Builtins)->Result<Variant,String>{
    let bytes=encode(s,claims).map_err(|e|e.to_string())?;
    let d=decode(&bytes,builtins).map_err(|e|e.to_string())?;
    if d.claims_included()!=claims||!equivalent(s,d.section()){return Err("typed identity changed on codec roundtrip".into())}
    let reencoded=encode(d.section(),claims).map_err(|e|e.to_string())?;
    if reencoded!=bytes{return Err("noncanonical re-encode".into())}
    let m=d.section().memory();
    Ok(Variant{bytes,decoded_cap:m.retained_capacity_bytes(),decoded_peak:m.build_peak_capacity_bytes,reencode_cap:reencoded.capacity()})
}
struct Section{old_cap:usize,old_peak:usize,lean:Variant,claims:Variant}
fn put(out:&mut impl Write,v:usize)->io::Result<()>{out.write_all(&(v as u32).to_be_bytes())}
fn emit(out:&mut impl Write,v:&Variant)->io::Result<()>{
    for x in [v.bytes.capacity(),v.decoded_cap,v.decoded_peak,v.reencode_cap,v.bytes.len()]{put(out,x)?;}
    out.write_all(&v.bytes)
}
fn run()->Result<(),String>{
    let a:Vec<String>=std::env::args().collect();
    let builtins=Builtins::new().map_err(|e|e.to_string())?;
    if a.len()==2&&a[1]=="decode"{
        let mut raw=Vec::new();io::stdin().lock().take(MAX_ENCODED_BYTES as u64+1).read_to_end(&mut raw).map_err(|_|"private input read failed")?;
        let d=decode(&raw,&builtins).map_err(|e|e.to_string())?;
        let bytes=encode(d.section(),d.claims_included()).map_err(|e|e.to_string())?;
        let mut out=io::stdout().lock();
        return out.write_all(&bytes).and_then(|_|out.flush()).map_err(|_|"private codec output failed".into())
    }
    if a.len()!=7||a[1]!="roundtrip"{return Err("usage: anvil-import-codec-probe decode < private.atis OR roundtrip /private/r.RX.RZ.mca RX RZ CX CZ".into());}
    let parse=|s:&str|s.parse::<i32>().map_err(|_|"coordinate not i32".to_string());
    let(rx,rz,cx,cz)=(parse(&a[3])?,parse(&a[4])?,parse(&a[5])?,parse(&a[6])?);
    let raw=read_closed(Path::new(&a[2]),rx,rz)?;
    let region=Region::parse(&raw,rx,rz).map_err(|e|e.to_string())?;
    let record=region.chunk(cx,cz).map_err(|e|e.to_string())?;
    let nbt=decode_record(&record,MAX_OUTPUT_BYTES).map_err(|e|e.to_string())?;
    let view=parse_chunk(&nbt,cx,cz).map_err(|e|e.to_string())?;
    checked_origin(cx,0,cz).map_err(|e|e.to_string())?;
    // QA pipe keeps both variants per section and all frames until every
    // section validates. The public codec operates one section at a time.
    let mut frames=Vec::new();frames.try_reserve_exact(view.sections().len()).map_err(|_|"metadata capacity failed")?;
    for sec in view.sections(){
        let result=if sec.blocks().is_some(){
            let s=import_section(&view,sec.y(),&builtins).map_err(|e|e.to_string())?;
            let m=s.memory();let lean=roundtrip(&s,false,&builtins)?;let claims=roundtrip(&s,true,&builtins)?;
            Some(Section{old_cap:m.retained_capacity_bytes(),old_peak:m.build_peak_capacity_bytes,lean,claims})
        }else{None};
        frames.push((sec.y(),result));
    }
    let mut out=io::BufWriter::new(io::stdout().lock());
    let result=(||->io::Result<()>{
        out.write_all(b"ATQ1")?;put(&mut out,builtins.backing_capacity_bytes())?;
        out.write_all(&(frames.len()as u16).to_be_bytes())?;
        for(y,frame)in &frames{
            out.write_all(&[*y as u8,u8::from(frame.is_some())])?;
            if let Some(s)=frame{
                put(&mut out,s.old_cap)?;put(&mut out,s.old_peak)?;emit(&mut out,&s.lean)?;emit(&mut out,&s.claims)?;
            }
        }
        out.flush()
    })();
    result.map_err(|_|"private codec roundtrip output failed".into())
}
fn main(){if let Err(e)=run(){eprintln!("anvil import codec probe failed: {e}");std::process::exit(1);}}
