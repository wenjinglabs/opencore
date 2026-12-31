//! Original guarded SWD1 store. Fixed names in private caller-owned child
//! directory, cooperative exclusive lock; no implicit recovery or overwrite
//! of invalid/foreign primary. Same-UID noncooperative mutation outside
//! trust boundary. Only exact trusted pure generator validated codec bytes.
use crate::delta::{self,Identity,Limits,Key,Delta,MAX_ENTRIES};
use std::{ffi::{c_char,c_int,c_long,CStr},fs::{File,Metadata},
    io::{self,Read,Write,Seek,SeekFrom},
    os::{fd::{AsRawFd,FromRawFd},unix::fs::MetadataExt}};
#[cfg(not(any(all(target_os="linux",target_arch="x86_64"),all(any(target_os="linux",target_os="android"),target_arch="aarch64"))))]
compile_error!("SWD store evaluated Linux x86_64 / cross-linked Android ARM64 only");
const RDONLY:c_int=0;const RDWR:c_int=2;
const CREAT:c_int=0o100;const EXCL:c_int=0o200;const NONBLOCK:c_int=0o4000;const CLOEXEC:c_int=0o2000000;
#[cfg(target_arch="x86_64")]const NOFOLLOW:c_int=0o400000;
#[cfg(target_arch="x86_64")]const DIRECTORY:c_int=0o200000;
#[cfg(target_arch="aarch64")]const NOFOLLOW:c_int=0o100000;
#[cfg(target_arch="aarch64")]const DIRECTORY:c_int=0o40000;
#[cfg(target_arch="x86_64")]const SYS_RENAMEAT2:c_long=316;
#[cfg(target_arch="aarch64")]const SYS_RENAMEAT2:c_long=276;
const RENAME_NOREPLACE:c_long=1;
const LOCK_EX:c_int=2;const LOCK_NB:c_int=4;
const CHILD:&CStr=c"streaming-world-delta-v1";
const LOCK:&CStr=c".world-lock";
pub const MIN_BYTES:usize=104+4;
pub const MAX_BYTES:usize=104+12*MAX_ENTRIES+4;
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
impl Part{
    fn name(self)->&'static CStr{match self{
        Self::Primary=>c"world.swd1",Self::Previous=>c".world.swd1.previous",
        Self::Pending=>c".world.swd1.pending",Self::BackupPending=>c".world.swd1.backup-pending",
    }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Invalid{Type,Ownership,Links,Length,Changed,Allocation,Codec(delta::Error),Io(io::ErrorKind)}
