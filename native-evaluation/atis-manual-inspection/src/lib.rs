// SPDX-License-Identifier: Apache-2.0
//! One explicit, already selected ATIS frame. Existing strict decoder is
//! authoritative. No imported world/gameplay/mesh or identity disclosure.
#![forbid(unsafe_code)]
use anvil_typed_import::{Builtins,Mapping,CELLS,BUILTIN_COUNT,codec};
use core::fmt;

pub const MAX_INPUT_BYTES:usize=codec::MAX_ENCODED_BYTES;
pub const MIN_INPUT_BYTES:usize=codec::HEADER_BYTES+8;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Length,Registry,Decode(codec::Error),Invariant,Allocation,
    NonRegular,Changed,Io,Platform,
}
impl Error{
    pub const fn code(self)->&'static str{match self{
        Self::Length=>"length",Self::Registry=>"registry",Self::Invariant=>"invariant",
        Self::Allocation=>"allocation",Self::NonRegular=>"non_regular",Self::Changed=>"changed",
        Self::Io=>"io",Self::Platform=>"platform",
        Self::Decode(x)=>match x{
            codec::Error::Length=>"decode_length",codec::Error::Magic=>"decode_magic",
            codec::Error::Version=>"decode_version",codec::Error::Flags=>"decode_flags",
            codec::Error::RegistryMismatch=>"decode_registry",codec::Error::Origin=>"decode_origin",
            codec::Error::Checksum=>"decode_checksum",codec::Error::Key=>"decode_key",
            codec::Error::PaletteOrder=>"decode_palette",codec::Error::ClaimMismatch=>"decode_claim",
            codec::Error::Index=>"decode_index",codec::Error::Allocation=>"decode_allocation",
        },
    }}
}
impl fmt::Display for Error{fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.write_str(self.code())}}
impl std::error::Error for Error{}

/// Distinct canonical *local palette identities*, including unused entries.
/// Property pairs are counted once per local identity, or weighted by actual
/// saved cell occurrences respectively; no property key/value is emitted.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Counts{
    entries:u32,
    used_entries:u32,
    cells:u32,
    entries_with_properties:u32,
    used_entries_with_properties:u32,
    cells_with_properties:u32,
    palette_property_pairs:u32,
    cell_property_pairs:u32,
}
impl Counts{
    pub const fn entries(self)->u32{self.entries}
    pub const fn used_entries(self)->u32{self.used_entries}
    pub const fn cells(self)->u32{self.cells}
    pub const fn entries_with_properties(self)->u32{self.entries_with_properties}
    pub const fn used_entries_with_properties(self)->u32{self.used_entries_with_properties}
    pub const fn cells_with_properties(self)->u32{self.cells_with_properties}
    pub const fn palette_property_pairs(self)->u32{self.palette_property_pairs}
    pub const fn cell_property_pairs(self)->u32{self.cell_property_pairs}
    pub const fn unused_entries(self)->u32{self.entries-self.used_entries}
    fn add(&mut self,cells:u16,properties:u32)->Result<(),Error>{
        if cells as usize>CELLS||properties>64{return Err(Error::Invariant)}
        self.entries+=1;self.cells+=u32::from(cells);
        self.used_entries+=u32::from(cells!=0);
        if properties!=0{
            self.entries_with_properties+=1;
            self.used_entries_with_properties+=u32::from(cells!=0);
            self.cells_with_properties+=u32::from(cells);
        }
        self.palette_property_pairs+=properties;
        self.cell_property_pairs+=properties*u32::from(cells);
        Ok(())
    }
    fn json(self)->String{
        format!(concat!("{{\"entries\":{},\"used_entries\":{},\"unused_entries\":{},",
            "\"cells\":{},\"entries_with_properties\":{},\"used_entries_with_properties\":{},",
            "\"cells_with_properties\":{},\"palette_property_pairs\":{},\"cell_property_pairs\":{}}}"),
            self.entries,self.used_entries,self.unused_entries(),self.cells,self.entries_with_properties,
            self.used_entries_with_properties,self.cells_with_properties,self.palette_property_pairs,self.cell_property_pairs)
    }
}
/// Aggregate-only report. No names, values, coordinates, cell arrays or
/// raw bytes escape; checksum is an explicit local opt-in.
#[derive(Clone,Copy,PartialEq,Eq)]
pub struct Report{
    file_bytes:usize,
    claims_included:bool,
    palette_entries:u32,
    mapped:Counts,
    unsupported:Counts,
    checksum:[u8;32],
}
impl fmt::Debug for Report{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        f.debug_struct("Report").field("file_bytes",&self.file_bytes).field("claims_included",&self.claims_included)
            .field("palette_entries",&self.palette_entries).field("mapped",&self.mapped)
            .field("unsupported",&self.unsupported).finish()
    }
}
impl Report{
    pub const fn file_bytes(&self)->usize{self.file_bytes}
    pub const fn claims_included(&self)->bool{self.claims_included}
    pub const fn palette_entries(&self)->u32{self.palette_entries}
    pub const fn mapped_storage(&self)->Counts{self.mapped}
    pub const fn unsupported_storage(&self)->Counts{self.unsupported}
    /// Semantic section fingerprint (includes origin, sorted exact palette
    /// including unused identities, and packed cells); not authentication.
    /// Must not be attached to telemetry/feedback. Explicit local display only.
    pub const fn local_checksum(&self)->[u8;32]{self.checksum}
    pub fn json(&self,include_local_checksum:bool)->String{
        let mut out=format!(concat!("{{\"status\":\"validated_read_only\",\"wire_version\":{},",
            "\"registry_version\":2,\"registry_builtin_count\":{},\"cells\":{},",
            "\"file_bytes\":{},\"mapping_claims_included\":{},\"palette_entries\":{},",
            "\"mapped_storage\":{},\"unsupported_storage\":{},",
            "\"playable\":false,\"world_imported\":false,\"network\":false"),
            codec::VERSION,BUILTIN_COUNT,CELLS,self.file_bytes,self.claims_included,self.palette_entries,
            self.mapped.json(),self.unsupported.json());
        if include_local_checksum{
            use fmt::Write;
            out.push_str(",\"local_section_checksum_sha256\":\"");
            for b in self.checksum{write!(&mut out,"{b:02x}").expect("String formatting");}
            out.push('"');
        }
        out.push('}');out
    }
}

