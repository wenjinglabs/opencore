//! Bounded, read-only Anvil `.mca` container index. No decompression, NBT,
//! game assets, world mutation or native dependencies. The complete occupied
//! header is checked once; returned payloads borrow the immutable input.
//! Unsupported codecs/external chunks fail the whole region (even unselected).
#![forbid(unsafe_code)]

use core::fmt;

pub const SECTOR_BYTES: usize = 4096;
pub const SLOT_COUNT: usize = 1024;
pub const HEADER_BYTES: usize = 2 * SECTOR_BYTES;
/// Evaluation safety limit; oversized regions explicitly fail. A future
/// importer may choose a separate bounded mapping/streaming policy.
pub const MAX_REGION_BYTES: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec { Gzip = 1, Zlib = 2, Uncompressed = 3 }
impl Codec {
    pub const fn id(self) -> u8 { self as u8 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    RegionTooSmall,
    RegionTooLarge,
    RegionUnaligned,
    RegionCoordinatesOutOfRange,
    ForeignRegion,
    MissingChunk,
    InvalidLocation { slot: u16 },
    ExtentOutOfBounds { slot: u16 },
    DuplicateExtent { first: u16, second: u16 },
    Overlap { first: u16, second: u16 },
    InvalidLength { slot: u16 },
    ExternalChunk { slot: u16, codec: u8 },
    UnsupportedCodec { slot: u16, codec: u8 },
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for Error {}

/// Region coordinates calculated from world chunk coordinates, including
/// negative positions (floor division, not truncating division).
pub fn region_coordinates(cx: i32, cz: i32) -> (i32, i32) {
    (cx.div_euclid(32), cz.div_euclid(32))
}
/// Location-table slot for a world chunk coordinate.
pub fn location_slot(cx: i32, cz: i32) -> usize {
    cx.rem_euclid(32) as usize + 32 * cz.rem_euclid(32) as usize
}

#[derive(Clone, Copy)]
struct Extent { start: u32, end: u32, slot: u16 }
impl Extent {
    const EMPTY: Self = Self { start: 0, end: 0, slot: 0 };
    fn count(self) -> u8 { (self.end - self.start) as u8 }
    fn allocated_bytes(self) -> usize { usize::from(self.count()) * SECTOR_BYTES }
}

/// Exactly the bytes after the record's length and compression byte, including
/// any codec framing, excluding sector padding. Codec 3 is uncompressed.
/// The parser does not inspect the payload for a valid compressed stream/NBT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkRecord<'a> {
    pub codec: Codec,
    pub payload: &'a [u8],
    pub sector_offset: u32,
    pub sector_count: u8,
}
impl ChunkRecord<'_> {
    pub fn allocated_bytes(&self) -> usize { usize::from(self.sector_count) * SECTOR_BYTES }
    /// Anvil length-prefix value (one codec byte plus payload).
    pub fn record_length(&self) -> usize { 1 + self.payload.len() }
}

/// Validated borrowed region with constant retained metadata. No extent
/// table is retained; the temporary fixed 1024-element stack index is sorted
/// only at construction. A chunk lookup reads its immutable location entry.
pub struct Region<'a> {
    bytes: &'a [u8],
    rx: i32,
    rz: i32,
    occupied: u16,
}

fn check_size(len: usize) -> Result<(), Error> {
    if len < HEADER_BYTES { return Err(Error::RegionTooSmall); }
    if len > MAX_REGION_BYTES { return Err(Error::RegionTooLarge); }
    if len % SECTOR_BYTES != 0 { return Err(Error::RegionUnaligned); }
    Ok(())
}

fn read_extent(bytes: &[u8], slot: usize) -> Result<Option<Extent>, Error> {
    // Internal caller supplies slot<1024 and previously bounded full header.
    let at = 4 * slot;
    let prefix = bytes.get(at..at + 4).ok_or(Error::InvalidLocation { slot: slot as u16 })?;
    let word = u32::from_be_bytes(prefix.try_into().map_err(|_|Error::InvalidLocation { slot: slot as u16 })?);
    if word == 0 { return Ok(None); }
    let start = word >> 8;
    let count = word & 255;
    let slot = slot as u16;
    if start < 2 || count == 0 { return Err(Error::InvalidLocation { slot }); }
    let end = start.checked_add(count).ok_or(Error::ExtentOutOfBounds { slot })?;
    if end as usize > bytes.len() / SECTOR_BYTES { return Err(Error::ExtentOutOfBounds { slot }); }
    Ok(Some(Extent { start, end, slot }))
}

