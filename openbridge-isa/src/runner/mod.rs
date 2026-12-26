// SPDX-License-Identifier: Apache-2.0
//! User-mode ELF execution. Decode straight-line guest basic blocks once, then
//! interpret their typed operations. No native code, host syscalls or host
//! addresses are taken from the guest.
#![forbid(unsafe_code)]
mod arm64;
mod elf;
mod x64;

#[cfg(test)]
mod tests;

use elf::Memory;
use openbridge_isa::Isa;
use std::{
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
};

const DEFAULT_STEPS: u64 = 250_000_000;
const MAX_BLOCK: usize = 24;
const SLOTS: usize = 256;
pub(super) const USAGE: &str =
    "usage: openbridge-isa run [--stats] [--max-steps N] [--] FILE [ARG...]";

#[derive(Default)]
struct Cpu {
    regs: [u64; 32],
    pc: u64,
    flags: u64,
}

#[derive(Default)]
struct Stats {
    steps: u64,
    hits: u64,
    misses: u64,
    syscalls: u64,
}

struct Io<'a> {
    input: &'a mut dyn Read,
    output: &'a mut dyn Write,
    error: &'a mut dyn Write,
}

fn linux_io(result: io::Result<usize>) -> u64 {
    match result {
        Ok(n) => n as u64,
        Err(e) => {
            (match e.kind() {
                io::ErrorKind::Interrupted => -4i64,
                io::ErrorKind::WouldBlock => -11i64,
                io::ErrorKind::BrokenPipe => -32i64,
                _ => -5i64,
            }) as u64
        }
    }
}

impl Io<'_> {
    // Standard streams only. Never forward a syscall number or guest file
    // descriptor to the host kernel.
    fn syscall(
        &mut self,
        isa: Isa,
        cpu: &mut Cpu,
        memory: &mut Memory,
    ) -> Result<Option<u8>, String> {
        let r = &mut cpu.regs;
        let (nr, fd, ptr, count) = match isa {
            Isa::X64 => {
                r[1] = cpu.pc; // SYSCALL clobbers RCX and R11.
                r[11] = cpu.flags;
                (r[0], r[7], r[6], r[2])
            }
            Isa::Arm64 => (r[8], r[0], r[1], r[2]),
        };
        // A partial transfer is valid for read/write. Limit the length of
        // each operation independently of the guest's 64-bit argument.
        let n = count.min(64 * 1024) as usize;
        r[0] = match (isa, nr) {
            (Isa::X64, 60 | 231) | (Isa::Arm64, 93 | 94) => return Ok(Some(fd as u8)),
            (Isa::X64, 0) | (Isa::Arm64, 63) => {
                if fd != 0 {
                    (-9i64) as u64
                } else if n == 0 {
                    0
                } else if let Ok(dest) = memory.writable(ptr, n) {
                    linux_io(self.input.read(dest))
                } else {
                    (-14i64) as u64
                }
            }
            (Isa::X64, 1) | (Isa::Arm64, 64) => {
                if !matches!(fd, 1 | 2) {
                    (-9i64) as u64
                } else if n == 0 {
                    0
                } else if let Ok(data) = memory.read(ptr, n) {
                    let stream = if fd == 1 {
                        &mut self.output
                    } else {
                        &mut self.error
                    };
                    linux_io(
                        stream
                            .write(data)
                            .and_then(|len| stream.flush().map(|_| len)),
                    )
                } else {
                    (-14i64) as u64
                }
            }
            _ => return Err(format!("unsupported {isa:?} Linux syscall {nr}")),
        };
        Ok(None)
    }
}

trait Instruction: Copy {
    const ISA: Isa;
    const WIDTH: usize;
    fn decode(pc: u64, bytes: &[u8]) -> Result<(Self, usize), String>;
    fn terminal(&self) -> bool;
    fn optimize(_steps: &mut [(Self, u64)]) {}
    fn step(&self, cpu: &mut Cpu, memory: &mut Memory) -> Result<bool, String>;
}

macro_rules! decoder {
    ($module:ident, $isa:ident, $width:literal $(, $opt:path)?) => {
        impl Instruction for $module::Inst {
            const ISA: Isa = Isa::$isa;
            const WIDTH: usize = $width;
            fn decode(pc: u64, bytes: &[u8]) -> Result<(Self, usize), String> {
                $module::decode(pc, bytes)
            }
            $(fn optimize(steps: &mut [(Self, u64)]) {
                $opt(steps);
            })?
            fn terminal(&self) -> bool {
                self.ends_block()
            }
            fn step(&self, cpu: &mut Cpu, memory: &mut Memory) -> Result<bool, String> {
                self.execute(cpu, memory)
            }
        }
    };
}
decoder!(x64, X64, 15, x64::Inst::optimize);
decoder!(arm64, Arm64, 4);

struct Block<I> {
    start: u64,
    // Save the fall-through PC with each instruction. It is also the base
    // for RIP-relative operands and the return address for calls.
    steps: Vec<(I, u64)>,
}

