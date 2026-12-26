// SPDX-License-Identifier: Apache-2.0
//! Bounded Linux user ABI. All addresses, descriptor state and allocations
//! belong to this guest. No numbers or pointers are passed to the host OS.
use super::{Cpu, Io, Isa, Memory};
use std::io;

const EBADF: u64 = (-9i64) as u64;
const EFAULT: u64 = (-14i64) as u64;
const EINVAL: u64 = (-22i64) as u64;
const MAX_IO: usize = 65536;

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
    // Snapshot all iovecs before touching a destination that could alias
    // the array. One bounded host read/write preserves pipe short reads.
    fn vector(&mut self, mem: &mut Memory, fd: u64, ptr: u64, count: u64) -> u64 {
        if count > 1024 {
            return EINVAL;
        }
        if count == 0 {
            return 0;
        }
        let Ok(entries) = mem.read(ptr, count as usize * 16) else {
            return EFAULT;
        };
        let mut spans = Vec::with_capacity(count as usize);
        let mut total = 0usize;
        for item in entries.as_chunks::<16>().0 {
            let base = u64::from_le_bytes(item[..8].try_into().unwrap());
            let len = u64::from_le_bytes(item[8..].try_into().unwrap());
            if len > i64::MAX as u64 {
                return EINVAL;
            }
            let n = len.min((MAX_IO - total) as u64) as usize;
            if n == 0 {
                continue;
            }
            spans.push((base, n));
            total += n;
        }
        if total == 0 {
            return 0;
        }
        let mut buf = Vec::with_capacity(total);
        if fd == 0 {
            for &(base, n) in &spans {
                if mem.writable(base, n).is_err() {
                    return EFAULT;
                }
            }
            buf.resize(total, 0);
            let done = match self.input.read(&mut buf) {
                Ok(n) => n,
                Err(e) => return linux_io(Err(e)),
            };
            let mut pos = 0;
            for (base, n) in spans {
                if pos == done {
                    break;
                }
                let n = n.min(done - pos);
                let Ok(dst) = mem.writable(base, n) else {
                    return EFAULT;
                };
                dst.copy_from_slice(&buf[pos..pos + n]);
                pos += n;
            }
            done as u64
        } else {
            for (base, n) in spans {
                let Ok(src) = mem.read(base, n) else {
                    return EFAULT;
                };
                buf.extend_from_slice(src);
            }
            let stream = if fd == 1 {
                &mut self.output
            } else {
                &mut self.error
            };
            linux_io(
                stream
                    .write(&buf)
                    .and_then(|len| stream.flush().map(|_| len)),
            )
        }
    }

    // Standard streams only. Never forward a syscall number or guest file
    // descriptor to the host kernel.
    pub(super) fn syscall(
        &mut self,
        isa: Isa,
        cpu: &mut Cpu,
        memory: &mut Memory,
    ) -> Result<Option<u8>, String> {
        cpu.exclusive = None;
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
        let n = count.min(MAX_IO as u64) as usize;
        let bad_fd = fd > 2 || cpu.closed & (1 << fd) != 0;
        r[0] = match (isa, nr) {
            (Isa::X64, 60 | 231) | (Isa::Arm64, 93 | 94) => return Ok(Some(fd as u8)),
            // Single-threaded guest state, never the host TLS register or TID.
            (Isa::X64, 158) => match fd {
                0x1002 if ptr < 1 << 47 => {
                    cpu.tp = ptr;
                    0
                }
                0x1003 => {
                    if memory.store(ptr, 8, cpu.tp).is_ok() {
                        0
                    } else {
                        (-14i64) as u64
                    }
                }
                _ => (-22i64) as u64,
            },
            (Isa::X64, 218 | 186) | (Isa::Arm64, 96 | 178) => 1,
            // The three standard streams behave like pipes.
            (Isa::X64, 16) | (Isa::Arm64, 29) => {
                if bad_fd {
                    EBADF
                } else {
                    (-25i64) as u64
                }
            }
            (Isa::X64, 8) | (Isa::Arm64, 62) => {
                if bad_fd {
                    EBADF
                } else {
                    (-29i64) as u64
                }
            }
            (Isa::X64, 3) | (Isa::Arm64, 57) => {
                if bad_fd {
                    EBADF
                } else {
                    cpu.closed |= 1 << fd;
                    0
                }
            }
            (Isa::X64, 19) | (Isa::Arm64, 65) => {
                if bad_fd || fd != 0 {
                    EBADF
                } else {
                    self.vector(memory, fd, ptr, count)
                }
            }
            (Isa::X64, 20) | (Isa::Arm64, 66) => {
                if bad_fd || fd == 0 {
                    EBADF
                } else {
                    self.vector(memory, fd, ptr, count)
                }
            }
            (Isa::X64, 12) | (Isa::Arm64, 214) => memory.fixed_break(),
            (Isa::X64, 9) | (Isa::Arm64, 222) => {
                let (flags, offset) = match isa {
                    Isa::X64 => (r[10], r[9]),
                    Isa::Arm64 => (r[3], r[5]),
                };
                if flags != 0x22 || offset != 0 {
                    EINVAL
                } else {
                    memory.anonymous(ptr, count)
                }
            }
            (Isa::X64, 10) | (Isa::Arm64, 226) => memory.change_mapping(fd, ptr, Some(count)),
            (Isa::X64, 11) | (Isa::Arm64, 215) => memory.change_mapping(fd, ptr, None),
            // Refuse in-place resizing so musl can allocate and copy.
            (Isa::X64, 25) | (Isa::Arm64, 216) => (-12i64) as u64,
            // madvise is optional for the allocator, with no host side effect.
            (Isa::X64, 28) | (Isa::Arm64, 233) => (-38i64) as u64,
            (Isa::X64, 0) | (Isa::Arm64, 63) => {
                if bad_fd || fd != 0 {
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
                if bad_fd || !matches!(fd, 1 | 2) {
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
