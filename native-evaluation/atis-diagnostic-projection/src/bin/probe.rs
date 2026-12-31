// SPDX-License-Identifier: Apache-2.0
//! Host-only authorized closed-file diagnostic; output aggregate counts only.
use anvil_container::{Region,MAX_REGION_BYTES};
use anvil_inflate::{decode_record,MAX_OUTPUT_BYTES};
use anvil_nbt::parse_chunk;
use anvil_typed_import::{Builtins,ImportedSection,import_section,codec,CELLS};
use atis_diagnostic_projection::{self as projection,View,Neighborhood,Stats,Vertex,MAX_VERTICES,DIR,fixtures::{Case,section},oracle};
use std::{fs,io::Read,path::Path,hint::black_box,time::Instant};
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
const MAX_ACTUAL:usize=216;
const MAX_RETAINED:usize=16*1024*1024;
fn actual(world:&Path,b:&Builtins)->Result<(),String>{
    let mut sections:Vec<ImportedSection>=Vec::new();sections.try_reserve_exact(MAX_ACTUAL).map_err(|_|"allocation")?;
    let(mut chunks,mut absent,mut parity,mut encoded_total,mut retained,mut max_import)=(0,0,0,0,0,0);
    for x in -1i32..=1{for z in -1i32..=1{
        let(rx,rz)=(x.div_euclid(32),z.div_euclid(32));let path=world.join("region").join(format!("r.{rx}.{rz}.mca"));
        let raw=read_closed(&path,rx,rz)?;let r=Region::parse(&raw,rx,rz).map_err(|e|format!("{e:?}"))?;
        let record=r.chunk(x,z).map_err(|e|format!("{e:?}"))?;
        let nbt=decode_record(&record,MAX_OUTPUT_BYTES).map_err(|e|format!("{e:?}"))?;
        let chunk=parse_chunk(&nbt,x,z).map_err(|e|format!("{e:?}"))?;
        if chunk.data_version()!=Some(4440){return Err("source version mismatch".into())}
        chunks+=1;
        for s in chunk.sections(){
            if s.blocks().is_none(){absent+=1;continue}
            if sections.len()>=MAX_ACTUAL{return Err("section cap".into())}
            let orig=import_section(&chunk,s.y(),b).map_err(|e|format!("{e:?}"))?;
            let encoded=codec::encode(&orig,false).map_err(|e|format!("{e:?}"))?;
            let decoded=codec::decode(&encoded,b).map_err(|e|format!("{e:?}"))?;let q=decoded.section();
            if orig.section_fingerprint()!=q.section_fingerprint()||orig.palette_fingerprint()!=q.palette_fingerprint()||orig.coverage()!=q.coverage(){return Err("identity mismatch".into())}
            for i in 0..CELLS{
                let a=orig.at(i).ok_or("source cell missing")?;let c=q.at(i).ok_or("decoded cell missing")?;
                if a.identity_key()!=c.identity_key()||a.mapping()!=c.mapping(){return Err("canonical cell mismatch".into())}parity+=1;
            }
            encoded_total+=encoded.len();let bytes=q.memory().retained_capacity_bytes();retained+=bytes;max_import=max_import.max(bytes);
            if retained>MAX_RETAINED{return Err("retained cap".into())}
            sections.push(decoded.into_section());
        }
    }}
    if chunks!=9||sections.len()!=216||absent!=0||parity!=216*CELLS{return Err("authorized fixture coverage mismatch".into())}
    sections.sort_unstable_by_key(|s|s.origin());if sections.windows(2).any(|w|w[0].origin()==w[1].origin()){return Err("duplicate section".into())}
    let views=sections.iter().map(View::new).collect::<Result<Vec<_>,_>>().map_err(|e|format!("{e:?}"))?;
    let class_bytes:usize=views.iter().map(View::class_backing_bytes).sum();
    if retained+class_bytes>MAX_RETAINED{return Err("class cap".into())}
    let mut total=Stats::default();let(mut vertices,mut max_vertices,mut max_capacity,mut nonempty)=(0,0,0,0);let(mut cached,mut direct)=(Vec::new(),Vec::new());
    for (i,c) in sections.iter().enumerate(){
        let neighbors=DIR.map(|d|{let o=c.origin();let q=std::array::from_fn(|k|o[k]+d[k]*16);sections.binary_search_by_key(&q,|s|s.origin()).ok().map(|j|&views[j])});
        let n=Neighborhood::new(&views[i],neighbors).map_err(|e|format!("{e:?}"))?;
        let s=projection::build::<false>(&n,&mut cached,MAX_VERTICES).map_err(|e|format!("{e:?}"))?;
        let ref_s=projection::build::<true>(&n,&mut direct,MAX_VERTICES).map_err(|e|format!("{e:?}"))?;
        if s!=ref_s||cached!=direct||cached.capacity()!=direct.capacity(){return Err("direct projection mismatch".into())}
        oracle::check(&n,&cached,s);total.add(s);vertices+=cached.len();max_vertices=max_vertices.max(cached.len());max_capacity=max_capacity.max(cached.capacity());nonempty+=usize::from(!cached.is_empty());
    }
    if total.cells()!=parity as u64||!total.consistent(){return Err("aggregate conservation".into())}
    // Aggregate only. No actual mesh, coordinate, real state keys, raw
    // fingerprints, region bytes or screenshots are exported.
    println!("{{\"status\":\"exact_diagnostic_projection\",\"chunks\":{chunks},\"sections\":{},\"exact_cell_roundtrips\":{parity},\"air_cells\":{},\"stone_cells\":{},\"dirt_cells\":{},\"unsupported_cells\":{},\"known_faces\":{},\"hidden_supported_faces\":{},\"deferred_missing_faces\":{},\"deferred_unsupported_faces\":{},\"ordered_vertices\":{vertices},\"nonempty_projected_sections\":{nonempty},\"max_section_vertices\":{max_vertices},\"scratch_capacity_vertices\":{max_capacity},\"encoded_total_bytes\":{encoded_total},\"decoded_retained_bytes\":{retained},\"max_import_bytes\":{max_import},\"class_backing_bytes\":{class_bytes},\"world_written\":false,\"gameplay_active\":false}}",sections.len(),total.air_cells,total.stone_cells,total.dirt_cells,total.unsupported_cells,total.known_faces,total.hidden_supported_faces,total.deferred_missing_faces,total.deferred_unsupported_faces);
    Ok(())
}
fn authored(b:&Builtins){
    let mut total=Stats::default();let mut count=0;let mut max_vertices=0;let mut max_cap=0;let mut classes=0;
    for (seed,o)in [(5,[-32,-16,-16]),(6,[0,16,0]),(7,[29_999_968,0,-29_999_984]),(8,[-29_999_984,0,29_999_968])]{
        for case in [Case::Air,Case::Stone,Case::Dirt,Case::Unsupported,Case::Sparse,Case::Checker,Case::Mixed,Case::Layered]{
            let c=section(b,o,case,seed,true);let neighbors=DIR.map(|d|section(b,std::array::from_fn(|i|o[i]+d[i]*16),if case==Case::Stone||case==Case::Dirt{Case::Air}else{Case::Mixed},seed,false));
            let cv=View::new(&c).unwrap();let v=neighbors.each_ref().map(|s|View::new(s).unwrap());classes=classes.max(cv.class_backing_bytes()+v.iter().map(View::class_backing_bytes).sum::<usize>());
            let mut out=Vec::new();let mut direct=Vec::new();
            for sides in [v.each_ref().map(Some),[Some(&v[0]),None,Some(&v[2]),None,Some(&v[4]),None],[None;6]]{
                let n=Neighborhood::new(&cv,sides).unwrap();let s=projection::build::<false>(&n,&mut out,MAX_VERTICES).unwrap();let ref_s=projection::build::<true>(&n,&mut direct,MAX_VERTICES).unwrap();assert_eq!(s,ref_s);assert_eq!(out,direct);assert_eq!(out.capacity(),direct.capacity());oracle::check(&n,&out,s);total.add(s);count+=1;max_vertices=max_vertices.max(out.len());max_cap=max_cap.max(out.capacity());
            }
        }
    }
    println!("PASS authored diagnostic {count} projections / {} cells / {} exact ordered vertices, known {} hidden {} deferred missing {} unsupported {}, max vertices {max_vertices} cap {max_cap}, max class bytes {classes}",total.cells(),total.known_faces*6,total.known_faces,total.hidden_supported_faces,total.deferred_missing_faces,total.deferred_unsupported_faces);
}
#[cfg(all(target_os="linux",target_arch="x86_64"))]
fn cpu()->u64{
    #[repr(C)]struct Ts{sec:i64,ns:i64}
    unsafe extern "C"{fn clock_gettime(id:i32,t:*mut Ts)->i32;}
    let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64
}
#[cfg(all(target_os="linux",target_arch="x86_64"))]
fn hash(v:&[Vertex])->u64{
    let mut h=0xcbf29ce484222325u64;for x in v{for b in x.xyz.into_iter().chain([x.tag]){h^=u64::from(b);h=h.wrapping_mul(0x100000001b3)}}h
}
#[cfg(all(target_os="linux",target_arch="x86_64"))]
#[inline(never)]fn sample<const DIRECT:bool>(n:&Neighborhood<'_,'_>,iterations:usize)->(u64,u128,usize,u64,Stats){
    let mut out=Vec::new();let mut st=projection::build::<DIRECT>(n,&mut out,MAX_VERTICES).unwrap();
    let c=cpu();let w=Instant::now();
    for _ in 0..iterations{st=black_box(projection::build::<DIRECT>(black_box(n),&mut out,MAX_VERTICES).unwrap());black_box(&out);}
    (cpu()-c,w.elapsed().as_nanos(),out.capacity(),hash(&out),st)
}
#[cfg(all(target_os="linux",target_arch="x86_64"))]
fn bench(b:&Builtins){
    println!("case,pair,order,iterations,vertices,a_cpu_ns,b_cpu_ns,a_wall_ns,b_wall_ns,a_capacity,b_capacity,class_bytes,digest");
    for (name,case,neighbor,missing,iterations)in [
        ("sparse",Case::Sparse,Case::Mixed,false,128),("full_known",Case::Stone,Case::Air,false,128),
        ("full_unknown",Case::Dirt,Case::Unsupported,false,128),("full_missing",Case::Stone,Case::Air,true,128),
        ("checker",Case::Checker,Case::Mixed,false,64),("mixed",Case::Mixed,Case::Layered,false,128),("empty",Case::Air,Case::Mixed,false,128)
    ]{
        let o=[-16,0,16];let c=section(b,o,case,101,false);let cv=View::new(&c).unwrap();
        let adjacent=DIR.map(|d|section(b,std::array::from_fn(|i|o[i]+d[i]*16),neighbor,102,true));
        let v=adjacent.each_ref().map(|s|View::new(s).unwrap());let sides=if missing{[None;6]}else{v.each_ref().map(Some)};
        let n=Neighborhood::new(&cv,sides).unwrap();
        let class_bytes=cv.class_backing_bytes()+if missing{0}else{v.iter().map(View::class_backing_bytes).sum::<usize>()};
        let(mut a,mut c)=(Vec::new(),Vec::new());let sa=projection::build::<true>(&n,&mut a,MAX_VERTICES).unwrap();let sb=projection::build::<false>(&n,&mut c,MAX_VERTICES).unwrap();assert_eq!(sa,sb);assert_eq!(a,c);oracle::check(&n,&c,sb);
        let expected=hash(&c);let _=sample::<true>(&n,iterations);let _=sample::<false>(&n,iterations);
        for i in 0..16{
            let (x,y,order)=if i%2==0{(sample::<true>(&n,iterations),sample::<false>(&n,iterations),"AB")}else{let y=sample::<false>(&n,iterations);(sample::<true>(&n,iterations),y,"BA")};
            assert_eq!((x.2,x.3,x.4),(y.2,y.3,y.4));assert_eq!(x.3,expected);assert_eq!(x.4,sb);
            println!("{name},{i},{order},{iterations},{},{},{},{},{},{},{},{class_bytes},{expected:016x}",c.len(),x.0,y.0,x.1,y.1,x.2,y.2);
        }
    }
}
fn run()->Result<(),String>{
    let a:Vec<String>=std::env::args().collect();let b=Builtins::new().map_err(|e|format!("{e:?}"))?;
    match a.as_slice(){
        [_,m]if m=="authored"=>{authored(&b);Ok(())},
        [_,m,p]if m=="actual"=>actual(Path::new(p),&b),
        #[cfg(all(target_os="linux",target_arch="x86_64"))]
        [_,m]if m=="bench"=>{bench(&b);Ok(())},
        _=>Err("usage: atis-diagnostic-probe authored | actual /authorized/closed/world | bench".into())
    }
}
fn main(){if let Err(e)=run(){eprintln!("diagnostic projection failed: {e}");std::process::exit(1)}}
