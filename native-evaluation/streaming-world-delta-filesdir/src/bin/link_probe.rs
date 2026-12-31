//! Synthetic temp fixture only, no caller path or actual save accepted.
use streaming_world_delta_filesdir::{open_app_files_dir,PRIVATE_CHILD};
use streaming_world_delta_store::{delta::{Identity,Limits,Key,Delta},store::{Status,Part}};
use std::{fs::{self,File,DirBuilder},path::PathBuf,os::unix::fs::{DirBuilderExt,PermissionsExt,MetadataExt}};
struct Temp(PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn main(){
    let p=std::env::temp_dir().join(format!("swd-filesdir-link-{}",std::process::id()));
    DirBuilder::new().mode(0o700).create(&p).expect("exclusive synthetic temp directory");
    let temp=Temp(p);
    // Synthetic framework mode only.
    fs::set_permissions(&temp.0,fs::Permissions::from_mode(0o771)).unwrap();
    let id=Identity{seed:913,generator:[0x13;32],registry:[0x42;32],world:[0x71;16]};
    let limits=Limits{entries:16,peak_backing:64*1024};
    let base=|id:Identity,k:Key|(id.seed.wrapping_add(k.x).wrapping_add(k.z).wrapping_add(i32::from(k.cell))&7)as u8;
    let mut d=Delta::new(id,limits).unwrap();let a=d.encode(&base).unwrap();
    let k=Key{x:-4,z:3,cell:7};let b=base(id,k);d.edit(1,k,b,(b+1)%8,&base).unwrap();let next=d.encode(&base).unwrap();
    let mut store=open_app_files_dir(File::open(&temp.0).unwrap(),id,limits,base).unwrap();
    assert_eq!(store.status().unwrap(),Status::Empty);store.create(&a).unwrap();store.update(&a,&next).unwrap();
    assert_eq!(store.load().unwrap().bytes,next);
    assert_eq!(store.inspect().unwrap().entry(Part::Previous).raw_bytes().unwrap(),a);
    drop(store);
    assert_eq!(fs::metadata(&temp.0).unwrap().mode()&0o7777,0o771);
    assert_eq!(fs::metadata(temp.0.join(PRIVATE_CHILD)).unwrap().mode()&0o7777,0o700);
    println!("synthetic anchored 0771 filesDir adapter -> guarded SWD1 create/update/load link probe ok");
}
