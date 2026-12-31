// SPDX-License-Identifier: Apache-2.0
//! Minimal native-only typed-slot storage adapter for Android's trusted
//! Context.filesDir, no path supplied by a mod or user UI. Host-testable.
//! Never touches a legacy VXL1 filename or writes slot 0.
use crate::{slots::{Catalog,SLOT_COUNT},store::{self,Store,Inspection,Entry,Invalid}};
use std::{ffi::{c_char,c_int,CStr},fs::{File,OpenOptions},io,
    os::{fd::{AsRawFd,FromRawFd},unix::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt}}},path::{Path,Component}};
#[cfg(target_arch="x86_64")]const DIRECTORY:c_int=0o200000;
#[cfg(target_arch="x86_64")]const NOFOLLOW:c_int=0o400000;
#[cfg(target_arch="aarch64")]const DIRECTORY:c_int=0o40000;
#[cfg(target_arch="aarch64")]const NOFOLLOW:c_int=0o100000;
const CLOEXEC:c_int=0o2000000;const NONBLOCK:c_int=0o4000;
const CHILD:&CStr=c"native-world-slots-v1";
unsafe extern "C"{
    fn mkdirat(dirfd:c_int,path:*const c_char,mode:u32)->c_int;
    fn openat(dirfd:c_int,path:*const c_char,flags:c_int,...)->c_int;
    fn geteuid()->u32;
    fn getegid()->u32;
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Status{Empty,Ready,RecoveryRequired,Corrupt,Unavailable,Incompatible}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Slot,Parent,Path,ForeignTicket,StaleTicket,NotReady(Status),
    Io(&'static str,io::ErrorKind),Store(store::Error),
}
type R<T>=Result<T,Error>;
impl From<store::Error> for Error{fn from(e:store::Error)->Self{Self::Store(e)}}
fn ioerr(phase:&'static str,e:io::Error)->Error{Error::Io(phase,e.kind())}
fn typed_slot(slot:u8)->R<()>{if slot==0||slot as usize>=SLOT_COUNT{Err(Error::Slot)}else{Ok(())}}
fn status(i:&Inspection)->Status{
    match i.primary{
        Entry::Invalid(Invalid::Type|Invalid::Ownership|Invalid::Io(_))=>Status::Unavailable,
        Entry::Invalid(Invalid::Codec(crate::slots::Error::PackMismatch|crate::slots::Error::RegistryMismatch|crate::slots::Error::PolicyMismatch))=>Status::Incompatible,
        Entry::Invalid(_)=>Status::Corrupt,
        Entry::Missing if i.previous==Entry::Missing&&i.pending==Entry::Missing&&i.backup_pending==Entry::Missing=>Status::Empty,
        Entry::Missing=>Status::RecoveryRequired,
        Entry::Valid(_) if i.pending!=Entry::Missing||i.backup_pending!=Entry::Missing||matches!(i.previous,Entry::Invalid(_))=>Status::RecoveryRequired,
        Entry::Valid(_)=>Status::Ready,
    }
}
/// Durable exact caller CAS token. Private slot and root identity prevent
/// sending the loaded snapshot to another slot or store directory by accident.
pub struct Ticket{slot:u8,root:(u64,u64),expected:Box<[u8]>,stale:bool}
impl Ticket{
    pub fn slot(&self)->u8{self.slot}
    pub fn bytes(&self)->&[u8]{&self.expected}
    pub fn requires_reload(&self)->bool{self.stale}
}
pub struct AndroidStore{store:Store,root:(u64,u64)}
impl AndroidStore{
    /// Trusted framework-provided filesDir only, not exposed to user/mod
    /// paths. Reject relative/parent-traversal and oversize; final component
    /// nofollow. Android's own intermediate app-data path is trusted.
    pub fn from_trusted_files_dir(path:&Path)->R<Self>{
        if !path.is_absolute()||path.as_os_str().as_bytes().len()>4096||
            path.components().any(|c|matches!(c,Component::ParentDir)){return Err(Error::Path)}
        let parent=OpenOptions::new().read(true).custom_flags(DIRECTORY|NOFOLLOW|CLOEXEC|NONBLOCK)
            .open(path).map_err(|e|ioerr("files-dir-open",e))?;
        Self::from_parent_fd(parent)
    }
    /// Alternative for a caller that already owns the trusted parent dirfd.
    /// Parent must belong to current app UID, never world writable. AOSP's
    /// filesDir is 0771, so only its same effective-GID group write is allowed.
    /// The fixed child must already be private or be created 0700. No chmod,
    /// symlink follow, arbitrary path, replacement or auto-recovery.
    pub fn from_parent_fd(parent:File)->R<Self>{
        let m=parent.metadata().map_err(|e|ioerr("files-dir-metadata",e))?;
        if !m.is_dir()||m.uid()!=unsafe{geteuid()}||m.mode()&0o002!=0||
            (m.mode()&0o020!=0&&m.gid()!=unsafe{getegid()}){return Err(Error::Parent)}
        let made=unsafe{mkdirat(parent.as_raw_fd(),CHILD.as_ptr(),0o700)};
        if made!=0{
            let e=io::Error::last_os_error();
            if e.kind()!=io::ErrorKind::AlreadyExists{return Err(ioerr("slot-dir-create",e))}
        }
        // SAFETY: borrowed live parent fd; constant NUL-terminated basename;
        // no creation; returned owned directory fd only on success.
        let fd=unsafe{openat(parent.as_raw_fd(),CHILD.as_ptr(),DIRECTORY|NOFOLLOW|CLOEXEC|NONBLOCK)};
        if fd<0{return Err(ioerr("slot-dir-open",io::Error::last_os_error()))}
        let dir=unsafe{File::from_raw_fd(fd)};
        let m=dir.metadata().map_err(|e|ioerr("slot-dir-metadata",e))?;
        let root=(m.dev(),m.ino());
        let store=Store::open(dir)?;
        // Ensure child publication durability before any world publication.
        // Even on already-existing child, refuse unsupported parent fsync.
        parent.sync_all().map_err(|e|ioerr("files-dir-sync",e))?;
        Ok(Self{store,root})
    }
    #[cfg(test)]pub(crate) fn inject(&mut self,at:Option<&'static str>){self.store.inject(at)}
    pub fn status(&self,slot:u8,c:&Catalog)->R<Status>{typed_slot(slot)?;Ok(status(&self.store.inspect(slot,c)?))}
    /// Ready primary only. Recovery-required/corrupt state remains explicit,
    /// even if a valid primary/previous exists; do not silently fall back.
    pub fn load(&self,slot:u8,c:&Catalog)->R<Ticket>{
        typed_slot(slot)?;let i=self.store.inspect(slot,c)?;
        let state=status(&i);if state!=Status::Ready{return Err(Error::NotReady(state))}
        let Entry::Valid(expected)=i.primary else{unreachable!()};
        Ok(Ticket{slot,root:self.root,expected:expected.into_boxed_slice(),stale:false})
    }
    /// Owned validated new snapshot moved into CAS ticket without cloning.
    /// Persistent vacancy is checked by the underlying Store.
    pub fn create(&mut self,slot:u8,next:Vec<u8>,c:&Catalog)->R<Ticket>{
        typed_slot(slot)?;
        let state=self.status(slot,c)?;if state!=Status::Empty{return Err(Error::NotReady(state))}
        self.store.create(slot,&next,c)?;
        Ok(Ticket{slot,root:self.root,expected:next.into_boxed_slice(),stale:false})
    }
    /// Save exactly the loaded slot, retaining the old complete expected
    /// bytes until durable publication. On uncertainty require a fresh load;
    /// recovery-required states stay blocked, there is no destructive repair.
    pub fn save(&mut self,ticket:&mut Ticket,next:Vec<u8>,c:&Catalog)->R<bool>{
        if ticket.root!=self.root{return Err(Error::ForeignTicket)}
        if ticket.stale{return Err(Error::StaleTicket)}
        match self.store.update(ticket.slot,&ticket.expected,&next,c){
            Ok(changed)=>{if changed{ticket.expected=next.into_boxed_slice()}Ok(changed)}
            Err(e)=>{if matches!(e,store::Error::Indeterminate(..)|store::Error::Conflict){ticket.stale=true;}Err(Error::Store(e))}
        }
    }
}
