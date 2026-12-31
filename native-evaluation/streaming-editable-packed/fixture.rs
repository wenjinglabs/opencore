// SPDX-License-Identifier: Apache-2.0
//! Authored original synthetic SWD1 using actual generator and store.
use crate::{owner::{Key,Registry,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES},section_play::{Frame,ORIGINAL},delta,generator,durable::DurableSession,filesdir};
use std::{fs::{self,File,DirBuilder},path::PathBuf,os::unix::fs::{PermissionsExt,DirBuilderExt},sync::atomic::{AtomicU64,Ordering}};
pub const SEED:i32=2027;pub const ID:[u8;16]=*b"OC_PACKED_DEMO01";
pub const CENTER:Key=Key{x:-1,z:-1};
pub const SPAWN:[f32;3]=[8.5,1.01,8.5];pub const SEAM:[f32;3]=[15.5,1.01,13.5];
pub const OL:OwnerLimits=OwnerLimits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES};
static NEXT:AtomicU64=AtomicU64::new(1);
pub struct Temp(pub PathBuf);
impl Temp{
    pub fn new()->Self{
        let p=std::env::temp_dir().join(format!("opencore-packed-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        DirBuilder::new().mode(0o700).create(&p).unwrap();fs::set_permissions(&p,fs::Permissions::from_mode(0o771)).unwrap();Self(p)
    }
    pub fn fd(&self)->File{File::open(&self.0).unwrap()}
    pub fn primary(&self)->Vec<u8>{fs::read(self.0.join(filesdir::PRIVATE_CHILD).join("streaming-world-delta-v1/world.swd1")).unwrap()}
}
impl Drop for Temp{fn drop(&mut self){let _=fs::set_permissions(&self.0,fs::Permissions::from_mode(0o700));let _=fs::remove_dir_all(&self.0);}}
pub fn reg()->Registry{Registry::new(&ORIGINAL).unwrap()}
pub fn dl()->delta::Limits{generator::saveable_limits(delta::MAX_ENTRIES).unwrap()}
pub fn wire(reg:&Registry,kind:&str,n:usize)->Vec<u8>{
    let id=generator::identity(reg,SEED,ID).unwrap();let mut d=delta::Delta::new(id,dl()).unwrap();
    assert!(n<=delta::MAX_ENTRIES);
    if n>0{
        for x in -2..=0{for z in -2..=0{
            // Always preserve actual central spawn; only surrounding
            // sections authored unlike generated source. Same signed
            // near-center maximum checker workload as Android contract.
            if (x,z)==(-1,-1){continue}
            for cell in 0..4096{
                let k=delta::Key{x,z,cell:cell as u16};let a=cell%16;let y=cell/256;let b=cell/16%16;
                let base=generator::base(id,k);
                let next=match kind{"checker"=>if(a+b+y)&1==0{7}else{0},"empty"=>0,"solid"=>3,_=>panic!("fixture")};
                if base==next||d.entries().len()==n{continue}
                assert!(d.edit(d.revision(),k,base,next,&generator::base).unwrap());
            }
        }}
        if kind=="checker"||kind=="solid"{assert_eq!(d.entries().len(),n)}
    }
    let b=d.encode(&generator::base).unwrap();let got=delta::Delta::decode(&b,id,dl(),&generator::base).unwrap();assert_eq!(got.entries(),d.entries());b
}
pub fn open<'r>(reg:&'r Registry,wire:&[u8],pose:[f32;3])->(Temp,DurableSession<'r>){
    let id=generator::identity(reg,SEED,ID).unwrap();let base=delta::Delta::new(id,dl()).unwrap().encode(&generator::base).unwrap();
    let p=Temp::new();
    let mut store=filesdir::open_app_files_dir(p.fd(),id,dl(),generator::base as fn(delta::Identity,delta::Key)->u8).unwrap();
    assert!(store.create(&base).unwrap().changed);
    if wire!=base{assert!(store.update(&base,wire).unwrap().changed)}
    let actual=store.load().unwrap();assert_eq!(actual.bytes,wire);drop(store);
    let s=DurableSession::open(p.fd(),reg,Frame::new(CENTER,1,0).unwrap(),OL,dl(),SEED,ID,pose).unwrap();s.game().verify_resident().unwrap();
    assert_eq!(s.info().last_verified_digest,crate::durable::sha256(wire));assert_eq!(p.primary(),wire);
    (p,s)
}
pub fn save(s:&mut DurableSession<'_>){
    let i=s.info();let q=s.save(i.live_revision,i.last_verified_digest).unwrap();
    assert_eq!(q.revision,s.info().saved_revision);
}
pub fn close(s:DurableSession<'_>){assert!(s.try_close().is_ok(),"strict close")}
pub fn aim(s:&mut DurableSession<'_>,seam:bool){
    let(yaw,pitch)=if seam{(std::f32::consts::FRAC_PI_2,-0.24)}else{(0.,0.5)};
    s.movement(0.,0.,0.,yaw,pitch,false).unwrap();s.select(7).unwrap();
}
