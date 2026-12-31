//! Host-only aggregate route or authorized private actual read-only audit.
use anvil_container::{Region,MAX_REGION_BYTES};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use anvil_nbt::parse_chunk;
use anvil_typed_import::{Builtins,import_section,codec,CELLS};
use atis_window_host::{Session,Limits,Key,Classification,inspect,Error,fixtures};
use std::{fs,io::Read,path::Path};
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
fn actual(world:&Path,b:&Builtins)->Result<(),String>{
    let mut counts=Classification::default();let mut chunks=0usize;let mut sections=0usize;let mut absent=0usize;let mut parity=0usize;
    let mut max_import=0usize;let mut encoded_total=0usize;let mut activation_inputs=Vec::new();
    for x in -1i32..=1{for z in -1i32..=1{
        let(rx,rz)=(x.div_euclid(32),z.div_euclid(32));let path=world.join("region").join(format!("r.{rx}.{rz}.mca"));
        let raw=read_closed(&path,rx,rz)?;let r=Region::parse(&raw,rx,rz).map_err(|e|e.to_string())?;
        let rec=r.chunk(x,z).map_err(|e|e.to_string())?;
        let nbt=decode_record(&rec,MAX_OUTPUT_BYTES).map_err(|e|e.to_string())?;
        let view=parse_chunk(&nbt,x,z).map_err(|e|e.to_string())?;
        if view.data_version()!=Some(4440){return Err("actual source version mismatch".into())}
        chunks+=1;
        for s in view.sections(){
            if s.blocks().is_none(){absent+=1;continue}
            let orig=import_section(&view,s.y(),b).map_err(|e|e.to_string())?;
            let bytes=codec::encode(&orig,false).map_err(|e|e.to_string())?;
            let decoded=codec::decode(&bytes,b).map_err(|e|e.to_string())?;
            let q=decoded.section();
            if orig.section_fingerprint()!=q.section_fingerprint()||orig.palette_fingerprint()!=q.palette_fingerprint()||orig.coverage()!=q.coverage(){return Err("actual identity mismatch".into())}
            for i in 0..CELLS{
                let a=orig.at(i).ok_or("source cell missing")?;let c=q.at(i).ok_or("decoded cell missing")?;
                if a.identity_key()!=c.identity_key()||a.mapping()!=c.mapping(){return Err("actual canonical cell mismatch".into())}
                parity+=1;
            }
            counts.add(inspect(q));max_import=max_import.max(q.memory().retained_capacity_bytes());
            encoded_total+=bytes.len();sections+=1;
            // Explicit rejected activation gate from one single layer only;
            // no gameplay or renderer accepts unauthorized actual states.
            if s.y()==0{activation_inputs.push((Key{x,z},bytes));}
        }
    }}
    if chunks!=9||sections==0||parity!=sections*CELLS||activation_inputs.len()!=9{return Err("actual incomplete coverage".into())}
    let rejected=matches!(Session::load(b,Key{x:0,z:0},1,0,Limits::bounded(1).map_err(|e|e.to_string())?,&fixtures::refs(&activation_inputs),[8.,1.01,8.]),Err(Error::BlockedPose));
    if !rejected||counts.approved_air_cells!=0||counts.approved_solid_cells!=0||counts.policy_barrier_cells!=parity{return Err("actual unauthorized policy unexpectedly activated".into())}
    println!("{{\"status\":\"actual_readonly_identity_preserved_policy_barrier\",\"chunks\":{chunks},\"sections\":{sections},\"absent_payload_sections\":{absent},\"exact_cell_roundtrips\":{parity},\"storage_builtin_cells\":{},\"unsupported_storage_cells\":{},\"approved_air_cells\":{},\"approved_solid_cells\":{},\"policy_barrier_cells\":{},\"lean_atis_bytes\":{encoded_total},\"max_decoded_retained_bytes\":{max_import},\"single_layer_activation_rejected\":{rejected},\"world_written\":false,\"actual_gameplay\":false}}",counts.exact_builtin_cells,counts.unsupported_storage_cells,counts.approved_air_cells,counts.approved_solid_cells,counts.policy_barrier_cells);
    Ok(())
}
fn synthetic(b:&Builtins)->Result<(),String>{
    let s=fixtures::route(b).map_err(|e|e.to_string())?;
    println!("{{\"status\":\"synthetic_signed_readonly_route_exact\",\"signed_seam\":{},\"late_corruption_rollback\":{},\"unknown_barrier\":{},\"retained_generation\":{},\"resident_sections\":{},\"initial_payload_capacity\":{},\"moved_payload_capacity\":{},\"teleported_payload_capacity\":{},\"max_success_reserved_payload\":{},\"max_success_old_plus_staged_payload\":{},\"max_success_input_bytes\":{},\"max_success_metadata_capacity\":{},\"world_written\":false}}",s.signed_seam,s.rejected_late,s.unknown_barrier,s.retained_generation,s.teleported.resident_sections,s.initial.resident_payload_capacity,s.moved.resident_payload_capacity,s.teleported.resident_payload_capacity,s.teleported.max_success_reserved_payload,s.teleported.max_success_staged_payload,s.teleported.max_success_input_bytes,s.teleported.max_success_metadata_capacity);
    Ok(())
}
fn run()->Result<(),String>{
    let a:Vec<String>=std::env::args().collect();let b=Builtins::new().map_err(|e|e.to_string())?;
    match a.as_slice(){[_,mode]if mode=="synthetic"=>synthetic(&b),[_,mode,path]if mode=="actual"=>actual(Path::new(path),&b),_=>Err("usage: atis-window-probe synthetic | actual /private/closed/smoke-world".into())}
}
fn main(){if let Err(e)=run(){eprintln!("ATIS window probe failed: {e}");std::process::exit(1);}}
