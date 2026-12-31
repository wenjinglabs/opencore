#![allow(dead_code)]
use std::{collections::{BTreeSet,BTreeMap,HashMap,HashSet},sync::Arc};
mod fast_hash { pub type FxHashMap<K,V> = std::collections::HashMap<K,V>; }
mod section_mask; use section_mask::SectionMask;
mod bounded; use bounded::nearest_first;
include!("dirty.rs");
type Key=(i32,i32,i32);
type Col=(i32,i32);
#[derive(Default)] struct World { dirty_sections:DirtySections, missing:HashSet<Col> }
struct Region(Col);
#[derive(Default)] struct MeshSettings {
    nether:bool,shader_pack_lighting:bool,separate_ao:bool,shader_pack:bool,zoom:u32,blend_radius:i32,
    smooth_lighting:bool,cutout_leaves:bool,opaque_ice:bool,translucent_layers:Arc<[bool]>,leaf_culling:u32,
}
enum Job {Mesh(i32,i32,i32,Arc<Region>,u64,MeshSettings)}
#[derive(Default)] struct Stage {
    workers:usize,meshing:HashMap<Key,u64>,upload_backlog:usize,meshed:HashSet<Col>,sequence:u64,
    nether_shading:bool,shader_pack_lighting:bool,separate_ao:bool,shader_pack:bool,biome_zoom:u32,
    biome_blend:i32,smooth_lighting:bool,cutout_leaves:bool,opaque_ice:bool,translucent_layers:Arc<[bool]>,leaf_culling:u32,
    jobs:Vec<Job>,center:i32,
}
impl Stage {
    fn region(w:&World,x:i32,z:i32)->Option<Arc<Region>> {(!w.missing.contains(&(x,z))).then(||Arc::new(Region((x,z))))}
    fn submit(&mut self,at:Option<Col>,bias:i64,job:Job){let Job::Mesh(x,_sy,z,r,seq,_) = &job;assert_eq!(at,Some((*x,*z)));assert_eq!(r.0,(*x,*z));assert_eq!(*seq,self.sequence);assert!(bias==0||bias==2);self.jobs.push(job);}
    fn update(&mut self,world:&mut World){
        let mut candidates:Vec<(i64,i32,i32,SectionMask)>=world.dirty_sections.columns().map(|((x,z),s)|((i64::from(x)-i64::from(self.center)).pow(2)+i64::from(z).pow(2),x,z,s)).collect();
        /* EXACT_ADMISSION */
    }
}
fn dirty(w:&World)->BTreeSet<Key>{w.dirty_sections.columns().flat_map(|((x,z),s)|s.iter().map(move |sy|(x,sy as i32,z))).collect()}
fn run_step(s:&mut Stage,w:&mut World)->Vec<Key>{
    let original=dirty(w);let start=s.jobs.len();let room=(s.workers*32).saturating_sub(s.meshing.len()+s.upload_backlog);
    let mut columns:BTreeMap<(i64,i32,i32),Vec<Key>>=BTreeMap::new();
    for &key@(x,_,z) in &original{columns.entry(((i64::from(x)-i64::from(s.center)).pow(2)+i64::from(z).pow(2),x,z)).or_default().push(key);}
    let mut oracle:Vec<Key>=columns.into_iter().take(room).filter(|((_,x,z),_)|!w.missing.contains(&(*x,*z))).flat_map(|(_,keys)|keys).collect();
    if cfg!(soft) && oracle.len()>room && room!=0 {let (last_x,_,last_z)=oracle[room-1];
        let count=room+oracle[room..].iter().take_while(|(x,_,z)|(*x,*z)==(last_x,last_z)).count();oracle.truncate(count);}
    if cfg!(candidate){oracle.truncate(room);}
    s.update(w);
    let added:Vec<Key>=s.jobs[start..].iter().map(|Job::Mesh(x,y,z,_,seq,_)|{assert_eq!(s.meshing[&(*x,*y,*z)],*seq);(*x,*y,*z)}).collect();
    assert_eq!(oracle,added);
    let keep=original.difference(&added.iter().copied().collect()).copied().collect();assert_eq!(dirty(w),keep);added
}
fn case(name:&str,cols:usize,n:usize,workers:usize,backlog:usize)->(usize,usize){
    let mut w=World::default();for x in 0..cols as i32{w.dirty_sections.insert_column_mask((x,0),SectionMask::below(n));}
    let mut s=Stage{workers,upload_backlog:backlog,..Default::default()};let mut seen=BTreeSet::new();let mut rounds=0;let mut first=0;let mut peak=0;let mut regions=0;let mut first_regions=0;
    while !w.dirty_sections.is_empty(){
        let jobs=run_step(&mut s,&mut w);assert!(!jobs.is_empty());let refs:BTreeSet<_>=s.jobs.iter().map(|Job::Mesh(_,_,_,r,_,_)|Arc::as_ptr(r)).collect();
        if rounds==0{first=jobs.len();first_regions=refs.len();} rounds+=1;peak=peak.max(jobs.len());regions+=refs.len();
        for k in jobs{assert!(seen.insert(k));}s.meshing.clear();s.jobs.clear();
    }assert_eq!(seen.len(),cols*n);println!("{name}: unique={} first_jobs={first} first_regions={first_regions} peak_per_pass={peak} drained_passes={rounds} summed_regions={regions}",seen.len());
    (first,rounds)
}
fn main(){
    let new=cfg!(candidate);assert_eq!(case("dense24",128,24,2,0),if new{(64,48)}else if cfg!(soft){(72,43)}else{(1536,2)});
    assert_eq!(case("sparse",128,1,2,0),(64,2));
    assert_eq!(case("saturated_tall",1,254,1,31),if new{(1,254)}else{(254,1)});
    let mut s=Stage{workers:1,upload_backlog:32,..Default::default()};let mut w=World::default();w.dirty_sections.insert_column_mask((0,0),SectionMask::ALL);
    assert!(run_step(&mut s,&mut w).is_empty());assert_eq!(dirty(&w).len(),256);s.upload_backlog=31;w.missing.insert((0,0));assert!(run_step(&mut s,&mut w).is_empty());assert_eq!(dirty(&w).len(),256);
    // With a one-job allowance, repeatedly invalidating the lowest section may defer higher sections indefinitely.
    w.missing.clear();for _ in 0..16 {w.dirty_sections.insert((0,0,0));run_step(&mut s,&mut w);s.meshing.clear();s.jobs.clear();}
    println!("continuous_low_edit: residual={} after_16_passes",dirty(&w).len());assert_eq!(dirty(&w).len(),if new{255}else{0});
    // Latest-sequence keys do not count older, undrained instances of jobs for an edited section.
    let mut w=World::default();let mut s=Stage{workers:1,..Default::default()};for _ in 0..128{w.dirty_sections.insert((1,6,1));run_step(&mut s,&mut w);}
    assert_eq!(s.meshing.len(),1);assert_eq!(s.jobs.len(),128);println!("same_key: tracked_latest=1 submitted_undrained=128 (not a global job cap)");
    let mut w=World::default();let mut s=Stage{workers:2,..Default::default()};let mut seed=128932u64;
    let mut rnd=|limit:u64|{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed%limit};
    for _round in 0..800 {
        for _ in 0..rnd(20){let key=(rnd(18)as i32,rnd(256)as i32,rnd(5)as i32);w.dirty_sections.insert(key);}
        s.center=rnd(18)as i32;s.upload_backlog=rnd(66)as usize;w.missing.clear();w.missing.insert((rnd(18)as i32,rnd(5)as i32));
        run_step(&mut s,&mut w);s.meshing.clear();s.jobs.clear();
    }
    println!("800 deterministic moving-centre/backpressure/dirty-mask passes: matched independent sorted-per-section oracle; no lost sections");
}