/// Inspect only complete bounded ATIS wire-v1 / registry-v2 frame bytes.
/// Existing strict decode verifies CRC, registry fingerprint, canonical keys,
/// optional claims and every packed cell; no fallback or lossy classification.
pub fn inspect(bytes:&[u8])->Result<Report,Error>{
    if !(MIN_INPUT_BYTES..=MAX_INPUT_BYTES).contains(&bytes.len()){return Err(Error::Length)}
    let builtins=Builtins::new().map_err(|_|Error::Registry)?;
    let decoded=codec::decode(bytes,&builtins).map_err(Error::Decode)?;
    let section=decoded.section();let n=section.palette_len();
    if !(1..=CELLS).contains(&n){return Err(Error::Invariant)}
    // One bounded stack histogram. 4096 positions, u16 count maximum 4096.
    let mut cell_counts=[0u16;CELLS];
    for i in 0..CELLS{
        let at=section.local_index(i).ok_or(Error::Invariant)? as usize;
        if at>=n{return Err(Error::Invariant)}
        cell_counts[at]=cell_counts[at].checked_add(1).ok_or(Error::Invariant)?;
    }
    let mut mapped=Counts::default();let mut unsupported=Counts::default();
    for (i,&cells) in cell_counts[..n].iter().enumerate(){
        let state=section.state(u16::try_from(i).map_err(|_|Error::Invariant)?).ok_or(Error::Invariant)?;
        let properties=u32::try_from(state.properties().len()).map_err(|_|Error::Invariant)?;
        match state.mapping(){
            Mapping::ExactBuiltin(_)=>mapped.add(cells,properties)?,
            Mapping::Unsupported=>unsupported.add(cells,properties)?,
        }
    }
    let cov=section.coverage();
    if mapped.cells as usize!=cov.exact_builtin_cells||unsupported.cells as usize!=cov.unsupported_cells||
       mapped.entries as usize!=cov.exact_builtin_entries||unsupported.entries as usize!=cov.unsupported_entries||
       mapped.cells+unsupported.cells!=CELLS as u32||mapped.entries+unsupported.entries!=n as u32{
        return Err(Error::Invariant)
    }
    Ok(Report{file_bytes:bytes.len(),claims_included:decoded.claims_included(),palette_entries:n as u32,
        mapped,unsupported,checksum:section.section_fingerprint()})
}

