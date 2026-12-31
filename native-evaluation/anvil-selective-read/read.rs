// SPDX-License-Identifier: Apache-2.0
//! Bounded selective seek-based Anvil framing and chunk payload read.
//! Read-only regular closed file. No decompression, NBT, gameplay or raw export.
#[path="../anvil-container/src/lib.rs"]pub mod container;
use container::{Codec,Error as Format,HEADER_BYTES,SLOT_COUNT,SECTOR_BYTES,MAX_REGION_BYTES,region_coordinates,location_slot};
use std::{fs::File,io,os::unix::fs::{FileExt,MetadataExt}};
#[derive(Debug)]pub enum Error{Format(Format),Io(io::ErrorKind),Changed,NotRegular}
impl From<Format> for Error{fn from(x:Format)->Self{Self::Format(x)}}
impl From<io::Error> for Error{fn from(x:io::Error)->Self{Self::Io(x.kind())}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Meta{start:u32,count:u8,codec:Codec,payload:u32}
#[derive(Clone,Copy)]
struct Extent{start:u32,end:u32,slot:u16}
impl Extent{const EMPTY:Self=Self{start:0,end:0,slot:0};}
#[derive(Clone,Copy,PartialEq,Eq)]
struct Identity{dev:u64,ino:u64,len:u64,mtime:i64,mtime_ns:i64,ctime:i64,ctime_ns:i64}
fn identity(f:&File)->Result<Identity,Error>{
 let m=f.metadata()?;if !m.is_file(){return Err(Error::NotRegular)}
 Ok(Identity{dev:m.dev(),ino:m.ino(),len:m.len(),mtime:m.mtime(),mtime_ns:m.mtime_nsec(),ctime:m.ctime(),ctime_ns:m.ctime_nsec()})
}
fn size(n:u64)->Result<(),Error>{
 if n<HEADER_BYTES as u64{return Err(Format::RegionTooSmall.into())}
 if n>MAX_REGION_BYTES as u64{return Err(Format::RegionTooLarge.into())}
 if n%SECTOR_BYTES as u64!=0{return Err(Format::RegionUnaligned.into())}
 Ok(())
}
fn exact_at(file:&File,offset:u64,out:&mut[u8])->Result<(),Error>{
 file.read_exact_at(out,offset).map_err(Error::from)
}
fn parse_prefix(p:&[u8;5],e:Extent)->Result<Meta,Error>{
 let n=u32::from_be_bytes(p[..4].try_into().unwrap());
 let count=(e.end-e.start)as u8;let cap=u32::from(count)*SECTOR_BYTES as u32;
 if n==0||n>cap-4{return Err(Format::InvalidLength{slot:e.slot}.into())}
 let raw=p[4];if raw&128!=0{return Err(Format::ExternalChunk{slot:e.slot,codec:raw}.into())}
 if n==1{return Err(Format::InvalidLength{slot:e.slot}.into())}
 let codec=match raw{1=>Codec::Gzip,2=>Codec::Zlib,3=>Codec::Uncompressed,
 _=>return Err(Format::UnsupportedCodec{slot:e.slot,codec:raw}.into())};
 Ok(Meta{start:e.start,count,codec,payload:n-1})
}
pub struct Chunk{pub codec:Codec,pub payload:Vec<u8>,pub sector_offset:u32,pub sector_count:u8}
pub struct Index{file:File,identity:Identity,rx:i32,rz:i32,records:Box<[Option<Meta>;SLOT_COUNT]>,n:u16}
impl Index{
    /// Takes an already-open regular seekable file. Caller must supply an
    /// explicitly authorized closed stable source, not concurrent live MC.
    /// Check identity and timestamps on same FD around reads; not proof
    /// against arbitrary malicious rewrites/staged filesystem changes.
    pub fn parse(file:File,rx:i32,rz:i32)->Result<Self,Error>{
        let id=identity(&file)?;size(id.len)?;
        let range=i32::MIN.div_euclid(32)..=i32::MAX.div_euclid(32);
        if !range.contains(&rx)||!range.contains(&rz){return Err(Format::RegionCoordinatesOutOfRange.into())}
        let mut header=[0u8;HEADER_BYTES];exact_at(&file,0,&mut header)?;
        let mut extents=[Extent::EMPTY;SLOT_COUNT];let mut n=0;
        for (slot,p)in header[..SECTOR_BYTES].chunks_exact(4).enumerate(){
            let word=u32::from_be_bytes(p.try_into().unwrap());if word==0{continue}
            let start=word>>8;let count=word&255;let slot=slot as u16;
            if start<2||count==0{return Err(Format::InvalidLocation{slot}.into())}
            let end=start.checked_add(count).ok_or(Format::ExtentOutOfBounds{slot})?;
            if u64::from(end)>id.len/SECTOR_BYTES as u64{return Err(Format::ExtentOutOfBounds{slot}.into())}
            extents[n]=Extent{start,end,slot};n+=1;
        }
        let used=&mut extents[..n];used.sort_unstable_by_key(|e|(e.start,e.end,e.slot));
        for pair in used.windows(2){
            let(a,b)=(pair[0],pair[1]);if a.start==b.start&&a.end==b.end{return Err(Format::DuplicateExtent{first:a.slot,second:b.slot}.into())}
            if a.end>b.start{return Err(Format::Overlap{first:a.slot,second:b.slot}.into())}
        }
        let mut records=Box::new([None;SLOT_COUNT]);let mut prefix=[0u8;5];
        for &e in used.iter(){
            // Even unrequested entries validated. No unsupported skip.
            exact_at(&file,u64::from(e.start)*SECTOR_BYTES as u64,&mut prefix)?;
            records[e.slot as usize]=Some(parse_prefix(&prefix,e)?);
        }
        if identity(&file)?!=id{return Err(Error::Changed)}
        Ok(Self{file,identity:id,rx,rz,records,n:n as u16})
    }
    pub fn occupied_chunks(&self)->u16{self.n}
    pub fn metadata_backing(&self)->usize{size_of::<[Option<Meta>;SLOT_COUNT]>()}
    pub fn read_chunk(&self,cx:i32,cz:i32)->Result<Chunk,Error>{
        if region_coordinates(cx,cz)!=(self.rx,self.rz){return Err(Format::ForeignRegion.into())}
        if identity(&self.file)?!=self.identity{return Err(Error::Changed)}
        let slot=location_slot(cx,cz);
        let m=self.records[slot].ok_or(Format::MissingChunk)?;
        let e=Extent{start:m.start,end:m.start+u32::from(m.count),slot:slot as u16};
        let at=u64::from(m.start)*SECTOR_BYTES as u64;let mut prefix=[0u8;5];
        exact_at(&self.file,at,&mut prefix)?;
        if parse_prefix(&prefix,e).ok()!=Some(m){return Err(Error::Changed)}
        let mut payload=vec![0u8;m.payload as usize];exact_at(&self.file,at+5,&mut payload)?;
        if identity(&self.file)?!=self.identity{return Err(Error::Changed)}
        Ok(Chunk{codec:m.codec,payload,sector_offset:m.start,sector_count:m.count})
    }
}
