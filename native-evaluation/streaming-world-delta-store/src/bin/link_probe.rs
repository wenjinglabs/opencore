//! Authored synthetic temporary-directory full SWD store link proof only.
//! No caller path or actual save accepted.
use streaming_world_delta_store::{delta::{Identity,Limits,Key,Delta},store::{DeltaStore,Part,Status}};
use std::{fs::{self,File,DirBuilder,OpenOptions},io::Write,path::PathBuf,os::unix::fs::{DirBuilderExt,OpenOptionsExt}};
struct Temp(PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn main(){
    let p=std::env::temp_dir().join(format!("swd-store-link-{}",std::process::id()));
    DirBuilder::new().mode(0o700).create(&p).expect("exclusive synthetic temp directory");let temp=Temp(p);
    let id=Identity{seed:913,generator:[0x13;32],registry:[0x42;32],world:[0x71;16]};
    let limits=Limits{entries:16,peak_backing:64*1024};
    let generate=|id:Identity,k:Key|(id.seed.wrapping_add(k.x).wrapping_add(k.z).wrapping_add(i32::from(k.cell))&7)as u8;
    let mut delta=Delta::new(id,limits).unwrap();let old=delta.encode(&generate).unwrap();
    let k=Key{x:-4,z:3,cell:7};let before=generate(id,k);
    delta.edit(1,k,before,(before+1)%8,&generate).unwrap();let next=delta.encode(&generate).unwrap();
    let mut s=DeltaStore::open_parent(File::open(&temp.0).unwrap(),id,limits,generate).unwrap();
    assert_eq!(s.status().unwrap(),Status::Empty);assert_eq!(s.create(&old).unwrap().revision,1);
    assert_eq!(s.update(&old,&next).unwrap().revision,2);assert_eq!(s.load().unwrap().bytes,next);
    assert!(!s.update(&next,&next).unwrap().changed);
    let dir=temp.0.join("streaming-world-delta-v1");
    // Authored temporary crash-like stage, explicit exact discard.
    let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(dir.join(".world.swd1.pending")).unwrap();
    f.write_all(b"synthetic partial").unwrap();f.sync_all().unwrap();drop(f);
    assert_eq!(s.status().unwrap(),Status::RecoveryRequired);
    s.discard_staging(Part::Pending,b"synthetic partial").unwrap();assert_eq!(s.load().unwrap().bytes,next);
    drop(s);
    // Explicit synthetic external missing-primary scenario only, not user data.
    fs::remove_file(dir.join("world.swd1")).unwrap();
    let mut s=DeltaStore::open_parent(File::open(&temp.0).unwrap(),id,limits,generate).unwrap();
    assert_eq!(s.status().unwrap(),Status::RecoveryRequired);
    s.recover_missing(Part::Previous,&old).unwrap();assert_eq!(s.load().unwrap().bytes,old);
    drop(s);
    println!("synthetic guarded SWD1 durable store link probe ok");
}
