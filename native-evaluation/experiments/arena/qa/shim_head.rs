// Original probe. Buffers are logical allocations; one identity word per 256 vertices.
#![allow(dead_code,private_interfaces)]
use std::{cell::{Cell,RefCell},collections::BTreeMap,rc::Rc};
const GRAIN:u64=256;
const PAGE_BYTES:u64=256<<20;
const M:u64=1<<20;
const STRIDE:u64=32;
type Device=wgpu::Device;
#[derive(Default)]
struct Stats{bytes:Cell<u64>,peak:Cell<u64>,made:Cell<u64>,copies:Cell<u64>,copy_n:Cell<u64>,fail_geom:Cell<u64>,fail_side:Cell<u64>}
#[derive(Default)]
struct Sim{stats:Rc<Stats>,deny_geom_bytes:Cell<u64>,deny_geom_count:Cell<u64>,deny_side_count:Cell<u64>,max_side:Cell<u64>}
mod wgpu{
    use super::*;
    pub struct BufferUsages; impl BufferUsages{pub const STORAGE:Self=Self;pub const COPY_SRC:Self=Self;pub const COPY_DST:Self=Self;}
    impl std::ops::BitOr for BufferUsages{type Output=Self;fn bitor(self,_:Self)->Self{Self}}
    pub type Device=Sim;
    pub struct Limits{pub max_storage_buffer_binding_size:u64}
    pub struct Inner{pub stats:Rc<Stats>,pub bytes:u64,pub ids:RefCell<Vec<u32>>}
    impl Drop for Inner{fn drop(&mut self){self.stats.bytes.set(self.stats.bytes.get()-self.bytes)}}
    #[derive(Clone)]pub struct Buffer(pub Rc<Inner>);
    impl Buffer{
        pub fn size(&self)->u64{self.0.bytes}
        fn new(d:&Device,bytes:u64,slot:u64)->Self{
            let s=&d.stats; s.bytes.set(s.bytes.get()+bytes);s.peak.set(s.peak.get().max(s.bytes.get()));s.made.set(s.made.get()+1);
            assert_eq!(bytes%slot,0);
            Self(Rc::new(Inner{stats:s.clone(),bytes,ids:RefCell::new(vec![0;(bytes/slot)as usize])}))
        }
    }
    impl Device{
        pub fn limits(&self)->Limits{Limits{max_storage_buffer_binding_size:self.max_side.get()}}
        pub fn buffer(&self,b:u64,side:bool)->Option<Buffer>{
            let (count,fail)=if side{(&self.deny_side_count,&self.stats.fail_side)}else{(&self.deny_geom_count,&self.stats.fail_geom)};
            if count.get()>0&&(side||self.deny_geom_bytes.get()==0||self.deny_geom_bytes.get()==b){count.set(count.get()-1);fail.set(fail.get()+1);return None}
            Some(Buffer::new(self,b,GRAIN*if side{2}else{STRIDE}))
        }
    }
    #[derive(Default)]pub struct CommandEncoder(pub Vec<Buffer>);
    impl CommandEncoder{
        pub fn copy_buffer_to_buffer(&mut self,src:&Buffer,a:u64,dst:&Buffer,b:u64,n:u64){
           assert_eq!((a,b,n),(0,0,src.size()));assert!(n<=dst.size());
           let old=src.0.ids.borrow();dst.0.ids.borrow_mut()[..old.len()].copy_from_slice(&old);
           let s=&src.0.stats;s.copies.set(s.copies.get()+n);s.copy_n.set(s.copy_n.get()+1);
           self.0.extend([src.clone(),dst.clone()]);
        }
    }
}
fn try_create(d:&Device,_:&str,n:u64,_:wgpu::BufferUsages)->Option<wgpu::Buffer>{d.buffer(n,true)}
impl Arena{fn create(&mut self,d:&Device,c:u64,_spill:bool)->Option<(wgpu::Buffer,bool)>{self.take_spare(c).or_else(||d.buffer(c*self.stride,false)).map(|b|(b,false))}}