fn parse_record(bytes: &[u8], e: Extent) -> Result<ChunkRecord<'_>, Error> {
    // Extent has already been validated against aligned bytes, so the
    // fixed prefix/codec byte are safe. Length checked before payload slice.
    let at = e.start as usize * SECTOR_BYTES;
    let prefix = bytes.get(at..at + 4).ok_or(Error::InvalidLength { slot: e.slot })?;
    let len = u32::from_be_bytes(prefix.try_into().map_err(|_|Error::InvalidLength { slot: e.slot })?) as usize;
    if len == 0 || len > e.allocated_bytes() - 4 {
        return Err(Error::InvalidLength { slot: e.slot });
    }
    let end = at.checked_add(4).and_then(|x| x.checked_add(len))
        .filter(|&x| x <= bytes.len()).ok_or(Error::InvalidLength { slot: e.slot })?;
    let raw = *bytes.get(at + 4).ok_or(Error::InvalidLength { slot: e.slot })?;
    if raw & 0x80 != 0 { return Err(Error::ExternalChunk { slot: e.slot, codec: raw }); }
    // External stub records can legitimately contain only their flag byte;
    // identify that unsupported format explicitly, but internal records need
    // at least one payload byte.
    if len == 1 { return Err(Error::InvalidLength { slot: e.slot }); }
    let codec = match raw {
        1 => Codec::Gzip,
        2 => Codec::Zlib,
        3 => Codec::Uncompressed,
        _ => return Err(Error::UnsupportedCodec { slot: e.slot, codec: raw }),
    };
    let payload = bytes.get(at + 5..end).ok_or(Error::InvalidLength { slot: e.slot })?;
    Ok(ChunkRecord { codec, payload, sector_offset: e.start, sector_count: e.count() })
}

