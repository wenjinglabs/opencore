// SPDX-License-Identifier: Apache-2.0
//! Pointer-free C ABI: integer handles and fixed by-value byte blocks only.
//! No caller-controlled raw pointer dereference or exported process pointer.
use crate::{core::{ABI_VERSION,CoreError,MeshInfo,Status,TypedCore},world::SECTION_BYTES};
use std::panic::{catch_unwind,AssertUnwindSafe};
use std::sync::{Mutex,OnceLock};
const MAX_HANDLES:usize=4;
const MAX_STAGED_BYTES:usize=32*1024*1024;

#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Reply{pub status:i32,pub reserved:u32,pub value:u64}
impl Reply{
    fn ok(value:u64)->Self{Self{status:0,reserved:0,value}}
    fn err(s:Status)->Self{Self{status:s.code(),reserved:0,value:0}}
    fn from(r:Result<u64,Status>)->Self{match r{Ok(v)=>Self::ok(v),Err(e)=>Self::err(e)}}
}
#[repr(C)]
#[derive(Clone,Copy)]
pub struct InputChunk{pub len:u32,pub reserved:u32,pub data:[u8;64]}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct OutputChunk{pub status:i32,pub len:u32,pub data:[u8;64]}
impl OutputChunk{
    fn err(s:Status)->Self{Self{status:s.code(),len:0,data:[0;64]}}
    fn ok(data:[u8;64],len:usize)->Self{Self{status:0,len:len as u32,data}}
}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct MeshReply{
    pub status:i32,pub quad_count:u32,pub deferred_count:u32,
    pub unsupported_state:u32,pub local:[i32;3],pub reserved:u32,
}
impl MeshReply{
    fn err(s:Status)->Self{Self{status:s.code(),quad_count:0,deferred_count:0,unsupported_state:u32::MAX,local:[0;3],reserved:0}}
    fn from_result(r:Result<MeshInfo,CoreError>)->Self{
        match r{
            Ok(info)=>Self{status:0,quad_count:info.quad_count as u32,deferred_count:info.deferred_count,
                unsupported_state:u32::MAX,local:[0;3],reserved:0},
            Err(CoreError::Unsupported(u))=>Self{unsupported_state:u.state as u32,local:u.local,..Self::err(Status::Unsupported)},
            Err(e)=>Self::err(e.into()),
        }
    }
}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct MemoryReply{
    pub status:i32,pub reserved:u32,pub sections:u64,pub dense_sections:u64,
    pub payload_bytes:u64,pub metadata_capacity_bytes:u64,pub peak_resident_backing_bytes:u64,
}
impl MemoryReply{
    fn err(s:Status)->Self{Self{status:s.code(),reserved:0,sections:0,dense_sections:0,payload_bytes:0,metadata_capacity_bytes:0,peak_resident_backing_bytes:0}}
}
const _:()=assert!(size_of::<Reply>()==16&&size_of::<InputChunk>()==72&&size_of::<OutputChunk>()==72&&size_of::<MeshReply>()==32&&size_of::<MemoryReply>()==48);
#[derive(Clone,Copy)]enum UploadKind{Mcsr,Snapshot}
enum Transfer{Idle,Upload{kind:UploadKind,expected:usize,bytes:Vec<u8>},Download(Vec<u8>)}
struct Session{core:TypedCore,transfer:Transfer}
impl Session{
    fn ensure_idle(&self)->Result<(),Status>{if matches!(self.transfer,Transfer::Idle){Ok(())}else{Err(Status::Busy)}}
    fn staged_bytes(&self)->usize{match &self.transfer{Transfer::Idle=>0,Transfer::Upload{bytes,..}|Transfer::Download(bytes)=>bytes.capacity()}}
}
struct Table{next:u64,entries:Vec<(u64,Session)>}
static TABLE:OnceLock<Mutex<Table>>=OnceLock::new();
fn table()->&'static Mutex<Table>{TABLE.get_or_init(||Mutex::new(Table{next:1,entries:Vec::new()}))}
fn guarded<T>(f:impl FnOnce(&mut Table)->Result<T,Status>)->Result<T,Status>{
    // A panic never unwinds across C; lock poisoning fails future calls closed.
    // Allocator/process fatal failures remain possible (see README).
    catch_unwind(AssertUnwindSafe(||{
        let mut t=table().lock().map_err(|_|Status::Internal)?;f(&mut t)
    })).unwrap_or(Err(Status::Internal))
}
fn session<T>(h:u64,f:impl FnOnce(&mut Session)->Result<T,Status>)->Result<T,Status>{
    guarded(|t|{let s=t.entries.iter_mut().find(|e|e.0==h).ok_or(Status::NoHandle)?;f(&mut s.1)})
}
fn session_with_budget<T>(h:u64,f:impl FnOnce(&mut Session,usize)->Result<T,Status>)->Result<T,Status>{
    guarded(|t|{
        let total:usize=t.entries.iter().map(|e|e.1.staged_bytes()).sum();
        let free=MAX_STAGED_BYTES.saturating_sub(total);
        let s=t.entries.iter_mut().find(|e|e.0==h).ok_or(Status::NoHandle)?;
        f(&mut s.1,free)
    })
}
#[unsafe(no_mangle)]pub extern "C" fn tc_abi_version()->u32{ABI_VERSION}
#[unsafe(no_mangle)]pub extern "C" fn tc_staged_limit()->u64{MAX_STAGED_BYTES as u64}
#[unsafe(no_mangle)]pub extern "C" fn tc_total_staged_bytes()->Reply{
    Reply::from(guarded(|t|Ok(t.entries.iter().map(|e|e.1.staged_bytes()as u64).sum())))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_staged_bytes(h:u64)->Reply{
    Reply::from(session(h,|s|Ok(s.staged_bytes()as u64)))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_new(section_limit:u32,dense_limit:u32)->Reply{
    Reply::from(guarded(|t|{
        if t.entries.len()>=MAX_HANDLES{return Err(Status::HandleLimit)}
        let core=TypedCore::new(section_limit as usize,dense_limit as usize).map_err(Status::from)?;
        let h=t.next;t.next=t.next.checked_add(1).ok_or(Status::HandleLimit)?;
        t.entries.try_reserve(1).map_err(|_|Status::Allocation)?;
        t.entries.push((h,Session{core,transfer:Transfer::Idle}));Ok(h)
    }))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_free(h:u64)->Reply{
    Reply::from(guarded(|t|{
        let at=t.entries.iter().position(|e|e.0==h).ok_or(Status::NoHandle)?;
        t.entries.swap_remove(at);Ok(0)
    }))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_revision(h:u64)->Reply{
    Reply::from(session(h,|s|Ok(s.core.revision())))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_memory(h:u64)->MemoryReply{
    session(h,|s|{
        let m=s.core.memory();
        Ok(MemoryReply{status:0,reserved:0,sections:m.sections as u64,dense_sections:m.dense_sections as u64,
            payload_bytes:m.payload_bytes as u64,metadata_capacity_bytes:m.metadata_capacity_bytes as u64,
            peak_resident_backing_bytes:m.peak_resident_backing_bytes as u64})
    }).unwrap_or_else(MemoryReply::err)
}
#[unsafe(no_mangle)]pub extern "C" fn tc_get(h:u64,x:i32,y:i32,z:i32)->Reply{
    Reply::from(session(h,|s|s.core.get([x,y,z]).map_err(Status::from)?.map(|id|id.byte()as u64).ok_or(Status::Missing)))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_insert_uniform(h:u64,x:i32,y:i32,z:i32,id:u32)->Reply{
    Reply::from(session(h,|s|{s.ensure_idle()?;s.core.insert_uniform([x,y,z],id).map_err(Status::from)?;Ok(0)}))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_edit(h:u64,x:i32,y:i32,z:i32,id:u32)->Reply{
    Reply::from(session(h,|s|{s.ensure_idle()?;Ok(u64::from(s.core.edit([x,y,z],id).map_err(Status::from)?))}))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_compact_uniform(h:u64,x:i32,y:i32,z:i32)->Reply{
    Reply::from(session(h,|s|{s.ensure_idle()?;Ok(u64::from(s.core.compact_uniform([x,y,z]).map_err(Status::from)?))}))
}
/// Begin one bounded transfer; kind 1=MCSR, 2=MCSW snapshot restore.
#[unsafe(no_mangle)]pub extern "C" fn tc_begin_upload(h:u64,kind:u32,len:u32)->Reply{
    Reply::from(session_with_budget(h,|s,free|{
        s.ensure_idle()?;
        let len=len as usize;
        let kind=match kind{1=>{if len!=SECTION_BYTES{return Err(Status::Length)}UploadKind::Mcsr},
            2=>{if len<16||len>s.core.max_snapshot_bytes(){return Err(Status::Length)}UploadKind::Snapshot},
            _=>return Err(Status::InvalidArgument)};
        if len>free{return Err(Status::TransferBudget)}
        let mut bytes=Vec::new();bytes.try_reserve_exact(len).map_err(|_|Status::Allocation)?;
        if bytes.capacity()>free{return Err(Status::TransferBudget)}
        s.transfer=Transfer::Upload{kind,expected:len,bytes};Ok(len as u64)
    }))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_upload_chunk(h:u64,chunk:InputChunk)->Reply{
    Reply::from(session(h,|s|{
        let Transfer::Upload{expected,bytes,..}=&mut s.transfer else{return Err(Status::NoTransfer)};
        let n=chunk.len as usize;
        if n==0||n>64||chunk.reserved!=0{return Err(Status::InvalidArgument)}
        if n>*expected-bytes.len(){return Err(Status::Length)}
        bytes.extend_from_slice(&chunk.data[..n]);Ok(bytes.len()as u64)
    }))
}
/// Incomplete uploads remain available. Complete uploads are consumed whether
/// validation succeeds or fails. A failed input does not mutate the world.
#[unsafe(no_mangle)]pub extern "C" fn tc_finish_upload(h:u64)->Reply{
    Reply::from(session(h,|s|{
        let Transfer::Upload{expected,bytes,..}=&s.transfer else{return Err(Status::NoTransfer)};
        if bytes.len()!=*expected{return Err(Status::Incomplete)}
        let Transfer::Upload{kind,bytes,..}=std::mem::replace(&mut s.transfer,Transfer::Idle)else{return Err(Status::Internal)};
        match kind{UploadKind::Mcsr=>s.core.import_mcsr(&bytes),UploadKind::Snapshot=>s.core.restore_snapshot(&bytes)}.map_err(Status::from)?;
        Ok(0)
    }))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_prepare_mcsr(h:u64,x:i32,y:i32,z:i32)->Reply{
    Reply::from(session_with_budget(h,|s,free|{
        s.ensure_idle()?;
        if SECTION_BYTES>free{return Err(Status::TransferBudget)}
        let bytes=s.core.export_mcsr([x,y,z]).map_err(Status::from)?;let n=bytes.len();
        if bytes.capacity()>free{return Err(Status::TransferBudget)}
        s.transfer=Transfer::Download(bytes);Ok(n as u64)
    }))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_prepare_snapshot(h:u64)->Reply{
    Reply::from(session_with_budget(h,|s,free|{
        s.ensure_idle()?;
        if s.core.snapshot_upper_bound()>free{return Err(Status::TransferBudget)}
        let bytes=s.core.snapshot().map_err(Status::from)?;let n=bytes.len();
        if bytes.capacity()>free{return Err(Status::TransferBudget)}
        s.transfer=Transfer::Download(bytes);Ok(n as u64)
    }))
}
/// Read up to 64 immutable bytes. Offset==length returns EOF/len=0; >length
/// fails. Tail always zero-padded; caller releases explicitly.
#[unsafe(no_mangle)]pub extern "C" fn tc_read_transfer(h:u64,offset:u32)->OutputChunk{
    session(h,|s|{
        let Transfer::Download(bytes)=&s.transfer else{return Err(Status::NoTransfer)};
        let start=offset as usize;if start>bytes.len(){return Err(Status::Range)}
        let n=(bytes.len()-start).min(64);let mut data=[0;64];data[..n].copy_from_slice(&bytes[start..start+n]);
        Ok(OutputChunk::ok(data,n))
    }).unwrap_or_else(OutputChunk::err)
}
#[unsafe(no_mangle)]pub extern "C" fn tc_clear_transfer(h:u64)->Reply{
    Reply::from(session(h,|s|{let was=!matches!(s.transfer,Transfer::Idle);s.transfer=Transfer::Idle;Ok(u64::from(was))}))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_build_mesh(h:u64,x:i32,y:i32,z:i32,mode:u32)->MeshReply{
    session(h,|s|{
        s.core.invalidate_mesh();s.ensure_idle()?;Ok(MeshReply::from_result(s.core.build_raw([x,y,z],mode)))
    }).unwrap_or_else(MeshReply::err)
}
#[unsafe(no_mangle)]pub extern "C" fn tc_mesh_info(h:u64)->MeshReply{
    session(h,|s|Ok(MeshReply::from_result(s.core.mesh_info()))).unwrap_or_else(MeshReply::err)
}
#[unsafe(no_mangle)]pub extern "C" fn tc_mesh_quad(h:u64,index:u32)->Reply{
    Reply::from(session(h,|s|Ok(u64::from_le_bytes(s.core.mesh_quad(index as usize).map_err(Status::from)?))))
}
#[unsafe(no_mangle)]pub extern "C" fn tc_mesh_chunk(h:u64,start_quad:u32)->OutputChunk{
    session(h,|s|{
        let(data,n)=s.core.mesh_quad_chunk(start_quad as usize).map_err(Status::from)?;
        Ok(OutputChunk::ok(data,n))
    }).unwrap_or_else(OutputChunk::err)
}
#[unsafe(no_mangle)]pub extern "C" fn tc_mesh_deferred_row(h:u64,face:u32,row:u32)->Reply{
    Reply::from(session(h,|s|Ok(s.core.mesh_deferred_row(face as usize,row as usize).map_err(Status::from)?as u64)))
}
