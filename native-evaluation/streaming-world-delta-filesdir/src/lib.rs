//! Guarded anchored Android-filesDir adapter. No chmod, path re-resolution,
//! implicit save creation or legacy-store access. Requires trusted app-owned
//! parent fd from the future framework integration.
use std::{ffi::{CStr,c_char,c_int},fs::{File,Metadata},io,
    os::{fd::{AsRawFd,FromRawFd},unix::fs::MetadataExt}};
use streaming_world_delta_store::{
    delta::{Delta,Identity,Key,Limits},
    store::{DeltaStore,Error as StoreError},
};
#[cfg(not(any(all(target_os="linux",target_arch="x86_64"),
    all(any(target_os="linux",target_os="android"),target_arch="aarch64"))))]
compile_error!("filesDir adapter evaluated Linux x86_64 / Android ARM64 cross-linked only");

pub const PRIVATE_CHILD: &str = "opencore-swd-private-v1";
const CHILD: &CStr = c"opencore-swd-private-v1";
const NONBLOCK:c_int=0o4000;
const CLOEXEC:c_int=0o2000000;
#[cfg(target_arch="x86_64")] const NOFOLLOW:c_int=0o400000;
#[cfg(target_arch="x86_64")] const DIRECTORY:c_int=0o200000;
#[cfg(target_arch="aarch64")] const NOFOLLOW:c_int=0o100000;
#[cfg(target_arch="aarch64")] const DIRECTORY:c_int=0o40000;

unsafe extern "C"{
    fn mkdirat(dirfd:c_int,name:*const c_char,mode:u32)->c_int;
    fn openat(dirfd:c_int,name:*const c_char,flags:c_int,...)->c_int;
    fn geteuid()->u32;
    fn getegid()->u32;
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum AdapterError{
    Parent,
    Child,
    Changed,
    Io(&'static str,io::ErrorKind),
    Store(StoreError),
}
impl std::fmt::Display for AdapterError{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{write!(f,"{self:?}")}
}
impl std::error::Error for AdapterError{}
type R<T>=Result<T,AdapterError>;
fn ioe(phase:&'static str,e:io::Error)->AdapterError{AdapterError::Io(phase,e.kind())}
fn ids()->(u32,u32){
    // SAFETY: no pointer args; process effective credentials only.
    unsafe{(geteuid(),getegid())}
}
fn allowed_parent(is_dir:bool,uid:u32,gid:u32,mode:u32,euid:u32,egid:u32)->bool{
    is_dir&&uid==euid&&gid==egid&&matches!(mode&0o7777,0o700|0o771)
}
fn allowed_child(is_dir:bool,uid:u32,gid:u32,mode:u32,euid:u32,egid:u32)->bool{
    is_dir&&uid==euid&&gid==egid&&mode&0o7777==0o700
}
fn parent_meta(parent:&File,who:(u32,u32))->R<Metadata>{
    let m=parent.metadata().map_err(|e|ioe("parent-metadata",e))?;
    if !allowed_parent(m.is_dir(),m.uid(),m.gid(),m.mode(),who.0,who.1){return Err(AdapterError::Parent)}
    Ok(m)
}
fn child_meta(child:&File,parent:&Metadata,who:(u32,u32))->R<Metadata>{
    let m=child.metadata().map_err(|e|ioe("child-metadata",e))?;
    if !allowed_child(m.is_dir(),m.uid(),m.gid(),m.mode(),who.0,who.1)||m.dev()!=parent.dev(){
        return Err(AdapterError::Child)
    }
    Ok(m)
}
fn stable(a:&Metadata,b:&Metadata)->bool{
    a.dev()==b.dev()&&a.ino()==b.ino()&&a.uid()==b.uid()&&a.gid()==b.gid()&&a.mode()==b.mode()
}
fn open_child(parent:&File)->R<File>{
    // SAFETY: fixed NUL name, live borrowed parent fd; no O_CREAT/mode arg.
    // No symlink following; O_DIRECTORY also rejects regular hardlinks,
    // FIFOs, sockets, and devices. Only own a successful returned fd.
    let fd=unsafe{openat(parent.as_raw_fd(),CHILD.as_ptr(),DIRECTORY|NOFOLLOW|CLOEXEC|NONBLOCK)};
    if fd<0{Err(ioe("open-private-child",io::Error::last_os_error()))}
    else{Ok(unsafe{File::from_raw_fd(fd)})}
}
/// Opens the adapter's private directory below the trusted anchored parent.
/// Accepts exact permissions 0700 or 0771, same effective UID and GID.
/// Parent must be an ordinary directory FD, not O_PATH (fsync required).
/// A failed create can leave an empty private child; never removes,
/// repairs/chmods or replaces any existing entry. Caller must exclude
/// uncooperative same-UID/GID namespace mutation; no sandbox in hostile
/// shared group paths or untrusted mount trees is promised.
pub fn open_private_child(parent:&File)->R<File>{
    let who=ids();
    let before=parent_meta(parent,who)?;
    // SAFETY: borrowed parent fd, fixed NUL name, mode argument.
    if unsafe{mkdirat(parent.as_raw_fd(),CHILD.as_ptr(),0o700)}!=0{
        let e=io::Error::last_os_error();
        if e.kind()!=io::ErrorKind::AlreadyExists{return Err(ioe("mkdir-private-child",e))}
    }
    let child=open_child(parent)?;
    let first=child_meta(&child,&before,who)?;
    child.sync_all().map_err(|e|ioe("private-child-sync",e))?;
    parent.sync_all().map_err(|e|ioe("framework-parent-sync",e))?;
    let after=parent_meta(parent,who)?;
    let held=child_meta(&child,&after,who)?;
    let current=open_child(parent)?;
    let named=child_meta(&current,&after,who)?;
    if ids()!=who||!stable(&before,&after)||!stable(&first,&held)||!stable(&held,&named){
        return Err(AdapterError::Changed)
    }
    Ok(child)
}
/// Opens the existing guarded SWD1 store under the private child.
/// No primary is created; explicit store.create() is required.
/// Validates identity/budget before touching the namespace.
pub fn open_app_files_dir<G:Fn(Identity,Key)->u8>(
    parent:File,identity:Identity,limits:Limits,generate:G,
)->R<DeltaStore<G>>{
    Delta::new(identity,limits).map_err(|e|AdapterError::Store(StoreError::InvalidBytes(e)))?;
    let child=open_private_child(&parent)?;
    DeltaStore::open_parent(child,identity,limits,generate).map_err(AdapterError::Store)
}
#[cfg(test)]mod tests;
