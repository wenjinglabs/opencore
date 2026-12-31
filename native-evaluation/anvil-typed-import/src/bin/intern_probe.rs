//! Private selected actual fixture: aggregate exact intern proof, private
//! independent canonical wire, or representative read-only lookup benchmark.
use anvil_container::{Region,MAX_REGION_BYTES};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use anvil_nbt::parse_chunk;
use anvil_typed_import::{Builtins,ImportedSection,Mapping,State,CELLS,import_section};
use anvil_typed_import::intern::{self,Choice,Limits,SharedStore,Selection};
use std::{fs,io::{self,Read,Write},path::Path,time::Instant,hint::black_box};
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
fn load(world:&Path,b:&Builtins)->Result<Vec<ImportedSection>,String>{
    let mut out=Vec::new();out.try_reserve_exact(216).map_err(|_|"fixture allocation failed")?;
    for x in -1i32..=1{for z in -1i32..=1{
        let(rx,rz)=(x.div_euclid(32),z.div_euclid(32));let path=world.join("region").join(format!("r.{rx}.{rz}.mca"));
        let raw=read_closed(&path,rx,rz)?;
        let region=Region::parse(&raw,rx,rz).map_err(|e|e.to_string())?;
        let record=region.chunk(x,z).map_err(|e|e.to_string())?;
        let nbt=decode_record(&record,MAX_OUTPUT_BYTES).map_err(|e|e.to_string())?;
        let q=parse_chunk(&nbt,x,z).map_err(|e|e.to_string())?;
        if q.data_version()!=Some(4440){return Err("actual version mismatch".into())}
        for s in q.sections(){
            if s.blocks().is_none()||out.len()>=216{return Err("actual fixture section count mismatch".into())}
            out.push(import_section(&q,s.y(),b).map_err(|e|e.to_string())?);
        }
    }}
    if out.len()!=216{return Err("incomplete actual fixture".into())}Ok(out)
}
fn state_eq(a:State<'_>,b:State<'_>)->bool{a.identity_key()==b.identity_key()&&a.mapping()==b.mapping()}
fn proof(local:&[ImportedSection],shared:&SharedStore)->Result<(usize,usize,usize),String>{
    if local.len()!=shared.len(){return Err("different section count".into())}
    let(mut exact,mut known,mut unknown)=(0,0,0);
    for(i,a)in local.iter().enumerate(){
        let b=shared.section(i).ok_or("missing shared section")?;
        if a.origin()!=b.origin()||a.palette_len()!=b.palette_len()||a.source_palette_len()!=b.source_palette_len()||a.bits()!=b.bits()||a.packed_indices()!=b.packed_indices()||
            a.coverage()!=b.coverage()||a.builtin_fingerprint()!=b.builtin_fingerprint()||a.palette_fingerprint()!=b.palette_fingerprint()||a.section_fingerprint()!=b.section_fingerprint(){return Err("section identity changed".into())}
        for j in 0..a.palette_len(){if !state_eq(a.state(j as u16).ok_or("source palette")?,b.state(j as u16).ok_or("candidate palette")?){return Err("palette identity changed".into())}}
        for c in 0..CELLS{
            let x=a.at(c).ok_or("source cell")?;let y=b.at(c).ok_or("candidate cell")?;
            if !state_eq(x,y)||a.local_index(c)!=b.local_index(c){return Err("canonical cell identity changed".into())}
            exact+=1;match y.mapping(){Mapping::ExactBuiltin(_)=>known+=1,Mapping::Unsupported=>unknown+=1}
        }
    }
    Ok((exact,known,unknown))
}
fn actual(s:&Selection,proof:(usize,usize,usize))->Result<(),String>{
    let p=s.store.shared().ok_or("actual shared fallback aborted proof")?;let r=&s.report;
    println!("{{\"status\":\"actual_shared_identity_exact\",\"sections\":{},\"local_entries\":{},\"distinct_global\":{},\"map_width_bytes\":{},\"exact_cells\":{},\"known_cells\":{},\"unsupported_cells\":{},\"baseline_payload\":{},\"baseline_metadata\":{},\"baseline_total\":{},\"chosen_payload\":{},\"chosen_metadata\":{},\"chosen_total\":{},\"packed_capacity\":{},\"pool_key_capacity\":{},\"pool_record_capacity\":{},\"local_map_capacity\":{},\"logical_stage_peak\":{},\"scratch_capacity\":{},\"packed_buffers_moved\":true,\"world_written\":false}}",
        r.sections,r.local_entries,p.global_count(),p.map_width_bytes(),proof.0,proof.1,proof.2,r.baseline.payload,r.baseline.section_metadata,r.baseline.total(),r.chosen.payload,r.chosen.section_metadata,r.chosen.total(),
        r.packed_capacity,r.pool_key_capacity,r.pool_record_capacity,r.local_map_capacity,r.logical_stage_peak,r.scratch_capacity);
    Ok(())
}
fn u16v(out:&mut impl Write,v:usize)->io::Result<()>{out.write_all(&(v as u16).to_be_bytes())}
fn u32v(out:&mut impl Write,v:usize)->io::Result<()>{out.write_all(&(v as u32).to_be_bytes())}
fn wire(p:&SharedStore)->io::Result<()>{
    let mut out=io::BufWriter::new(io::stdout().lock());out.write_all(b"IWP1")?;
    u16v(&mut out,p.len())?;u32v(&mut out,p.global_count())?;out.write_all(&[p.map_width_bytes()])?;
    for i in 0..p.len(){
        let s=p.section(i).expect("validated shared section");
        for x in s.origin(){out.write_all(&x.to_be_bytes())?;}
        u16v(&mut out,s.palette_len())?;u16v(&mut out,s.source_palette_len())?;out.write_all(&[s.bits()])?;
        let c=s.coverage();for v in [c.exact_builtin_cells,c.unsupported_cells,c.exact_builtin_entries,c.unsupported_entries]{u16v(&mut out,v)?;}
        out.write_all(&s.palette_fingerprint())?;out.write_all(&s.section_fingerprint())?;
        for j in 0..s.palette_len(){
            let state=s.state(j as u16).expect("validated canonical state");let key=state.identity_key();
            u32v(&mut out,key.len())?;out.write_all(key)?;
            let code=match state.mapping(){Mapping::ExactBuiltin(v)=>v.raw(),Mapping::Unsupported=>u16::MAX};
            out.write_all(&code.to_be_bytes())?;out.write_all(&s.global_ordinal(j as u16).expect("validated global ordinal").to_be_bytes())?;
        }
        u32v(&mut out,s.packed_indices().len())?;out.write_all(s.packed_indices())?;
    }
    out.flush()
}
#[inline]fn mix(h:u64,state:State<'_>)->u64{
    let key=state.identity_key();
    let raw=match state.mapping(){Mapping::ExactBuiltin(id)=>id.raw(),Mapping::Unsupported=>u16::MAX};
    let q=(key.len()as u64)<<32|(u64::from(key[0])<<24)|(u64::from(*key.last().unwrap())<<16)|u64::from(raw);
    h.rotate_left(7)^q.wrapping_mul(0x9e3779b97f4a7c15)
}
const SEED:u64=0x9b7a82cd13e45780;
#[inline(never)]fn scan_local(src:&[ImportedSection])->u64{
    let mut h=SEED;for a in src{for i in 0..CELLS{h=mix(h,a.at(i).unwrap());}}black_box(h)
}
#[inline(never)]fn scan_shared(src:&SharedStore)->u64{
    let mut h=SEED;for j in 0..src.len(){let a=src.section(j).unwrap();for i in 0..CELLS{h=mix(h,a.at(i).unwrap());}}black_box(h)
}
#[inline(never)]fn random_local(src:&[ImportedSection],lookups:&[(usize,usize)])->u64{
    let mut h=SEED;for &(s,c) in lookups{h=mix(h,src[s].at(c).unwrap());}black_box(h)
}
#[inline(never)]fn random_shared(src:&SharedStore,lookups:&[(usize,usize)])->u64{
    let mut h=SEED;for &(s,c)in lookups{h=mix(h,src.section(s).unwrap().at(c).unwrap());}black_box(h)
}
fn timed(mut f:impl FnMut()->u64)->(u128,u64){let t=Instant::now();let h=f();(t.elapsed().as_nanos(),h)}
fn median(mut values:Vec<f64>)->f64{values.sort_by(|a,b|a.total_cmp(b));let n=values.len();(values[n/2]+values[(n-1)/2])*0.5}
fn bench(name:&str,ops:usize,mut a:impl FnMut()->u64,mut b:impl FnMut()->u64)->Result<(),String>{
    let expected=a();if b()!=expected{return Err("benchmark parity mismatch".into())}
    for _ in 0..2{if a()!=expected||b()!=expected{return Err("warmup mismatch".into())}}
    let mut pairs=Vec::new();
    for i in 0..16{
        let (x,y)=if i%2==0{let x=timed(&mut a);let y=timed(&mut b);(x,y)}else{let y=timed(&mut b);let x=timed(&mut a);(x,y)};
        if x.1!=expected||y.1!=expected||x.0==0||y.0==0{return Err("timed mismatch".into())}
        pairs.push((x.0,y.0));
    }
    let va=median(pairs.iter().map(|v|v.0 as f64/ops as f64).collect());
    let vb=median(pairs.iter().map(|v|v.1 as f64/ops as f64).collect());
    let ratio=median(pairs.iter().map(|v|100.*(v.1 as f64/v.0 as f64-1.)).collect());
    let wins=pairs.iter().filter(|v|v.1<v.0).count();
    println!("{{\"case\":\"{name}\",\"clock\":\"host_wall_monotonic\",\"operations\":{ops},\"paired_samples\":16,\"local_median_ns_per_op\":{va:.3},\"shared_median_ns_per_op\":{vb:.3},\"paired_median_delta_percent\":{ratio:.3},\"shared_wins\":{wins},\"digest_parity\":true}}");
    Ok(())
}
fn run()->Result<(),String>{
    let a:Vec<String>=std::env::args().collect();
    if a.len()!=3||!matches!(a[1].as_str(),"actual"|"wire"|"bench"){return Err("usage: anvil-intern-probe actual|wire|bench /private/closed/smoke-world".into())}
    let b=Builtins::new().map_err(|e|e.to_string())?;let world=Path::new(&a[2]);
    let input=load(world,&b)?;
    let pointers=input.iter().map(|v|v.packed_indices().as_ptr()as usize).collect::<Vec<_>>();
    let chosen=intern::choose(input,&b,Limits::default()).map_err(|e|format!("intern failed: {:?}",e.error))?;
    if chosen.report.choice!=Choice::Shared{return Err("actual shared candidate not selected".into())}
    let pool=chosen.store.shared().ok_or("no selected pool")?;
    for i in 0..pool.len(){if pool.section(i).ok_or("missing section")?.packed_indices().as_ptr()as usize!=pointers[i]{return Err("packed backing copied".into())}}
    // Fresh private baseline loads AFTER pool stage; outside its logical memory
    // metric and before timing. Verify every canonical cell, not digest only.
    let local=load(world,&b)?;let verified=proof(&local,pool)?;
    match a[1].as_str(){
        "actual"=>actual(&chosen,verified),
        "wire"=>wire(pool).map_err(|_|"private wire write failed".into()),
        "bench"=>{
            bench("full_canonical_scan",local.len()*CELLS,||scan_local(black_box(&local)),||scan_shared(black_box(pool)))?;
            let mut rng=0x03bf9a45d1128f17u64;let mut lookups=Vec::with_capacity(262144);
            for _ in 0..262144{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;lookups.push(((rng as usize)%local.len(),((rng>>32)as usize)%CELLS));}
            bench("random_canonical_lookup",lookups.len(),||random_local(black_box(&local),black_box(&lookups)),||random_shared(black_box(pool),black_box(&lookups)))
        }
        _=>unreachable!(),
    }
}
fn main(){if let Err(e)=run(){eprintln!("anvil intern probe failed: {e}");std::process::exit(1);}}
