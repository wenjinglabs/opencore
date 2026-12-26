// SPDX-License-Identifier: Apache-2.0
//! Minimal static Linux process image. Addresses are offsets into owned regions,
//! never host pointers. No executable mappings or external loader are needed.
use super::{Cpu, Isa};
use std::{
    cell::Cell,
    ffi::OsString,
    io::{self, Read, Seek, SeekFrom},
};

const X: u32 = 1;
const W: u32 = 2;
const R: u32 = 4;
const IMAGE_LIMIT: usize = 64 << 20;
pub(super) const FILE_LIMIT: usize = 16 << 20;
const STACK_TOP: u64 = 0x7fff_ffff_0000;
const STACK_SIZE: usize = 1024 * 1024;

struct Region {
    start: u64,
    end: u64,
    flags: u32,
    anonymous: bool,
    data: Vec<u8>,
}

impl Region {
    #[inline]
    fn contains(&self, addr: u64, n: usize, flags: u32) -> bool {
        addr >= self.start
            && addr < self.end
            && n as u64 <= self.end - addr
            && self.flags & flags == flags
    }
}

#[derive(Default)]
pub(super) struct Memory {
    regions: Vec<Region>,
    last_data: Cell<usize>,
    pub(super) mapped: usize,
}

impl Memory {
    fn map(&mut self, start: u64, len: usize, flags: u32) -> Result<&mut [u8], String> {
        let end = start
            .checked_add(len as u64)
            .ok_or("segment address overflow")?;
        if len == 0 || len > IMAGE_LIMIT - self.mapped || start < 4096 || end > STACK_TOP {
            return Err("invalid guest region or image exceeds 64 MiB".into());
        }
        if self.regions.iter().any(|s| start < s.end && s.start < end) {
            return Err("overlapping guest regions".into());
        }
        if flags & (W | X) == (W | X) {
            return Err("writable executable segment is unsupported".into());
        }
        self.regions.push(Region {
            start,
            end,
            flags,
            anonymous: false,
            data: vec![0; len],
        });
        self.mapped += len;
        Ok(&mut self.regions.last_mut().unwrap().data)
    }

    // brk advertises a fixed break. Linux reports the unchanged address
    // on growth failure, so musl uses its anonymous mapping fallback.
    pub(super) fn fixed_break(&self) -> u64 {
        self.regions
            .iter()
            .filter(|r| !r.anonymous && r.end < STACK_TOP)
            .map(|r| r.end.next_multiple_of(4096))
            .max()
            .unwrap_or(4096)
    }

    fn data_permissions(prot: u64) -> Option<u32> {
        // Linux PROT_READ/WRITE bits differ from ELF p_flags. Never add X.
        match prot {
            0 => Some(0),
            1 => Some(R),
            2 => Some(W),
            3 => Some(R | W),
            _ => None,
        }
    }

    pub(super) fn anonymous(&mut self, length: u64, prot: u64) -> u64 {
        const ENOMEM: u64 = (-12i64) as u64;
        const EINVAL: u64 = (-22i64) as u64;
        let Some(flags) = Self::data_permissions(prot) else {
            return EINVAL;
        };
        if length == 0 {
            return EINVAL;
        }
        if length > (IMAGE_LIMIT - self.mapped) as u64 || self.regions.len() >= 2048 {
            return ENOMEM;
        }
        let size = length.next_multiple_of(4096);
        let mut addr = 1u64 << 36;
        // Leave the original immutable executable and stack mappings alone.
        // Freed holes and guard-page splits can leave the list unordered.
        // Sorting keeps first-fit monotonic even after an address is reused.
        self.regions.sort_unstable_by_key(|r| r.start);
        for r in &self.regions {
            if r.end > addr && r.start < addr + size {
                addr = r.end.next_multiple_of(4096);
            }
        }
        if self.map(addr, size as usize, flags).is_err() {
            return ENOMEM;
        }
        self.regions.last_mut().unwrap().anonymous = true;
        addr
    }

