// SPDX-License-Identifier: Apache-2.0
//! Opt-in Linux/Android file protocol for the original slot codec.
//! Every path relative to a trusted private directory fd, fixed names only.
use crate::slots::{self,Catalog,SLOT_COUNT,LEGACY_BYTES,TYPED_BYTES};
use std::{ffi::{c_char,c_int,CString},fs::File,io::{self,Read,Write},os::fd::{AsRawFd,FromRawFd},os::unix::fs::MetadataExt};
#[cfg(not(any(all(target_os="linux",target_arch="x86_64"),all(any(target_os="linux",target_os="android"),target_arch="aarch64"))))]
compile_error!("store prototype only verified for Linux x86_64 / Android arm64");
const RDONLY:c_int=0;const WRONLY:c_int=1;const RDWR:c_int=2;
const CREAT:c_int=0o100;const EXCL:c_int=0o200;const NONBLOCK:c_int=0o4000;
#[cfg(target_arch="x86_64")]const NOFOLLOW:c_int=0o400000;
#[cfg(target_arch="aarch64")]const NOFOLLOW:c_int=0o100000;
const CLOEXEC:c_int=0o2000000;
const LOCK_EX:c_int=2;const LOCK_NB:c_int=4;
unsafe extern "C"{
    fn openat(dirfd:c_int,name:*const c_char,flags:c_int,...)->c_int;
    fn linkat(olddir:c_int,oldname:*const c_char,newdir:c_int,newname:*const c_char,flags:c_int)->c_int;
    fn renameat(olddir:c_int,oldname:*const c_char,newdir:c_int,newname:*const c_char)->c_int;
    fn unlinkat(dirfd:c_int,name:*const c_char,flags:c_int)->c_int;
    fn flock(fd:c_int,operation:c_int)->c_int;
    fn geteuid()->u32;
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Part{Primary,Previous,Pending,BackupPending}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Invalid{Type,Ownership,Length,Codec(slots::Error),Io(io::ErrorKind)}
#[derive(Debug,PartialEq,Eq)]
pub enum Entry{Missing,Valid(Vec<u8>),Invalid(Invalid)}
#[derive(Debug,PartialEq,Eq)]
pub struct Inspection{pub primary:Entry,pub previous:Entry,pub pending:Entry,pub backup_pending:Entry}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Slot,Directory,Busy,Occupied,Missing,RecoveryNeeded,Conflict,InvalidBytes(slots::Error),
    InvalidEntry(Part,Invalid),Io(&'static str,io::ErrorKind),
    /// Published name may already refer to new bytes; inspect again.
    Indeterminate(&'static str,io::ErrorKind),
}
type R<T>=Result<T,Error>;
fn expected(slot:u8)->R<usize>{if slot as usize>=SLOT_COUNT{Err(Error::Slot)}else if slot==0{Ok(LEGACY_BYTES)}else{Ok(TYPED_BYTES)}}
fn name(slot:u8,p:Part)->R<CString>{
    expected(slot)?;
    let ext=if slot==0{"vxl1"}else{"vxs2"};
    let s=match p{
        Part::Primary=>format!("slot{slot}.{ext}"),
        Part::Previous=>format!(".slot{slot}.{ext}.previous"),
        Part::Pending=>format!(".slot{slot}.{ext}.pending"),
        Part::BackupPending=>format!(".slot{slot}.{ext}.backup-pending"),
    };
    Ok(CString::new(s).unwrap())
}
fn ioerr(phase:&'static str,e:io::Error)->Error{Error::Io(phase,e.kind())}
fn uncertain(phase:&'static str,e:io::Error)->Error{Error::Indeterminate(phase,e.kind())}
fn efid()->u32{unsafe{geteuid()}}
fn open_file(d:&File,n:&CString,flags:c_int)->io::Result<File>{
    // SAFETY: valid NUL-terminated fixed name, live borrowed fd; mode arg
    // supplied for O_CREAT, returned owned fd on success only.
    let raw=unsafe{openat(d.as_raw_fd(),n.as_ptr(),flags|NOFOLLOW|CLOEXEC|NONBLOCK,0o600 as c_int)};
    if raw<0{Err(io::Error::last_os_error())}else{Ok(unsafe{File::from_raw_fd(raw)})}
}
fn checked_file(f:&File)->Result<u64,Invalid>{
    let m=f.metadata().map_err(|e|Invalid::Io(e.kind()))?;
    if !m.is_file(){return Err(Invalid::Type)}
    if m.uid()!=efid()||m.mode()&0o077!=0{return Err(Invalid::Ownership)}
    Ok(m.len())
}
fn read(d:&File,slot:u8,p:Part,c:&Catalog)->R<Entry>{
    let n=name(slot,p)?;let size=expected(slot)?;
    let f=match open_file(d,&n,RDONLY){
        Ok(f)=>f,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok(Entry::Missing),
        Err(e)=>return Ok(Entry::Invalid(Invalid::Io(e.kind()))),
    };
    match checked_file(&f){Ok(n)if n==size as u64=>{},Ok(_)=>return Ok(Entry::Invalid(Invalid::Length)),Err(e)=>return Ok(Entry::Invalid(e))}
    // At most the exact codec size + one byte; even a raced growing file
    // cannot induce an unbounded read/allocation. Type checked before reading.
    let mut b=Vec::with_capacity(size+1);
    if let Err(e)=f.take(size as u64+1).read_to_end(&mut b){return Ok(Entry::Invalid(Invalid::Io(e.kind())))}
    if b.len()!=size{return Ok(Entry::Invalid(Invalid::Length))}
    Ok(match slots::validate_snapshot(slot,&b,c){Ok(())=>Entry::Valid(b),Err(e)=>Entry::Invalid(Invalid::Codec(e))})
}
fn link(d:&File,a:&CString,b:&CString)->io::Result<()>{
    // SAFETY: fixed C strings, both directory references held, no symlink
    // source-follow flag. Caller has ensured valid owned source under lock.
    if unsafe{linkat(d.as_raw_fd(),a.as_ptr(),d.as_raw_fd(),b.as_ptr(),0)}==0{Ok(())}else{Err(io::Error::last_os_error())}
}
fn rename(d:&File,a:&CString,b:&CString)->io::Result<()>{
    if unsafe{renameat(d.as_raw_fd(),a.as_ptr(),d.as_raw_fd(),b.as_ptr())}==0{Ok(())}else{Err(io::Error::last_os_error())}
}
fn unlink(d:&File,a:&CString)->io::Result<()>{
    if unsafe{unlinkat(d.as_raw_fd(),a.as_ptr(),0)}==0{Ok(())}else{Err(io::Error::last_os_error())}
}
fn codec(slot:u8,b:&[u8],c:&Catalog)->R<()>{expected(slot)?;slots::validate_snapshot(slot,b,c).map_err(Error::InvalidBytes)}
/// Cooperative exclusive store owner. The caller must pass a dedicated,
/// currently owned 0700 directory (not the parent of legacy saves).
/// Same-UID processes that ignore the lock are outside this threat model.
/// POSIX names/links/rename and directory fsync must be supported by storage.
pub struct Store{dir:File,_lock:File,#[cfg(test)]fault:Option<&'static str>}
impl Store{
    pub fn open(dir:File)->R<Self>{
        let m=dir.metadata().map_err(|e|ioerr("dir-metadata",e))?;
        if !m.is_dir()||m.uid()!=efid()||m.mode()&0o077!=0{return Err(Error::Directory)}
        let lock=open_file(&dir,&CString::new(".store-lock").unwrap(),RDWR|CREAT).map_err(|e|ioerr("open-lock",e))?;
        checked_file(&lock).map_err(|e|Error::InvalidEntry(Part::Primary,e))?;
        if lock.metadata().map_err(|e|ioerr("lock-metadata",e))?.nlink()!=1{return Err(Error::Directory)}
        if unsafe{flock(lock.as_raw_fd(),LOCK_EX|LOCK_NB)}!=0{
            let e=io::Error::last_os_error();return Err(if e.kind()==io::ErrorKind::WouldBlock{Error::Busy}else{ioerr("lock",e)})
        }
        Ok(Self{dir,_lock:lock,#[cfg(test)]fault:None})
    }
    #[cfg(test)]pub(crate) fn inject(&mut self,at:Option<&'static str>){self.fault=at;}
    #[inline]fn checkpoint(&self,_at:&'static str,_published:bool)->R<()>{
        #[cfg(test)]if self.fault==Some(_at){return Err(if _published{Error::Indeterminate(_at,io::ErrorKind::Other)}else{Error::Io(_at,io::ErrorKind::Other)})}
        Ok(())
    }
    pub fn inspect(&self,slot:u8,c:&Catalog)->R<Inspection>{
        Ok(Inspection{primary:read(&self.dir,slot,Part::Primary,c)?,previous:read(&self.dir,slot,Part::Previous,c)?,pending:read(&self.dir,slot,Part::Pending,c)?,backup_pending:read(&self.dir,slot,Part::BackupPending,c)?})
    }
    /// Authoritative primary only. No automatic fallback to a stale backup.
    pub fn load(&self,slot:u8,c:&Catalog)->R<Vec<u8>>{
        match read(&self.dir,slot,Part::Primary,c)?{
            Entry::Missing=>Err(Error::Missing),Entry::Valid(b)=>Ok(b),Entry::Invalid(e)=>Err(Error::InvalidEntry(Part::Primary,e)),
        }
    }
    fn stage(&self,slot:u8,b:&[u8])->R<()>{
        let n=name(slot,Part::Pending)?;
        let mut f=open_file(&self.dir,&n,WRONLY|CREAT|EXCL).map_err(|e|ioerr("stage-exclusive",e))?;
        checked_file(&f).map_err(|e|Error::InvalidEntry(Part::Pending,e))?;
        self.checkpoint("stage-created",false)?;
        f.write_all(b).map_err(|e|ioerr("stage-write",e))?;
        self.checkpoint("stage-written",false)?;
        f.sync_all().map_err(|e|ioerr("stage-sync",e))?;
        self.checkpoint("stage-synced",false)?;
        drop(f);self.dir.sync_all().map_err(|e|ioerr("stage-directory",e))?;
        self.checkpoint("stage-directory",false)
    }
    /// No-overwrite publication of a NEW slot. Stale files force explicit
    /// inspection/recovery; no file or candidate is discarded automatically.
    pub fn create(&mut self,slot:u8,b:&[u8],c:&Catalog)->R<()>{
        codec(slot,b,c)?;
        let i=self.inspect(slot,c)?;
        match i.primary{Entry::Missing=>{},Entry::Valid(_)=>return Err(Error::Occupied),Entry::Invalid(e)=>return Err(Error::InvalidEntry(Part::Primary,e))}
        if i.previous!=Entry::Missing||i.pending!=Entry::Missing||i.backup_pending!=Entry::Missing{return Err(Error::RecoveryNeeded)}
        self.stage(slot,b)?;
        let a=name(slot,Part::Pending)?;let p=name(slot,Part::Primary)?;
        link(&self.dir,&a,&p).map_err(|e|ioerr("publish-new",e))?;
        self.checkpoint("new-linked",true)?;
        self.dir.sync_all().map_err(|e|uncertain("publish-new-sync",e))?;
        self.checkpoint("new-dir-synced",true)?;
        unlink(&self.dir,&a).map_err(|e|uncertain("publish-new-cleanup",e))?;
        self.checkpoint("new-cleaned",true)?;
        self.dir.sync_all().map_err(|e|uncertain("publish-new-cleanup-sync",e))
    }
    /// Explicit save of an EXISTING slot, with exact caller-retrieved expected
    /// bytes (CAS). Rotate one last-good backup; no unbounded history/journal.
    /// Equal input is a no-op after validating all candidate/identity checks.
    pub fn update(&mut self,slot:u8,expected_old:&[u8],next:&[u8],c:&Catalog)->R<bool>{
        codec(slot,expected_old,c)?;codec(slot,next,c)?;
        let i=self.inspect(slot,c)?;
        match &i.primary{Entry::Missing=>return Err(Error::Missing),Entry::Invalid(e)=>return Err(Error::InvalidEntry(Part::Primary,*e)),Entry::Valid(b)if b.as_slice()!=expected_old=>return Err(Error::Conflict),Entry::Valid(_)=>{}}
        if i.pending!=Entry::Missing||i.backup_pending!=Entry::Missing{return Err(Error::RecoveryNeeded)}
        let backup_same=match i.previous{Entry::Missing=>false,Entry::Invalid(e)=>return Err(Error::InvalidEntry(Part::Previous,e)),Entry::Valid(ref b)=>b.as_slice()==expected_old};
        if next==expected_old{return Ok(false)}
        self.stage(slot,next)?;
        let p=name(slot,Part::Primary)?;let prev=name(slot,Part::Previous)?;
        let backup=name(slot,Part::BackupPending)?;let pending=name(slot,Part::Pending)?;
        if !backup_same{
            // Persist a hardlink to the current valid primary before replacing.
            // If previous == primary bytes skip rotation, avoiding same-inode
            // rename semantics leaving the backup-pending name unchanged.
            link(&self.dir,&p,&backup).map_err(|e|ioerr("backup-link",e))?;
            self.checkpoint("backup-linked",false)?;
            self.dir.sync_all().map_err(|e|ioerr("backup-link-sync",e))?;
            self.checkpoint("backup-link-synced",false)?;
            rename(&self.dir,&backup,&prev).map_err(|e|ioerr("backup-rename",e))?;
            self.checkpoint("backup-renamed",false)?;
            self.dir.sync_all().map_err(|e|ioerr("backup-rename-sync",e))?;
            self.checkpoint("backup-dir-synced",false)?;
        }
        rename(&self.dir,&pending,&p).map_err(|e|ioerr("publish-update",e))?;
        self.checkpoint("update-renamed",true)?;
        self.dir.sync_all().map_err(|e|uncertain("publish-update-sync",e))?;
        self.checkpoint("update-dir-synced",true)?;
        Ok(true)
    }
    /// Recover ONLY missing primary, explicitly from one checked candidate and
    /// exact expected bytes. Existing valid/corrupt primary never replaced.
    /// Candidate retained for caller inspection; staging cleanup is separate.
    pub fn recover_missing(&mut self,slot:u8,source:Part,bytes:&[u8],c:&Catalog)->R<()>{
        codec(slot,bytes,c)?;
        if source==Part::Primary{return Err(Error::RecoveryNeeded)}
        if read(&self.dir,slot,Part::Primary,c)?!=Entry::Missing{return Err(Error::Occupied)}
        match read(&self.dir,slot,source,c)?{
            Entry::Missing=>return Err(Error::Missing),Entry::Invalid(e)=>return Err(Error::InvalidEntry(source,e)),
            Entry::Valid(b)if b!=bytes=>return Err(Error::Conflict),Entry::Valid(_)=>{},
        }
        let a=name(slot,source)?;let p=name(slot,Part::Primary)?;
        // Can be a previously interrupted stage that has not yet fsynced.
        let f=open_file(&self.dir,&a,RDONLY).map_err(|e|ioerr("recover-open",e))?;
        f.sync_all().map_err(|e|ioerr("recover-sync",e))?;
        link(&self.dir,&a,&p).map_err(|e|ioerr("recover-link",e))?;
        self.dir.sync_all().map_err(|e|uncertain("recover-directory",e))
    }
    /// Explicitly discard a *staging* candidate, never primary or previous.
    /// This can remove a partial file when caller has chosen to abandon it.
    /// No follow; only owned private regular files; symlinks/FIFOs refused.
    /// If no valid primary exists, caller is responsible for any lost candidate.
    pub fn discard_staging(&mut self,slot:u8,p:Part)->R<bool>{
        if !matches!(p,Part::Pending|Part::BackupPending){return Err(Error::RecoveryNeeded)}
        let n=name(slot,p)?;
        let f=match open_file(&self.dir,&n,RDONLY){Ok(f)=>f,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok(false),Err(e)=>return Err(ioerr("discard-open",e))};
        checked_file(&f).map_err(|e|Error::InvalidEntry(p,e))?;
        unlink(&self.dir,&n).map_err(|e|ioerr("discard",e))?;
        self.dir.sync_all().map_err(|e|uncertain("discard-sync",e))?;Ok(true)
    }
}
