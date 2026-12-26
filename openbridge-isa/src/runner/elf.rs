// SPDX-License-Identifier: Apache-2.0
//! Minimal static Linux process image. Addresses are offsets into owned regions,
//! never host pointers. No executable mappings or external loader are needed.
use super::{Cpu, Isa};
use std::ffi::OsString;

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
    data: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Memory {
    regions: Vec<Region>,
    pub(super) mapped: usize,
}

impl Memory {
    fn map(&mut self, start: u64, len: usize, flags: u32, data: &[u8]) -> Result<(), String> {
        let end = start
            .checked_add(len as u64)
            .ok_or("segment address overflow")?;
        if len == 0
            || len > IMAGE_LIMIT - self.mapped
            || data.len() > len
            || start < 4096
            || end > STACK_TOP
        {
            return Err("invalid guest region or image exceeds 64 MiB".into());
        }
        if self.regions.iter().any(|s| start < s.end && s.start < end) {
            return Err("overlapping guest regions".into());
        }
        if flags & (W | X) == (W | X) {
            return Err("writable executable segment is unsupported".into());
        }
        let mut bytes = vec![0; len];
        bytes[..data.len()].copy_from_slice(data);
        self.regions.push(Region {
            start,
            end,
            flags,
            data: bytes,
        });
        self.mapped += len;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn for_test(start: u64, len: usize) -> Self {
        let mut mem = Self::default();
        mem.map(start, len, R | W, &[]).unwrap();
        mem
    }

    #[inline]
    fn locate(&self, addr: u64, n: usize, flags: u32) -> Result<(usize, usize), String> {
        for (i, r) in self.regions.iter().enumerate() {
            if addr >= r.start
                && addr < r.end
                && n as u64 <= r.end - addr
                && r.flags & flags == flags
            {
                return Ok((i, (addr - r.start) as usize));
            }
        }
        Err(format!(
            "unmapped or disallowed access at {addr:#x} ({n} bytes)"
        ))
    }

    pub(super) fn fetch(&self, pc: u64, max: usize) -> Result<&[u8], String> {
        let (i, offset) = self.locate(pc, 1, X)?;
        let tail = &self.regions[i].data[offset..];
        Ok(&tail[..max.min(tail.len())])
    }

    pub(super) fn read(&self, addr: u64, n: usize) -> Result<&[u8], String> {
        let (i, offset) = self.locate(addr, n, R)?;
        Ok(&self.regions[i].data[offset..offset + n])
    }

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
        self.map(base, STACK_SIZE, R | W, &[])?;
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

pub(super) fn load(file: &[u8], args: &[OsString]) -> Result<(Isa, Cpu, Memory), String> {
    if file.len() > FILE_LIMIT {
        return Err("ELF file exceeds 16 MiB".into());
    }
    let h = file.get(..64).ok_or("truncated ELF header")?;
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
    let phoff = usize::try_from(u64at(h, 32)).map_err(|_| "invalid program header offset")?;
    let count = usize::from(u16at(h, 56));
    if u16at(h, 54) != 56 || !(1..=64).contains(&count) || phoff < 64 {
        return Err("invalid program header table".into());
    }
    let headers = file
        .get(phoff..)
        .and_then(|b| b.get(..count * 56))
        .ok_or("truncated program header table")?;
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
            || offset > file.len() as u64
            || filesz > file.len() as u64 - offset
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
        mem.map(
            start,
            memsz as usize,
            flags,
            &file[offset as usize..(offset + filesz) as usize],
        )?;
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