    // Only anonymous data mappings are mutable. Permit a subrange of a
    // single mapping, e.g. a guard page followed by writable musl metadata.
    pub(super) fn change_mapping(&mut self, addr: u64, length: u64, prot: Option<u64>) -> u64 {
        const EINVAL: u64 = (-22i64) as u64;
        if addr & 4095 != 0 || length == 0 || length > IMAGE_LIMIT as u64 {
            return EINVAL;
        }
        let n = length.next_multiple_of(4096) as usize;
        let Some(i) = self
            .regions
            .iter()
            .position(|r| r.anonymous && r.contains(addr, n, 0))
        else {
            return EINVAL;
        };
        let new_flags = match prot {
            Some(p) => match Self::data_permissions(p) {
                Some(flags) => Some(flags),
                None => return EINVAL,
            },
            None => None,
        };
        let end = addr + n as u64;
        let old = &self.regions[i];
        let parts = usize::from(addr > old.start)
            + usize::from(end < old.end)
            + usize::from(new_flags.is_some());
        if self.regions.len() - 1 + parts > 2048 {
            return (-12i64) as u64;
        }
        if old.start == addr && old.end == end {
            if let Some(flags) = new_flags {
                self.regions[i].flags = flags;
            } else {
                self.mapped -= n;
                self.regions.remove(i);
            }
            return 0;
        }
        let old = self.regions.remove(i);
        let slice = |start: u64, end: u64, flags: u32| Region {
            start,
            end,
            flags,
            anonymous: true,
            data: old.data[(start - old.start) as usize..(end - old.start) as usize].to_vec(),
        };
        if addr > old.start {
            self.regions.push(slice(old.start, addr, old.flags));
        }
        if let Some(flags) = new_flags {
            self.regions.push(slice(addr, end, flags));
        } else {
            self.mapped -= n;
        }
        if end < old.end {
            self.regions.push(slice(end, old.end, old.flags));
        }
        0
    }

    #[cfg(test)]
    pub(super) fn for_test(start: u64, len: usize) -> Self {
        let mut mem = Self::default();
        mem.map(start, len, R | W).unwrap();
        mem
    }

    #[inline]
    fn locate(&self, addr: u64, n: usize, flags: u32) -> Result<(usize, usize), String> {
        // A cached index is only a hint. Check permissions and the
        // entire access on every hit, even after a change of access width.
        if flags != X {
            let i = self.last_data.get();
            if let Some(r) = self.regions.get(i) {
                if r.contains(addr, n, flags) {
                    return Ok((i, (addr - r.start) as usize));
                }
            }
        }
        self.search(addr, n, flags)
    }

    #[inline(never)]
    fn search(&self, addr: u64, n: usize, flags: u32) -> Result<(usize, usize), String> {
        for (i, r) in self.regions.iter().enumerate() {
            if r.contains(addr, n, flags) {
                if flags != X {
                    self.last_data.set(i);
                }
                return Ok((i, (addr - r.start) as usize));
            }
        }
        Err(format!(
            "unmapped or disallowed access at {addr:#x} ({n} bytes)"
        ))
    }

    pub(super) fn text(&self) -> impl Iterator<Item = (u64, &[u8])> {
        self.regions
            .iter()
            .filter(|r| r.flags & X != 0)
            .map(|r| (r.start, r.data.as_slice()))
    }

    pub(super) fn fetch(&self, pc: u64, max: usize) -> Result<&[u8], String> {
        let (i, offset) = self.locate(pc, 1, X)?;
        let tail = &self.regions[i].data[offset..];
        Ok(&tail[..max.min(tail.len())])
    }

    #[inline]
    pub(super) fn read(&self, addr: u64, n: usize) -> Result<&[u8], String> {
        let (i, offset) = self.locate(addr, n, R)?;
        Ok(&self.regions[i].data[offset..offset + n])
    }