#[derive(Clone,Copy,PartialEq,Eq)]
pub struct Info{pub identity:Identity,pub revision:u64,pub entries:usize}
impl std::fmt::Debug for Info{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("Info").field("revision",&self.revision).field("entries",&self.entries).finish()}
}
#[derive(PartialEq,Eq)]
pub struct Loaded{pub info:Info,pub bytes:Vec<u8>}
impl std::fmt::Debug for Loaded{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("Loaded").field("info",&self.info).field("bytes_len",&self.bytes.len()).finish()}
}
#[derive(PartialEq,Eq)]
pub enum Entry{
    Missing,Valid(Loaded),
    /// Bounded raw bytes available only for a complete, guarded regular-file
    /// read; useful for exact explicit discard of a partial crash stage.
    Invalid{issue:Invalid,bytes:Option<Vec<u8>>},
}
impl std::fmt::Debug for Entry{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        match self{Self::Missing=>f.write_str("Missing"),Self::Valid(v)=>f.debug_tuple("Valid").field(v).finish(),
            Self::Invalid{issue,bytes}=>f.debug_struct("Invalid").field("issue",issue).field("bytes_len",&bytes.as_ref().map(Vec::len)).finish()}
    }
}
impl Entry{
    pub fn raw_bytes(&self)->Option<&[u8]>{match self{Self::Valid(v)=>Some(&v.bytes),Self::Invalid{bytes,..}=>bytes.as_deref(),Self::Missing=>None}}
    fn missing(&self)->bool{matches!(self,Self::Missing)}
}
#[derive(Debug,PartialEq,Eq)]
pub struct Inspection{pub primary:Entry,pub previous:Entry,pub pending:Entry,pub backup_pending:Entry}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Status{Empty,Ready,RecoveryRequired,Unavailable,Incompatible,Corrupt}
impl Inspection{
    pub fn entry(&self,p:Part)->&Entry{match p{Part::Primary=>&self.primary,Part::Previous=>&self.previous,Part::Pending=>&self.pending,Part::BackupPending=>&self.backup_pending}}
    pub fn status(&self)->Status{
        match &self.primary{
            Entry::Invalid{issue:Invalid::Type|Invalid::Ownership|Invalid::Links|Invalid::Changed|Invalid::Allocation|Invalid::Io(_),..}=>Status::Unavailable,
            Entry::Invalid{issue:Invalid::Codec(delta::Error::Identity|delta::Error::Base|delta::Error::Budget),..}=>Status::Incompatible,
            Entry::Invalid{..}=>Status::Corrupt,
            Entry::Missing if self.previous.missing()&&self.pending.missing()&&self.backup_pending.missing()=>Status::Empty,
            Entry::Missing=>Status::RecoveryRequired,
            Entry::Valid(primary)=>{
                if !self.pending.missing()||!self.backup_pending.missing(){return Status::RecoveryRequired}
                match &self.previous{
                    Entry::Missing=>Status::Ready,
                    Entry::Invalid{..}=>Status::RecoveryRequired,
                    Entry::Valid(prev)=>{
                        if prev.info.revision<primary.info.revision||
                            (prev.info.revision==primary.info.revision&&prev.bytes==primary.bytes){Status::Ready}
                        else{Status::RecoveryRequired}
                    }
                }
            }
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Directory,Lock(Invalid),Busy,Conflict,Revision,NotReady(Status),InvalidBytes(delta::Error),
    InvalidEntry(Part,Invalid),Io(&'static str,io::ErrorKind),
    /// Authoritative publication or staging deletion may already have
    /// happened. Do NOT blindly retry; reopen/inspect exact bytes.
    Indeterminate(&'static str,io::ErrorKind),
}
impl std::fmt::Display for Error{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{write!(f,"{self:?}")}}
impl std::error::Error for Error{}
type R<T>=Result<T,Error>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Commit{pub revision:u64,pub changed:bool}
fn ioerr(phase:&'static str,e:io::Error)->Error{Error::Io(phase,e.kind())}
fn uncertain(phase:&'static str,e:io::Error)->Error{Error::Indeterminate(phase,e.kind())}
fn uid()->u32{
    // SAFETY: no args, no memory accesses through caller pointers.
    unsafe{geteuid()}
}
fn private_dir(f:&File)->R<()>{
    let m=f.metadata().map_err(|e|ioerr("directory-metadata",e))?;
    if !m.is_dir()||m.uid()!=uid()||m.mode()&0o077!=0{return Err(Error::Directory)}Ok(())
}
fn open(d:&File,n:&CStr,flags:c_int)->io::Result<File>{
    // SAFETY: live borrowed dirfd, immutable NUL string, Linux variadic
    // mode ABI. Transfer ownership only for successful returned fd.
    let f=unsafe{openat(d.as_raw_fd(),n.as_ptr(),flags|NOFOLLOW|CLOEXEC|NONBLOCK,0o600 as c_int)};
    if f<0{Err(io::Error::last_os_error())}else{Ok(unsafe{File::from_raw_fd(f)})}
}
fn meta(f:&File)->Result<Metadata,Invalid>{
    let m=f.metadata().map_err(|e|Invalid::Io(e.kind()))?;
    if !m.is_file(){return Err(Invalid::Type)}
    if m.uid()!=uid()||m.mode()&0o077!=0{return Err(Invalid::Ownership)}
    if m.nlink()!=1{return Err(Invalid::Links)}Ok(m)
}
fn same_meta(a:&Metadata,b:&Metadata)->bool{
    a.dev()==b.dev()&&a.ino()==b.ino()&&a.len()==b.len()&&a.mtime()==b.mtime()&&a.mtime_nsec()==b.mtime_nsec()&&a.ctime()==b.ctime()&&a.ctime_nsec()==b.ctime_nsec()
}
enum Raw{Missing,Bytes(Vec<u8>),Invalid(Invalid)}
fn read_raw(d:&File,p:Part)->Raw{
    let mut f=match open(d,p.name(),RDONLY){
        Ok(f)=>f,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Raw::Missing,
        Err(e)=>return Raw::Invalid(Invalid::Io(e.kind())),
    };
    let before=match meta(&f){Ok(v)=>v,Err(e)=>return Raw::Invalid(e)};
    let size=before.len();if size>MAX_BYTES as u64{return Raw::Invalid(Invalid::Length)}
    let mut bytes=Vec::new();
    if bytes.try_reserve_exact(size as usize+1).is_err()||bytes.capacity()>MAX_BYTES+1{return Raw::Invalid(Invalid::Allocation)}
    if let Err(e)=(&mut f).take(size+1).read_to_end(&mut bytes){return Raw::Invalid(Invalid::Io(e.kind()))}
    let after=match meta(&f){Ok(v)=>v,Err(e)=>return Raw::Invalid(e)};
    if bytes.len()!=size as usize||!same_meta(&before,&after){return Raw::Invalid(Invalid::Changed)}
    Raw::Bytes(bytes)
}
fn rename(d:&File,a:&CStr,b:&CStr)->io::Result<()>{
    // SAFETY: fixed live names and borrowed valid dirfd.
    if unsafe{renameat(d.as_raw_fd(),a.as_ptr(),d.as_raw_fd(),b.as_ptr())}==0{Ok(())}else{Err(io::Error::last_os_error())}
}
fn rename_new(d:&File,a:&CStr,b:&CStr)->io::Result<()>{
    // SAFETY: Linux documented renameat2 RENAME_NOREPLACE via verified
    // per-arch syscall number. All scalar args ABI-sized long. No hardlink/
    // clobber fallback if kernel/filesystem lacks support (API29 libc wrapper
    // unavailable; syscall gate permits fail closed).
    if unsafe{syscall(SYS_RENAMEAT2,d.as_raw_fd()as c_long,a.as_ptr(),d.as_raw_fd()as c_long,b.as_ptr(),RENAME_NOREPLACE)}==0{Ok(())}
    else{Err(io::Error::last_os_error())}
}
fn unlink(d:&File,n:&CStr)->io::Result<()>{
    // SAFETY: live names/dirfd, fixed part only, no directory flag.
    if unsafe{unlinkat(d.as_raw_fd(),n.as_ptr(),0)}==0{Ok(())}else{Err(io::Error::last_os_error())}
}
/// One-world store in a dedicated fixed private child. All public methods
/// hold exclusive lifetime lock; callers must supply a trusted pure
/// generator implementation matching the exact generator identity. Store
/// retains that same closure for validation of every candidate.
pub struct DeltaStore<G:Fn(Identity,Key)->u8>{
    dir:File,_lock:File,identity:Identity,limits:Limits,generate:G,
    #[cfg(test)]fault:Option<(&'static str,bool)>,
}
impl<G:Fn(Identity,Key)->u8> DeltaStore<G>{
    pub fn open_parent(parent:File,identity:Identity,limits:Limits,generate:G)->R<Self>{
        // Validate identity/limits before creating any directory/file.
        Delta::new(identity,limits).map_err(Error::InvalidBytes)?;
        private_dir(&parent)?;
        // SAFETY: live parent directory fd, fixed NUL child name, mode.
        if unsafe{mkdirat(parent.as_raw_fd(),CHILD.as_ptr(),0o700)}!=0{
            let e=io::Error::last_os_error();if e.kind()!=io::ErrorKind::AlreadyExists{return Err(ioerr("create-child",e))}
        }
        let dir=open(&parent,CHILD,RDONLY|DIRECTORY).map_err(|e|ioerr("open-child",e))?;
        private_dir(&dir)?;
        let lock=open(&dir,LOCK,RDWR|CREAT).map_err(|e|ioerr("open-lock",e))?;
        if meta(&lock).map_err(Error::Lock)?.len()!=0{return Err(Error::Lock(Invalid::Length))}
        // SAFETY: live lock fd, cooperative process exclusion NB.
        if unsafe{flock(lock.as_raw_fd(),LOCK_EX|LOCK_NB)}!=0{
            let e=io::Error::last_os_error();return Err(if e.kind()==io::ErrorKind::WouldBlock{Error::Busy}else{ioerr("flock",e)})
        }
        if meta(&lock).map_err(Error::Lock)?.len()!=0{return Err(Error::Lock(Invalid::Length))}
        private_dir(&dir)?;
        dir.sync_all().map_err(|e|ioerr("lock-dir-sync",e))?;
        parent.sync_all().map_err(|e|ioerr("parent-sync",e))?;
        let store=Self{dir,_lock:lock,identity,limits,generate,#[cfg(test)]fault:None};
        store.guard_live()?;Ok(store)
    }
    pub fn identity(&self)->Identity{self.identity}
    fn guard_live(&self)->R<()>{
        private_dir(&self.dir)?;
        let held=meta(&self._lock).map_err(Error::Lock)?;
        if held.len()!=0{return Err(Error::Lock(Invalid::Length))}
        let live=open(&self.dir,LOCK,RDONLY).map_err(|e|Error::Lock(Invalid::Io(e.kind())))?;
        let found=meta(&live).map_err(Error::Lock)?;
        if found.len()!=0{return Err(Error::Lock(Invalid::Length))}
        if held.dev()!=found.dev()||held.ino()!=found.ino(){return Err(Error::Lock(Invalid::Changed))}
        Ok(())
    }
    #[cfg(test)]pub(crate) fn inject(&mut self,phase:&'static str,exit:bool){self.fault=Some((phase,exit))}
    fn checkpoint(&self,_phase:&'static str,_published:bool)->R<()>{
        #[cfg(test)]if let Some((phase,exit))=self.fault{
            if phase==_phase{
                if exit{std::process::exit(93)}
                return Err(if _published{Error::Indeterminate(_phase,io::ErrorKind::Other)}else{Error::Io(_phase,io::ErrorKind::Other)})
            }
        }Ok(())
    }
    fn validate(&self,bytes:&[u8])->Result<Info,delta::Error>{
        let d=Delta::decode(bytes,self.identity,self.limits,&self.generate)?;
        Ok(Info{identity:d.identity(),revision:d.revision(),entries:d.entries().len()})
    }
    fn read(&self,p:Part)->Entry{
        match read_raw(&self.dir,p){
            Raw::Missing=>Entry::Missing,Raw::Invalid(issue)=>Entry::Invalid{issue,bytes:None},
            Raw::Bytes(bytes)=>{
                if bytes.len()<MIN_BYTES{return Entry::Invalid{issue:Invalid::Length,bytes:Some(bytes)}}
                match self.validate(&bytes){
                    Ok(info)=>Entry::Valid(Loaded{info,bytes}),
                    Err(e)=>Entry::Invalid{issue:Invalid::Codec(e),bytes:Some(bytes)},
                }
            }
        }
    }
    pub fn inspect(&self)->R<Inspection>{
        self.guard_live()?;
        Ok(Inspection{primary:self.read(Part::Primary),previous:self.read(Part::Previous),pending:self.read(Part::Pending),backup_pending:self.read(Part::BackupPending)})
    }
    pub fn status(&self)->R<Status>{Ok(self.inspect()?.status())}
    /// Only clean authoritative primary; never fall back automatically.
    pub fn load(&self)->R<Loaded>{
        let i=self.inspect()?;let status=i.status();if status!=Status::Ready{return Err(Error::NotReady(status))}
        match i.primary{Entry::Valid(v)=>Ok(v),_=>unreachable!("ready implies valid primary")}
    }
    fn expect_part(&self,p:Part,expected:Option<&[u8]>)->R<()>{
        self.guard_live()?;
        match (self.read(p),expected){
            (Entry::Missing,None)=>Ok(()),
            (Entry::Valid(v),Some(bytes))if v.bytes==bytes=>Ok(()),
            (Entry::Invalid{issue,..},_)=>Err(Error::InvalidEntry(p,issue)),
            _=>Err(Error::Conflict),
        }
    }
    /// Compare exact complete file contents using bounded stack readback,
    /// before dropping fd. No hardlinks or unsafe content substitution.
    fn verify_fd(&self,f:&mut File,p:Part,expected:&[u8])->R<()>{
        let before=meta(f).map_err(|e|Error::InvalidEntry(p,e))?;
        if before.len()!=expected.len()as u64{return Err(Error::Conflict)}
        f.seek(SeekFrom::Start(0)).map_err(|e|ioerr("stage-seek",e))?;
        let mut buf=[0u8;8192];
        for part in expected.chunks(buf.len()){
            f.read_exact(&mut buf[..part.len()]).map_err(|e|ioerr("stage-readback",e))?;
            if buf[..part.len()]!=*part{return Err(Error::Conflict)}
        }
        let mut last=[0u8;1];if f.read(&mut last).map_err(|e|ioerr("stage-readback-eof",e))?!=0{return Err(Error::Conflict)}
        let after=meta(f).map_err(|e|Error::InvalidEntry(p,e))?;
        if !same_meta(&before,&after){return Err(Error::InvalidEntry(p,Invalid::Changed))}
        Ok(())
    }
    fn stage(&self,p:Part,bytes:&[u8])->R<()>{
        self.guard_live()?;
        let points=match p{
            Part::Pending=>["pending-created","pending-written","pending-fsynced","pending-verified","pending-dir-fsynced"],
            Part::BackupPending=>["backup-created","backup-written","backup-fsynced","backup-verified","backup-dir-fsynced"],
            _=>return Err(Error::NotReady(Status::RecoveryRequired)),
        };
        let mut f=open(&self.dir,p.name(),RDWR|CREAT|EXCL).map_err(|e|ioerr("stage-exclusive",e))?;
        if meta(&f).map_err(|e|Error::InvalidEntry(p,e))?.len()!=0{return Err(Error::Conflict)}
        self.checkpoint(points[0],false)?;
        f.write_all(bytes).map_err(|e|ioerr("stage-write",e))?;
        self.checkpoint(points[1],false)?;
        f.sync_all().map_err(|e|ioerr("stage-sync",e))?;
        self.checkpoint(points[2],false)?;
        self.verify_fd(&mut f,p,bytes)?;
        self.checkpoint(points[3],false)?;
        drop(f);self.dir.sync_all().map_err(|e|ioerr("stage-dir-sync",e))?;
        self.checkpoint(points[4],false)
    }
    fn authoritative_readback(&self,expected:&[u8],revision:u64,phase:&'static str)->R<()>{
        if self.guard_live().is_err(){return Err(Error::Indeterminate(phase,io::ErrorKind::Other))}
        match self.read(Part::Primary){
            Entry::Valid(v)if v.info.revision==revision&&v.bytes==expected=>Ok(()),
            _=>Err(Error::Indeterminate(phase,io::ErrorKind::Other)),
        }
    }
    /// Initial empty generated-world delta only; explicit new world creation
    /// never overwrites any existing data or stage.
    pub fn create(&mut self,next:&[u8])->R<Commit>{
        let n=self.validate(next).map_err(Error::InvalidBytes)?;
        if n.revision!=1||n.entries!=0{return Err(Error::Revision)}
        let state=self.status()?;if state!=Status::Empty{return Err(Error::NotReady(state))}
        self.stage(Part::Pending,next)?;
        self.expect_part(Part::Primary,None)?;self.expect_part(Part::Previous,None)?;
        self.expect_part(Part::BackupPending,None)?;self.expect_part(Part::Pending,Some(next))?;
        rename_new(&self.dir,Part::Pending.name(),Part::Primary.name()).map_err(|e|uncertain("create-noclobber",e))?;
        self.checkpoint("create-published",true)?;
        self.dir.sync_all().map_err(|e|uncertain("create-dir-sync",e))?;
        self.checkpoint("create-dir-fsynced",true)?;
        self.authoritative_readback(next,n.revision,"create-readback")?;
        self.checkpoint("create-readback",true)?;
        Ok(Commit{revision:n.revision,changed:true})
    }
    /// Complete previous bytes CAS, monotonic revision (may represent many
    /// in-memory edits). Exact old==next is a checked no-op. Preserve last
    /// authoritative old primary via independent synced backup copy; never
    /// overwrite an invalid/incompatible/ambiguous backup or primary.
    pub fn update(&mut self,expected_old:&[u8],next:&[u8])->R<Commit>{
        let o=self.validate(expected_old).map_err(Error::InvalidBytes)?;
        let n=self.validate(next).map_err(Error::InvalidBytes)?;
        let i=self.inspect()?;let status=i.status();if status!=Status::Ready{return Err(Error::NotReady(status))}
        match i.primary{Entry::Valid(v)if v.bytes==expected_old=>{},_=>return Err(Error::Conflict)}
        if next==expected_old{return Ok(Commit{revision:o.revision,changed:false})}
        if n.revision<=o.revision{return Err(Error::Revision)}
        let prior=match i.previous{Entry::Missing=>None,Entry::Valid(v)=>Some(v.bytes),_=>unreachable!("ready previous")};
        self.stage(Part::Pending,next)?;
        if prior.as_deref()!=Some(expected_old){
            self.stage(Part::BackupPending,expected_old)?;
            self.expect_part(Part::Primary,Some(expected_old))?;
            self.expect_part(Part::Previous,prior.as_deref())?;
            self.expect_part(Part::BackupPending,Some(expected_old))?;
            if prior.is_none(){rename_new(&self.dir,Part::BackupPending.name(),Part::Previous.name())}
            else{rename(&self.dir,Part::BackupPending.name(),Part::Previous.name())}
                .map_err(|e|ioerr("backup-rename",e))?;
            self.checkpoint("backup-published",false)?;
            self.dir.sync_all().map_err(|e|ioerr("backup-dir-sync",e))?;
            self.checkpoint("backup-publish-dir-fsynced",false)?;
        }
        self.expect_part(Part::Primary,Some(expected_old))?;
        self.expect_part(Part::Previous,Some(expected_old))?;
        self.expect_part(Part::Pending,Some(next))?;
        self.expect_part(Part::BackupPending,None)?;
        rename(&self.dir,Part::Pending.name(),Part::Primary.name()).map_err(|e|uncertain("update-rename",e))?;
        self.checkpoint("update-published",true)?;
        self.dir.sync_all().map_err(|e|uncertain("update-dir-sync",e))?;
        self.checkpoint("update-dir-fsynced",true)?;
        self.authoritative_readback(next,n.revision,"update-readback")?;
        self.checkpoint("update-readback",true)?;
        Ok(Commit{revision:n.revision,changed:true})
    }
    /// Only explicit caller-selected exact valid candidate and only when
    /// primary is truly missing. No implicit promotion, overwrite, or
    /// discard of other candidates; status may remain RecoveryRequired.
    pub fn recover_missing(&mut self,source:Part,expected:&[u8])->R<Commit>{
        if source==Part::Primary{return Err(Error::NotReady(Status::RecoveryRequired))}
        let info=self.validate(expected).map_err(Error::InvalidBytes)?;
        self.expect_part(Part::Primary,None)?;
        self.expect_part(source,Some(expected))?;
        let mut f=open(&self.dir,source.name(),RDONLY).map_err(|e|ioerr("recover-open",e))?;
        self.verify_fd(&mut f,source,expected)?;
        f.sync_all().map_err(|e|ioerr("recover-file-sync",e))?;drop(f);
        rename_new(&self.dir,source.name(),Part::Primary.name()).map_err(|e|uncertain("recover-noclobber",e))?;
        self.checkpoint("recover-published",true)?;
        self.dir.sync_all().map_err(|e|uncertain("recover-dir-sync",e))?;
        self.checkpoint("recover-dir-fsynced",true)?;
        self.authoritative_readback(expected,info.revision,"recover-readback")?;
        self.checkpoint("recover-readback",true)?;
        Ok(Commit{revision:info.revision,changed:true})
    }
    /// Explicit exact bounded raw-byte CAS removal of only a stage. Even
    /// partial invalid SWD can be discarded if the inspected regular owned
    /// single-link file bytes match; never delete primary/previous or
    /// symlink/FIFO/dir/hardlink/foreign/oversized/unreadable object.
    pub fn discard_staging(&mut self,p:Part,expected:&[u8])->R<()>{
        self.guard_live()?;
        if !matches!(p,Part::Pending|Part::BackupPending){return Err(Error::NotReady(Status::RecoveryRequired))}
        if expected.len()>MAX_BYTES{return Err(Error::Conflict)}
        match read_raw(&self.dir,p){
            Raw::Bytes(b)if b==expected=>{},
            Raw::Invalid(e)=>return Err(Error::InvalidEntry(p,e)),
            _=>return Err(Error::Conflict),
        }
        let mut f=open(&self.dir,p.name(),RDONLY).map_err(|e|ioerr("discard-open",e))?;
        self.verify_fd(&mut f,p,expected)?;drop(f);
        unlink(&self.dir,p.name()).map_err(|e|ioerr("discard",e))?;
        self.checkpoint("discard-unlinked",true)?;
        self.dir.sync_all().map_err(|e|uncertain("discard-dir-sync",e))?;
        self.checkpoint("discard-dir-fsynced",true)
    }
}