impl<'a> Region<'a> {
    /// Verify every occupied location and record length/codec, including
    /// unrequested slots. Sector 0 (locations) and sector 1 (timestamps)
    /// are always reserved; timestamp contents deliberately ignored.
    pub fn parse(bytes: &'a [u8], rx: i32, rz: i32) -> Result<Self, Error> {
        check_size(bytes.len())?;
        let range = i32::MIN.div_euclid(32)..=i32::MAX.div_euclid(32);
        if !range.contains(&rx) || !range.contains(&rz) { return Err(Error::RegionCoordinatesOutOfRange); }
        let mut extents = [Extent::EMPTY; SLOT_COUNT];
        let mut n = 0;
        for slot in 0..SLOT_COUNT {
            if let Some(e) = read_extent(bytes, slot)? { extents[n] = e; n += 1; }
        }
        let used = &mut extents[..n];
        used.sort_unstable_by_key(|e| (e.start, e.end, e.slot));
        for pair in used.windows(2) {
            let (a,b) = (pair[0], pair[1]);
            if a.start == b.start && a.end == b.end {
                return Err(Error::DuplicateExtent { first: a.slot, second: b.slot });
            }
            if a.end > b.start { return Err(Error::Overlap { first: a.slot, second: b.slot }); }
        }
        // No silently skipped occupied record with unsupported framing.
        for &e in used.iter() { parse_record(bytes, e)?; }
        Ok(Self { bytes, rx, rz, occupied: n as u16 })
    }
    pub fn occupied_chunks(&self) -> u16 { self.occupied }
    pub fn region_coordinates(&self) -> (i32, i32) { (self.rx, self.rz) }
    pub fn chunk(&self, cx: i32, cz: i32) -> Result<ChunkRecord<'a>, Error> {
        if region_coordinates(cx, cz) != (self.rx, self.rz) { return Err(Error::ForeignRegion); }
        let e = read_extent(self.bytes, location_slot(cx, cz))?.ok_or(Error::MissingChunk)?;
        parse_record(self.bytes, e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn region(sectors: usize) -> Vec<u8> { vec![0; sectors * SECTOR_BYTES] }
    fn location(b: &mut [u8], slot: usize, start: u32, n: u8) {
        b[4*slot..4*slot+4].copy_from_slice(&((start << 8) | u32::from(n)).to_be_bytes());
    }
    fn record(b: &mut [u8], sector: u32, codec: u8, data: &[u8]) {
        let at = sector as usize * SECTOR_BYTES;
        b[at..at+4].copy_from_slice(&(1 + data.len() as u32).to_be_bytes());
        b[at+4]=codec;
        b[at+5..at+5+data.len()].copy_from_slice(data);
    }
    fn prefix(b: &mut [u8], sector: usize, n: u32) { b[sector*SECTOR_BYTES..sector*SECTOR_BYTES+4].copy_from_slice(&n.to_be_bytes()); }
    fn fail(b: &[u8], expected: Error) { assert_eq!(Region::parse(b,0,0).err(),Some(expected)); }

    #[test] fn negative_coordinates_and_borrowed_payload() {
        assert_eq!(region_coordinates(-1,-32),(-1,-1));
        assert_eq!(location_slot(-1,-32),31);
        assert_eq!(region_coordinates(-33,32),(-2,1));
        assert_eq!(location_slot(i32::MIN,i32::MAX),992);
        let mut b=region(4); location(&mut b,31,2,1); record(&mut b,2,2,b"opaque zlib bytes");
        b[HEADER_BYTES-1]=255; // timestamps are ignored, not interpreted as locations
        let r=Region::parse(&b,-1,-1).unwrap(); assert_eq!(r.occupied_chunks(),1);
        let c=r.chunk(-1,-32).unwrap(); assert_eq!(c.codec,Codec::Zlib); assert_eq!(c.payload,b"opaque zlib bytes");
        assert_eq!(c.payload.as_ptr(),b[2*SECTOR_BYTES+5..].as_ptr());
        assert_eq!(c.record_length(),18); assert_eq!(c.allocated_bytes(),4096);
        assert_eq!(r.chunk(0,-32),Err(Error::ForeignRegion)); assert_eq!(r.chunk(-2,-32),Err(Error::MissingChunk));
    }
    #[test] fn size_bounds_and_coordinate_limits() {
        assert_eq!(check_size(HEADER_BYTES-1),Err(Error::RegionTooSmall));
        assert_eq!(check_size(MAX_REGION_BYTES+1),Err(Error::RegionTooLarge));
        assert_eq!(check_size(HEADER_BYTES+1),Err(Error::RegionUnaligned));
        assert!(check_size(MAX_REGION_BYTES).is_ok());
        let b=region(2); assert!(Region::parse(&b,0,0).is_ok());
        assert_eq!(Region::parse(&b,i32::MAX,0).err(),Some(Error::RegionCoordinatesOutOfRange));
        assert!(Region::parse(&b,i32::MIN.div_euclid(32),i32::MAX.div_euclid(32)).is_ok());
        let mut c=region(3);location(&mut c,0,2,1); record(&mut c,2,3,b"x"); c.pop();fail(&c,Error::RegionUnaligned);
    }
    #[test] fn location_reserved_zero_and_out_of_bounds() {
        let mut b=region(4);
        for (start,n) in [(0,1),(1,1),(2,0)] {location(&mut b,7,start,n); fail(&b,Error::InvalidLocation{slot:7});}
        for (start,n) in [(4,1),(3,2),(0xFF_FFFF,255)] {location(&mut b,7,start,n);fail(&b,Error::ExtentOutOfBounds{slot:7});}
    }
    #[test] fn duplicate_overlap_and_adjacent_extents() {
        let mut b=region(6);location(&mut b,1,2,2);location(&mut b,2,2,2);
        fail(&b,Error::DuplicateExtent{first:1,second:2});
        location(&mut b,2,3,1);fail(&b,Error::Overlap{first:1,second:2});
        location(&mut b,2,2,1);fail(&b,Error::Overlap{first:2,second:1});
        location(&mut b,2,4,2);record(&mut b,2,1,b"x");record(&mut b,4,3,b"y");
        let r=Region::parse(&b,0,0).unwrap();assert_eq!(r.occupied_chunks(),2);assert_eq!(r.chunk(1,0).unwrap().codec,Codec::Gzip);assert_eq!(r.chunk(2,0).unwrap().codec,Codec::Uncompressed);
    }
    #[test] fn record_length_exact_boundary_and_padding() {
        let mut b=region(3);location(&mut b,0,2,1);
        for n in [0,1,4093,u32::MAX]{prefix(&mut b,2,n);fail(&b,Error::InvalidLength{slot:0});}
        let payload=vec![0xA5;4091];record(&mut b,2,3,&payload);let r=Region::parse(&b,0,0).unwrap();assert_eq!(r.chunk(0,0).unwrap().payload,payload);assert_eq!(r.chunk(0,0).unwrap().record_length(),4092);
        record(&mut b,2,2,b"abc"); let r=Region::parse(&b,0,0).unwrap(); assert_eq!(r.chunk(0,0).unwrap().payload,b"abc");
        let mut c=region(4);location(&mut c,0,2,2);let p=vec![7;8192-5];record(&mut c,2,3,&p);assert_eq!(Region::parse(&c,0,0).unwrap().chunk(0,0).unwrap().payload,p);
    }
    #[test] fn external_and_unknown_unrequested_fail_closed() {
        let mut b=region(4);location(&mut b,0,2,1);record(&mut b,2,2,b"good");location(&mut b,1023,3,1);
        for raw in [0x80,0x81,0x82,0x83,0xFF] {record(&mut b,3,raw,b"x");fail(&b,Error::ExternalChunk{slot:1023,codec:raw});}
        record(&mut b,3,0x82,b"x");prefix(&mut b,3,1);fail(&b,Error::ExternalChunk{slot:1023,codec:0x82});
        for raw in [0,4,5,127] {record(&mut b,3,raw,b"x");fail(&b,Error::UnsupportedCodec{slot:1023,codec:raw});}
        record(&mut b,3,2,b"bad length");prefix(&mut b,3,4093);fail(&b,Error::InvalidLength{slot:1023});
    }
    #[test] fn malformed_header_fuzz_never_panics() {
        let mut seed=0x12345678u32;
        for _ in 0..256 {
            let mut b=region(6);
            for slot in 0..32 {seed^=seed<<13;seed^=seed>>17;seed^=seed<<5; b[slot*4..slot*4+4].copy_from_slice(&seed.to_be_bytes());}
            let _=Region::parse(&b,0,0);
        }
    }
}