    // Native loops may only write back the very byte they read. Check the
    // whole span before running. Read-only kernels receive the same ABI, but
    // their verified code has no store to the byte slice.
    pub(super) fn loop_bytes(
        &mut self,
        addr: u64,
        n: usize,
        writes: bool,
        table: Option<u64>,
    ) -> Option<(&mut [u8], &[u8])> {
        let (i, offset) = self.locate(addr, n, if writes { R | W } else { R }).ok()?;
        let Some(base) = table else {
            return Some((&mut self.regions[i].data[offset..offset + n], &[]));
        };
        if writes || base & 7 != 0 {
            return None;
        }
        let (j, pos) = self.locate(base, 2048, R).ok()?;
        // Separate regions only. Refuse aliasing even for read-only kernels.
        let [src, lookup] = self.regions.get_disjoint_mut([i, j]).ok()?;
        let table = &lookup.data[pos..pos + 2048];
        if table.as_ptr() as usize & 7 != 0 {
            return None;
        }
        Some((&mut src.data[offset..offset + n], table))
    }

    #[inline]
    pub(super) fn writable(&mut self, addr: u64, n: usize) -> Result<&mut [u8], String> {
        let (i, offset) = self.locate(addr, n, W)?;
        Ok(&mut self.regions[i].data[offset..offset + n])
    }

    #[inline]
    pub(super) fn load(&self, addr: u64, size: usize) -> Result<u64, String> {
        let b = self.read(addr, size)?;
        Ok(match size {
            1 => u64::from(b[0]),
            2 => u16::from_le_bytes(b.try_into().unwrap()) as u64,
            4 => u32::from_le_bytes(b.try_into().unwrap()) as u64,
            8 => u64::from_le_bytes(b.try_into().unwrap()),
            _ => return Err("unsupported load width".into()),
        })
    }

    #[inline]
    pub(super) fn store(&mut self, addr: u64, size: usize, value: u64) -> Result<(), String> {
        if !matches!(size, 1 | 2 | 4 | 8) {
            return Err("unsupported store width".into());
        }
        self.writable(addr, size)?
            .copy_from_slice(&value.to_le_bytes()[..size]);
        Ok(())
    }

    fn stack(&mut self, args: &[OsString], entry: u64) -> Result<u64, String> {
        // Leave at least half the stack for the program. No host environment.
        let base = STACK_TOP - STACK_SIZE as u64;
        self.map(base, STACK_SIZE, R | W)?;
        let mut top = STACK_TOP;
        if args.len() > 4096 {
            return Err("too many arguments".into());
        }
        let mut words = vec![args.len() as u64];
        for arg in args {
            let raw = arg.as_encoded_bytes();
            if raw.contains(&0) || raw.len() >= STACK_SIZE / 2 {
                return Err("invalid guest argument".into());
            }
            top -= raw.len() as u64 + 1;
            if top < base + (STACK_SIZE / 2) as u64 {
                return Err("guest arguments too large".into());
            }
            self.writable(top, raw.len())?.copy_from_slice(raw);
            words.push(top);
        }
        // argv terminator, empty envp, AT_PAGESZ, AT_ENTRY, AT_NULL
        words.extend([0, 0, 6, 4096, 9, entry, 0, 0]);
        let sp = (top - 8 * words.len() as u64) & !15;
        if sp < base + (STACK_SIZE / 2) as u64 {
            return Err("guest arguments too large".into());
        }
        for (i, v) in words.into_iter().enumerate() {
            self.store(sp + 8 * i as u64, 8, v)?;
        }
        Ok(sp)
    }
}

// Only called on checked 64-byte ELF headers and 56-byte program headers.
fn u16at(p: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(p[i..i + 2].try_into().unwrap())
}
fn u32at(p: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(p[i..i + 4].try_into().unwrap())
}
fn u64at(p: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(p[i..i + 8].try_into().unwrap())
}

