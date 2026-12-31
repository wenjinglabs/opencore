// SPDX-License-Identifier: Apache-2.0
//! Separate NWP1 pair store. Does not alter or read legacy/VXS2 live stores.
//! No hardlinks: all files single-link, no-clobber renameat2 for new/recovery.
use crate::{pair::{self,Info,MIN_BYTES,MAX_BYTES},slots::{self,Catalog},manifest::Pack};
use std::{ffi::{c_char,c_int,c_long,CStr,CString},fs::File,io::{self,Read,Write},
    os::{fd::{AsRawFd,FromRawFd},unix::fs::MetadataExt}};
#[cfg(not(any(all(target_os="linux",target_arch="x86_64"),all(any(target_os="linux",target_os="android"),target_arch="aarch64"))))]
compile_error!("NWP1 store tested Linux x86_64, cross-compiled Android arm64 only");
const RDONLY:c_int=0;const WRONLY:c_int=1;const RDWR:c_int=2;
const CREAT:c_int=0o100;const EXCL:c_int=0o200;const NONBLOCK:c_int=0o4000;const CLOEXEC:c_int=0o2000000;
#[cfg(target_arch="x86_64")]const NOFOLLOW:c_int=0o400000;
#[cfg(target_arch="x86_64")]const DIRECTORY:c_int=0o200000;
#[cfg(target_arch="aarch64")]const NOFOLLOW:c_int=0o100000;
#[cfg(target_arch="aarch64")]const DIRECTORY:c_int=0o40000;
#[cfg(target_arch="x86_64")]const SYS_RENAMEAT2:c_long=316;
#[cfg(target_arch="aarch64")]const SYS_RENAMEAT2:c_long=276;
const RENAME_NOREPLACE:c_long=1;
const LOCK_EX:c_int=2;const LOCK_NB:c_int=4;
const CHILD:&CStr=c"native-inventory-world-pairs-v1";
unsafe extern "C"{
    fn mkdirat(dirfd:c_int,name:*const c_char,mode:u32)->c_int;
    fn openat(dirfd:c_int,name:*const c_char,flags:c_int,...)->c_int;
    fn renameat(olddir:c_int,oldname:*const c_char,newdir:c_int,newname:*const c_char)->c_int;
    fn syscall(number:c_long,...)->c_long;
    fn unlinkat(dirfd:c_int,name:*const c_char,flags:c_int)->c_int;
    fn flock(fd:c_int,operation:c_int)->c_int;
    fn geteuid()->u32;
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Part{Primary,Previous,Pending,BackupPending}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Invalid{Type,Ownership,Links,Length,Codec(pair::Error),Io(io::ErrorKind)}
#[derive(Debug,PartialEq,Eq)]
pub enum Entry{Missing,Valid{info:Info,bytes:Vec<u8>},Invalid(Invalid)}
#[derive(Debug,PartialEq,Eq)]
pub struct Inspection{pub primary:Entry,pub previous:Entry,pub pending:Entry,pub backup_pending:Entry}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Status{Empty,Ready,RecoveryRequired,Unavailable,Incompatible,Corrupt}
impl Inspection{
    pub fn status(&self)->Status{
        match self.primary{
            Entry::Invalid(Invalid::Type|Invalid::Ownership|Invalid::Links|Invalid::Io(_))=>Status::Unavailable,
            Entry::Invalid(Invalid::Codec(e)) if incompatible(e)=>Status::Incompatible,
            Entry::Invalid(_)=>Status::Corrupt,
            Entry::Missing if self.previous==Entry::Missing&&self.pending==Entry::Missing&&self.backup_pending==Entry::Missing=>Status::Empty,
            Entry::Missing=>Status::RecoveryRequired,
            Entry::Valid{..} if self.pending!=Entry::Missing||self.backup_pending!=Entry::Missing||matches!(self.previous,Entry::Invalid(_))=>Status::RecoveryRequired,
            Entry::Valid{..}=>Status::Ready,
        }
    }
}
fn incompatible(e:pair::Error)->bool{
    matches!(e,pair::Error::PackMismatch|pair::Error::RegistryMismatch|pair::Error::PolicyMismatch|
        pair::Error::World(slots::Error::PackMismatch|slots::Error::RegistryMismatch|slots::Error::PolicyMismatch)|
        pair::Error::Inventory(crate::crafting::Error::PackMismatch))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Slot,Directory,Busy,Conflict,Generation,NotReady(Status),InvalidBytes(pair::Error),
    InvalidEntry(Part,Invalid),Io(&'static str,io::ErrorKind),
    /// Primary may already contain a different complete valid generation.
    Indeterminate(&'static str,io::ErrorKind),
}
type R<T>=Result<T,Error>;
fn slot_ok(slot:u8)->R<()>{if slot==0||slot as usize>=slots::SLOT_COUNT{Err(Error::Slot)}else{Ok(())}}
fn name(slot:u8,p:Part)->R<CString>{
    slot_ok(slot)?;
    Ok(CString::new(match p{
        Part::Primary=>format!("pair{slot}.nwp1"),
        Part::Previous=>format!(".pair{slot}.nwp1.previous"),
        Part::Pending=>format!(".pair{slot}.nwp1.pending"),
        Part::BackupPending=>format!(".pair{slot}.nwp1.backup-pending"),
    }).unwrap())
}
fn ioerr(phase:&'static str,e:io::Error)->Error{Error::Io(phase,e.kind())}
fn uncertain(phase:&'static str,e:io::Error)->Error{Error::Indeterminate(phase,e.kind())}
fn uid()->u32{unsafe{geteuid()}}
fn private_dir(f:&File)->R<()>{
    let m=f.metadata().map_err(|e|ioerr("directory-metadata",e))?;
    if !m.is_dir()||m.uid()!=uid()||m.mode()&0o077!=0{return Err(Error::Directory)}Ok(())
}
fn open(d:&File,n:&CStr,flags:c_int)->io::Result<File>{
    // SAFETY: live borrowed dirfd and NUL-terminated fixed name; mode only
    // effective on O_CREAT. Owned fd constructed only for successful open.
    let fd=unsafe{openat(d.as_raw_fd(),n.as_ptr(),flags|NOFOLLOW|CLOEXEC|NONBLOCK,0o600 as c_int)};
    if fd<0{Err(io::Error::last_os_error())}else{Ok(unsafe{File::from_raw_fd(fd)})}
}
fn file_len(f:&File)->Result<u64,Invalid>{
    let m=f.metadata().map_err(|e|Invalid::Io(e.kind()))?;
    if !m.is_file(){return Err(Invalid::Type)}
    if m.uid()!=uid()||m.mode()&0o077!=0{return Err(Invalid::Ownership)}
    if m.nlink()!=1{return Err(Invalid::Links)}Ok(m.len())
}
fn validate(slot:u8,p:&Pack,c:&Catalog,b:&[u8])->R<Info>{slot_ok(slot)?;pair::validate(slot,p,c,b).map_err(Error::InvalidBytes)}
fn read(d:&File,slot:u8,part:Part,p:&Pack,c:&Catalog)->R<Entry>{
    let n=name(slot,part)?;
    let f=match open(d,&n,RDONLY){
        Ok(f)=>f,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok(Entry::Missing),
        Err(e)=>return Ok(Entry::Invalid(Invalid::Io(e.kind()))),
    };
    let size=match file_len(&f){Ok(n)if (MIN_BYTES as u64..=MAX_BYTES as u64).contains(&n)=>n,Ok(_)=>return Ok(Entry::Invalid(Invalid::Length)),Err(e)=>return Ok(Entry::Invalid(e))};
    let mut bytes=Vec::with_capacity(size as usize+1);
    if let Err(e)=f.take(size+1).read_to_end(&mut bytes){return Ok(Entry::Invalid(Invalid::Io(e.kind())))}
    if bytes.len()!=size as usize{return Ok(Entry::Invalid(Invalid::Length))}
    // Identity and both independently checked existing inner payloads.
    Ok(match pair::validate(slot,p,c,&bytes){
        Ok(info)=>Entry::Valid{info,bytes},Err(e)=>Entry::Invalid(Invalid::Codec(e)),
    })
}
fn rename(d:&File,a:&CStr,b:&CStr)->io::Result<()>{
    if unsafe{renameat(d.as_raw_fd(),a.as_ptr(),d.as_raw_fd(),b.as_ptr())}==0{Ok(())}else{Err(io::Error::last_os_error())}
}
fn rename_new(d:&File,a:&CStr,b:&CStr)->io::Result<()>{
    // Linux documented renameat2 RENAME_NOREPLACE. NDK libc wrapper is API30;
    // use architecture-verified syscall numbers on Linux/Android. Every
    // argument passed as ABI-sized long or live C pointer. FS/kernel without
    // support fails closed (no hardlink/overwrite fallback).
    let result=unsafe{syscall(SYS_RENAMEAT2,d.as_raw_fd()as c_long,a.as_ptr(),d.as_raw_fd()as c_long,b.as_ptr(),RENAME_NOREPLACE)};
    if result==0{Ok(())}else{Err(io::Error::last_os_error())}
}
fn unlink(d:&File,a:&CStr)->io::Result<()>{
    if unsafe{unlinkat(d.as_raw_fd(),a.as_ptr(),0)}==0{Ok(())}else{Err(io::Error::last_os_error())}
}
/// Dedicated private child (not existing Android live save path). Cooperative
/// single-process owner + flock excludes other cooperating processes; same
/// UID noncooperative renaming/modification is outside this trust boundary.
pub struct PairStore{dir:File,_lock:File,#[cfg(test)]fault:Option<(String,bool)>}
impl PairStore{
    pub fn open_parent(parent:File)->R<Self>{
        private_dir(&parent)?;
        if unsafe{mkdirat(parent.as_raw_fd(),CHILD.as_ptr(),0o700)}!=0{
            let e=io::Error::last_os_error();if e.kind()!=io::ErrorKind::AlreadyExists{return Err(ioerr("create-child",e))}
        }
        let dir=open(&parent,CHILD,RDONLY|DIRECTORY).map_err(|e|ioerr("open-child",e))?;
        private_dir(&dir)?;
        let lock=open(&dir,c".pair-lock",RDWR|CREAT).map_err(|e|ioerr("open-lock",e))?;
        file_len(&lock).map_err(|e|Error::InvalidEntry(Part::Primary,e))?;
        if unsafe{flock(lock.as_raw_fd(),LOCK_EX|LOCK_NB)}!=0{
            let e=io::Error::last_os_error();return Err(if e.kind()==io::ErrorKind::WouldBlock{Error::Busy}else{ioerr("flock",e)})
        }
        parent.sync_all().map_err(|e|ioerr("parent-sync",e))?;
        Ok(Self{dir,_lock:lock,#[cfg(test)]fault:None})
    }
    #[cfg(test)]pub(crate) fn inject(&mut self,phase:&str,exit:bool){self.fault=Some((phase.to_owned(),exit))}
    #[inline]fn checkpoint(&self,_phase:&'static str,_published:bool)->R<()>{
        #[cfg(test)]if let Some((point,exit))=&self.fault{
            if point==_phase{if *exit{std::process::exit(93)}
                return Err(if _published{Error::Indeterminate(_phase,io::ErrorKind::Other)}else{Error::Io(_phase,io::ErrorKind::Other)})
            }
        }Ok(())
    }
    pub fn inspect(&self,slot:u8,p:&Pack,c:&Catalog)->R<Inspection>{
        Ok(Inspection{primary:read(&self.dir,slot,Part::Primary,p,c)?,previous:read(&self.dir,slot,Part::Previous,p,c)?,
            pending:read(&self.dir,slot,Part::Pending,p,c)?,backup_pending:read(&self.dir,slot,Part::BackupPending,p,c)?})
    }
    pub fn status(&self,slot:u8,p:&Pack,c:&Catalog)->R<Status>{Ok(self.inspect(slot,p,c)?.status())}
    /// Only clean authoritative primary. Never silently use previous/pending.
    pub fn load(&self,slot:u8,p:&Pack,c:&Catalog)->R<Vec<u8>>{
        let i=self.inspect(slot,p,c)?;let s=i.status();if s!=Status::Ready{return Err(Error::NotReady(s))}
        let Entry::Valid{bytes,..}=i.primary else{unreachable!()};Ok(bytes)
    }
    fn stage(&self,slot:u8,part:Part,b:&[u8])->R<()>{
        let n=name(slot,part)?;
        let mut f=open(&self.dir,&n,WRONLY|CREAT|EXCL).map_err(|e|ioerr("stage-exclusive",e))?;
        file_len(&f).map_err(|e|Error::InvalidEntry(part,e))?;
        let phases=if part==Part::Pending{["pending-created","pending-written","pending-fsynced","pending-dir-fsynced"]}else{["backup-created","backup-written","backup-fsynced","backup-dir-fsynced"]};
        self.checkpoint(phases[0],false)?;
        f.write_all(b).map_err(|e|ioerr("stage-write",e))?;self.checkpoint(phases[1],false)?;
        f.sync_all().map_err(|e|ioerr("stage-sync",e))?;self.checkpoint(phases[2],false)?;
        drop(f);self.dir.sync_all().map_err(|e|ioerr("stage-dir-sync",e))?;self.checkpoint(phases[3],false)
    }
    /// Initial generation only. New name never replaces an existing entry.
    pub fn create(&mut self,slot:u8,next:&[u8],p:&Pack,c:&Catalog)->R<()>{
        let n=validate(slot,p,c,next)?;if n.generation!=1{return Err(Error::Generation)}
        let s=self.status(slot,p,c)?;if s!=Status::Empty{return Err(Error::NotReady(s))}
        self.stage(slot,Part::Pending,next)?;
        rename_new(&self.dir,&name(slot,Part::Pending)?,&name(slot,Part::Primary)?).map_err(|e|ioerr("new-noclobber",e))?;
        self.checkpoint("new-published",true)?;
        self.dir.sync_all().map_err(|e|uncertain("new-dir-sync",e))?;
        self.checkpoint("new-dir-fsynced",true)
    }
    /// Exact bytes from old load, not generation-only CAS. Monotonic new
    /// generation (may represent several valid in-memory placements). Equal
    /// old/new exact bytes is no-op. Preserve last valid primary via independent
    /// synced backup copy so every file remains SINGLE link throughout.
    pub fn update(&mut self,slot:u8,old:&[u8],next:&[u8],p:&Pack,c:&Catalog)->R<bool>{
        let o=validate(slot,p,c,old)?;let n=validate(slot,p,c,next)?;
        let i=self.inspect(slot,p,c)?;let s=i.status();if s!=Status::Ready{return Err(Error::NotReady(s))}
        let Entry::Valid{bytes,..}=&i.primary else{unreachable!()};
        if bytes.as_slice()!=old{return Err(Error::Conflict)}
        if next==old{return Ok(false)}
        if n.generation<=o.generation{return Err(Error::Generation)}
        let same=matches!(&i.previous,Entry::Valid{bytes,..}if bytes.as_slice()==old);
        drop(i);
        self.stage(slot,Part::Pending,next)?;
        if !same{
            self.stage(slot,Part::BackupPending,old)?;
            rename(&self.dir,&name(slot,Part::BackupPending)?,&name(slot,Part::Previous)?).map_err(|e|ioerr("backup-rename",e))?;
            self.checkpoint("backup-published",false)?;
            self.dir.sync_all().map_err(|e|ioerr("backup-dir-sync",e))?;
            self.checkpoint("backup-publish-dir-fsynced",false)?;
        }
        rename(&self.dir,&name(slot,Part::Pending)?,&name(slot,Part::Primary)?).map_err(|e|ioerr("update-rename",e))?;
        self.checkpoint("update-published",true)?;
        self.dir.sync_all().map_err(|e|uncertain("update-dir-sync",e))?;
        self.checkpoint("update-dir-fsynced",true)?;Ok(true)
    }
    /// Explicitly promote the caller-selected existing valid candidate only
    /// if primary is MISSING. Exact candidate bytes CAS. Promotion moves the
    /// chosen name (not copies/links); other candidates preserved. No existing
    /// primary, including a corrupt/foreign/inaccessible entry, is replaced.
    pub fn recover_missing(&mut self,slot:u8,source:Part,expected:&[u8],p:&Pack,c:&Catalog)->R<()>{
        validate(slot,p,c,expected)?;
        if source==Part::Primary{return Err(Error::NotReady(Status::RecoveryRequired))}
        let entry=read(&self.dir,slot,Part::Primary,p,c)?;
        if entry!=Entry::Missing{return Err(Error::Conflict)}
        match read(&self.dir,slot,source,p,c)?{
            Entry::Missing=>return Err(Error::NotReady(Status::RecoveryRequired)),
            Entry::Invalid(e)=>return Err(Error::InvalidEntry(source,e)),
            Entry::Valid{bytes,..}if bytes.as_slice()!=expected=>return Err(Error::Conflict),
            Entry::Valid{..}=>{},
        }
        let src=name(slot,source)?;let f=open(&self.dir,&src,RDONLY).map_err(|e|ioerr("recover-open",e))?;
        file_len(&f).map_err(|e|Error::InvalidEntry(source,e))?;
        f.sync_all().map_err(|e|ioerr("recover-sync",e))?;
        rename_new(&self.dir,&src,&name(slot,Part::Primary)?).map_err(|e|ioerr("recover-noclobber",e))?;
        self.checkpoint("recover-published",true)?;
        self.dir.sync_all().map_err(|e|uncertain("recover-dir-sync",e))
    }
    /// Explicit abandon of only known staging file; no primary/previous
    /// deletion, no link/FIFO/dir/foreign object unlink.
    pub fn discard_staging(&mut self,slot:u8,part:Part)->R<bool>{
        if !matches!(part,Part::Pending|Part::BackupPending){return Err(Error::NotReady(Status::RecoveryRequired))}
        let n=name(slot,part)?;
        let f=match open(&self.dir,&n,RDONLY){Ok(f)=>f,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok(false),Err(e)=>return Err(ioerr("discard-open",e))};
        file_len(&f).map_err(|e|Error::InvalidEntry(part,e))?;
        unlink(&self.dir,&n).map_err(|e|ioerr("discard",e))?;
        self.dir.sync_all().map_err(|e|uncertain("discard-dir-sync",e))?;Ok(true)
    }
}