#[cfg(all(target_os="linux",target_arch="x86_64"))]
mod selected_file{
    use super::{Error,MAX_INPUT_BYTES,MIN_INPUT_BYTES};
    use std::{fs::{self,File,Metadata,OpenOptions},io::{Read,ErrorKind},path::Path};
    use std::os::unix::fs::{MetadataExt,OpenOptionsExt};
    // Linux x86_64 ABI constants; never use these hardcoded values on other targets.
    const O_NONBLOCK:i32=0o4000;const O_NOFOLLOW:i32=0o400000;
    struct Guard{file:File,initial:Metadata}
    fn check_size(m:&Metadata)->Result<(),Error>{
        if !m.is_file(){return Err(Error::NonRegular)}
        if m.len()<MIN_INPUT_BYTES as u64||m.len()>MAX_INPUT_BYTES as u64{return Err(Error::Length)}
        Ok(())
    }
    fn same(a:&Metadata,b:&Metadata)->bool{
        a.is_file()&&b.is_file()&&a.dev()==b.dev()&&a.ino()==b.ino()&&a.len()==b.len()&&a.mode()==b.mode()&&
        a.mtime()==b.mtime()&&a.mtime_nsec()==b.mtime_nsec()&&a.ctime()==b.ctime()&&a.ctime_nsec()==b.ctime_nsec()
    }
    fn open_selected(path:&Path)->Result<Guard,Error>{
        let selected=fs::symlink_metadata(path).map_err(|_|Error::Io)?;check_size(&selected)?;
        let file=OpenOptions::new().read(true).custom_flags(O_NONBLOCK|O_NOFOLLOW).open(path).map_err(|_|Error::Io)?;
        let initial=file.metadata().map_err(|_|Error::Io)?;
        if !same(&selected,&initial){return Err(Error::Changed)}
        check_size(&initial)?;Ok(Guard{file,initial})
    }
    fn read_guard(path:&Path,guard:Guard)->Result<Vec<u8>,Error>{
        let Guard{mut file,initial}=guard;
        let len=usize::try_from(initial.len()).map_err(|_|Error::Length)?;
        let mut data=Vec::new();data.try_reserve_exact(len).map_err(|_|Error::Allocation)?;
        if data.capacity()>MAX_INPUT_BYTES{return Err(Error::Allocation)}
        data.resize(len,0);file.read_exact(&mut data).map_err(|e|if e.kind()==ErrorKind::UnexpectedEof{Error::Changed}else{Error::Io})?;
        // One extra-byte probe, no unbounded read_to_end, reject growth.
        let mut next=[0u8;1];
        loop{match file.read(&mut next){
            Ok(0)=>break,Ok(_)=>return Err(Error::Changed),Err(e)if e.kind()==ErrorKind::Interrupted=>continue,
            Err(_)=>return Err(Error::Io),
        }}
        let after=file.metadata().map_err(|_|Error::Io)?;
        let current=fs::symlink_metadata(path).map_err(|_|Error::Changed)?;
        if !same(&initial,&after)||!same(&after,&current){return Err(Error::Changed)}
        Ok(data)
    }
    pub(super) fn read(path:&Path)->Result<Vec<u8>,Error>{read_guard(path,open_selected(path)?)}

    #[cfg(test)]
    mod tests{
        use super::*;
        use std::sync::atomic::{AtomicU64,Ordering};
        static ID:AtomicU64=AtomicU64::new(0);
        struct Temp(std::path::PathBuf);
        impl Temp{fn new()->Self{
            let p=std::env::temp_dir().join(format!("atis-manual-{}-{}",std::process::id(),ID.fetch_add(1,Ordering::Relaxed)));
            fs::create_dir(&p).unwrap();Self(p)
        }}
        impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
        #[test]fn exact_regular_closed_and_mismatch_guards(){
            let dir=Temp::new();let p=dir.0.join("selected");
            let bytes=vec![9;MIN_INPUT_BYTES];fs::write(&p,&bytes).unwrap();assert_eq!(read(&p).unwrap(),bytes);
            let g=open_selected(&p).unwrap();fs::write(&p,vec![3;MIN_INPUT_BYTES+1]).unwrap();
            assert_eq!(read_guard(&p,g).unwrap_err(),Error::Changed);
            let g=open_selected(&p).unwrap();fs::write(&p,vec![3;MIN_INPUT_BYTES]).unwrap();
            assert_eq!(read_guard(&p,g).unwrap_err(),Error::Changed);
            let g=open_selected(&p).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
            fs::write(&p,vec![7;MIN_INPUT_BYTES]).unwrap();
            assert_eq!(read_guard(&p,g).unwrap_err(),Error::Changed);
            let g=open_selected(&p).unwrap();fs::rename(&p,dir.0.join("old")).unwrap();fs::write(&p,&bytes).unwrap();
            assert_eq!(read_guard(&p,g).unwrap_err(),Error::Changed);
            let g=open_selected(&p).unwrap();fs::remove_file(&p).unwrap();assert_eq!(read_guard(&p,g).unwrap_err(),Error::Changed);
            let symlink=dir.0.join("symbolic");std::os::unix::fs::symlink(dir.0.join("old"),&symlink).unwrap();
            assert_eq!(read(&symlink).unwrap_err(),Error::NonRegular);
            assert_eq!(read(&dir.0).unwrap_err(),Error::NonRegular);
            fs::File::create(&p).unwrap().set_len((MAX_INPUT_BYTES+1)as u64).unwrap();assert_eq!(read(&p).unwrap_err(),Error::Length);
        }
    }
}
/// Manual, read-only one closed explicit regular file on Linux x86_64.
/// No following final symlink, no FIFO/device, no scan, no writes. Metadata
/// compared before/after and path checked again; not an authenticated snapshot
/// against a malicious mutable parent/filesystem. No arbitrary path in errors.
pub fn inspect_selected_file(path:&std::path::Path)->Result<Report,Error>{
    #[cfg(all(target_os="linux",target_arch="x86_64"))]
    {inspect(&selected_file::read(path)?)}
    #[cfg(not(all(target_os="linux",target_arch="x86_64")))]
    {let _=path;Err(Error::Platform)}
}