impl<I: Instruction> Block<I> {
    fn fill(&mut self, start: u64, memory: &Memory) -> Result<(), String> {
        self.steps.clear();
        self.start = start;
        let mut pc = start;
        for _ in 0..MAX_BLOCK {
            // Defer an error after a valid prefix until execution actually
            // reaches it. An earlier instruction may itself fault or exit.
            let result = memory.fetch(pc, I::WIDTH).and_then(|b| I::decode(pc, b));
            let (op, size) = match result {
                Ok(pair) => pair,
                Err(_) if !self.steps.is_empty() => break,
                Err(e) => return Err(format!("at {pc:#x}: {e}")),
            };
            if size == 0 || size > I::WIDTH {
                return Err(format!("invalid instruction length at {pc:#x}"));
            }
            // Keep short blocks small. Reuse the slot across evictions,
            // capping the last doubling at the maximum block size.
            let len = self.steps.len();
            if len == self.steps.capacity() && len > MAX_BLOCK / 2 {
                self.steps.reserve_exact(MAX_BLOCK - len);
            }
            pc += size as u64;
            self.steps.push((op, pc));
            if op.terminal() {
                break;
            }
        }
        I::optimize(&mut self.steps);
        Ok(())
    }
}

// Executable pages are immutable. Cache keys need only the PC because each
// process gets its own cache and the instruction set cannot change at runtime.
fn execute<I: Instruction>(
    mut cpu: Cpu,
    mem: &mut Memory,
    io: &mut Io<'_>,
    limit: u64,
    stats: &mut Stats,
) -> Result<u8, String> {
    let mut cache: Vec<Block<I>> = (0..SLOTS)
        .map(|_| Block {
            start: 0,
            steps: Vec::new(),
        })
        .collect();
    loop {
        let pc = cpu.pc;
        if I::ISA == Isa::Arm64 && pc & 3 != 0 {
            return Err(format!("misaligned arm64 PC {pc:#x}"));
        }
        if stats.steps >= limit {
            return Err(format!("instruction limit {limit} reached at {pc:#x}"));
        }
        let index = (pc.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - SLOTS.ilog2())) as usize;
        let block = &mut cache[index];
        if block.start != pc || block.steps.is_empty() {
            stats.misses += 1;
            block.fill(pc, mem)?;
        } else {
            stats.hits += 1;
        }
        // A block ends at its first branch or syscall. Charge the valid
        // prefix once, even when the budget expires mid-block.
        let count = (limit - stats.steps).min(block.steps.len() as u64);
        stats.steps += count;
        let mut ops = block.steps[..count as usize].iter();
        while let Some((op, next)) = ops.next() {
            let at = cpu.pc;
            cpu.pc = *next;
            match op.step(&mut cpu, mem) {
                Ok(false) => debug_assert!(ops.len() == 0 || cpu.pc == *next),
                Ok(true) => {
                    debug_assert_eq!(ops.len(), 0);
                    stats.syscalls += 1;
                    if let Some(code) = io
                        .syscall(I::ISA, &mut cpu, mem)
                        .map_err(|e| format!("at {at:#x}: {e}"))?
                    {
                        return Ok(code);
                    }
                }
                Err(e) => {
                    stats.steps -= ops.len() as u64;
                    return Err(format!("at {at:#x}: {e}"));
                }
            }
        }
    }
}

fn run_image(
    (isa, cpu, mut mem): (Isa, Cpu, Memory),
    io: &mut Io<'_>,
    limit: u64,
    trace: bool,
) -> Result<u8, String> {
    let mut s = Stats::default();
    let result = match isa {
        Isa::X64 => execute::<x64::Inst>(cpu, &mut mem, io, limit, &mut s),
        Isa::Arm64 => execute::<arm64::Inst>(cpu, &mut mem, io, limit, &mut s),
    };
    if trace {
        let _ = writeln!(
            io.error,
            "openbridge-isa guest={isa:?} instructions={} cache_hits={} decoded_blocks={} syscalls={} mapped_bytes={}",
            s.steps, s.hits, s.misses, s.syscalls, mem.mapped
        );
    }
    result
}

pub(super) fn run(args: impl Iterator<Item = OsString>) -> Result<u8, String> {
    let mut trace = false;
    let mut limit = DEFAULT_STEPS;
    let mut args = args.peekable();
    while let Some(arg) = args.peek() {
        match arg.to_str() {
            Some("--stats") => {
                trace = true;
                args.next();
            }
            Some("--max-steps") => {
                args.next();
                limit = args
                    .next()
                    .and_then(|s| s.to_str()?.parse().ok())
                    .filter(|&n| n > 0)
                    .ok_or(USAGE)?;
            }
            Some("--") => {
                args.next();
                break;
            }
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return Ok(0);
            }
            Some(s) if s.starts_with('-') => return Err(USAGE.into()),
            _ => break,
        }
    }
    let args: Vec<_> = args.collect();
    let path = args.first().ok_or(USAGE)?;
    let handle = File::open(path).map_err(|e| format!("{}: {e}", path.to_string_lossy()))?;
    let image = if handle.metadata().map_err(|e| e.to_string())?.is_file() {
        elf::load(handle, &args)?
    } else {
        // Preserve support for non-seekable input such as named pipes.
        let mut data = Vec::new();
        handle
            .take(elf::FILE_LIMIT as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        elf::load(io::Cursor::new(data), &args)?
    };
    let mut streams = Io {
        input: &mut io::stdin().lock(),
        output: &mut io::stdout().lock(),
        error: &mut io::stderr().lock(),
    };
    run_image(image, &mut streams, limit, trace)
}