fn read_at(
    file: &mut (impl Read + Seek),
    offset: u64,
    dest: &mut [u8],
    what: &str,
) -> Result<(), String> {
    file.seek(SeekFrom::Start(offset))
        .and_then(|_| file.read_exact(dest))
        .map_err(|e| match e.kind() {
            io::ErrorKind::UnexpectedEof => format!("truncated {what}"),
            _ => format!("reading {what}: {e}"),
        })
}

// Keep only the ELF header table in scratch memory. Load segment bytes
// directly into their final regions and ignore sections outside PT_LOAD.
pub(super) fn load(
    mut file: impl Read + Seek,
    args: &[OsString],
) -> Result<(Isa, Cpu, Memory), String> {
    let file_len = file.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    if file_len > FILE_LIMIT as u64 {
        return Err("ELF file exceeds 16 MiB".into());
    }
    let mut header = [0; 64];
    read_at(&mut file, 0, &mut header, "ELF header")?;
    let h = &header;
    if &h[..7] != b"\x7fELF\x02\x01\x01"
        || !matches!(h[7], 0 | 3)
        || u32at(h, 20) != 1
        || u16at(h, 52) != 64
    {
        return Err("expected a little-endian Linux ELF64 file".into());
    }
    if u16at(h, 16) != 2 {
        return Err("only static ET_EXEC is supported (no PIE or shared objects)".into());
    }
    let isa = match u16at(h, 18) {
        62 => Isa::X64,
        183 => Isa::Arm64,
        _ => return Err("unsupported ELF architecture".into()),
    };
    let entry = u64at(h, 24);
    let phoff = u64at(h, 32);
    let count = usize::from(u16at(h, 56));
    if u16at(h, 54) != 56 || !(1..=64).contains(&count) || phoff < 64 {
        return Err("invalid program header table".into());
    }
    let table_size = count * 56;
    if phoff > file_len || table_size as u64 > file_len - phoff {
        return Err("truncated program header table".into());
    }
    let mut headers = vec![0; table_size];
    read_at(&mut file, phoff, &mut headers, "program header table")?;
    let mut mem = Memory::default();
    for p in headers.as_chunks::<56>().0 {
        let flags = u32at(p, 4);
        match u32at(p, 0) {
            1 => {}
            2 | 3 => return Err("dynamic linking and ELF interpreters are unsupported".into()),
            7 => return Err("TLS is unsupported".into()),
            0x6474_e551 if flags & X != 0 => {
                return Err("executable guest stack is unsupported".into())
            }
            _ => continue,
        }
        let offset = u64at(p, 8);
        let start = u64at(p, 16);
        let filesz = u64at(p, 32);
        let memsz = u64at(p, 40);
        let align = u64at(p, 48);
        if filesz > memsz
            || offset > file_len
            || filesz > file_len - offset
            || memsz > IMAGE_LIMIT as u64
        {
            return Err("invalid PT_LOAD size or file range".into());
        }
        if align > 1 && (!align.is_power_of_two() || offset % align != start % align) {
            return Err("invalid PT_LOAD alignment".into());
        }
        if memsz == 0 {
            continue;
        }
        let region = mem.map(start, memsz as usize, flags)?;
        if filesz != 0 {
            read_at(
                &mut file,
                offset,
                &mut region[..filesz as usize],
                "PT_LOAD segment",
            )?;
        }
    }
    if isa == Isa::Arm64 && entry & 3 != 0 {
        return Err("misaligned arm64 ELF entry".into());
    }
    mem.fetch(entry, 1)
        .map_err(|_| "ELF entry is not executable")?;
    let mut cpu = Cpu {
        pc: entry,
        ..Cpu::default()
    };
    let sp = mem.stack(args, entry)?;
    if isa == Isa::X64 {
        cpu.regs[4] = sp;
        cpu.flags = 0x202;
    } else {
        cpu.regs[31] = sp;
    }
    Ok((isa, cpu, mem))
}
