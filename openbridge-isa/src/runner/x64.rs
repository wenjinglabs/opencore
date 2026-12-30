// SPDX-License-Identifier: Apache-2.0
//! Integer operations and selected SSE2 operations for
//! the Linux x86-64 runner. Decoded operands retain guest register numbers
//! and displacements, never pointers into a memory mapping.
use super::{Cpu, Memory};
mod lift;

const RSP: usize = 4;
// Preserve the SIB no-index encoding. REX.X extends it to register R12.
const NO_INDEX: u8 = 4;
const CF: u64 = 1;
const PF: u64 = 1 << 2;
const AF: u64 = 1 << 4;
const ZF: u64 = 1 << 6;
const SF: u64 = 1 << 7;
const OF: u64 = 1 << 11;
const STATUS: u64 = CF | PF | AF | ZF | SF | OF;

#[derive(Clone, Copy, Debug)]
enum Base {
    Reg(u8),
    Rip,
    Zero,
}

#[derive(Clone, Copy, Debug)]
struct Address {
    base: Base,
    index: u8,
    shift: u8,
    disp: i32,
}

impl Address {
    fn resolve(self, cpu: &Cpu) -> u64 {
        let base = match self.base {
            Base::Reg(r) => cpu.regs[r as usize],
            Base::Rip => cpu.pc, // already advanced past any immediate
            Base::Zero => 0,
        };
        let index = if self.index == NO_INDEX {
            0
        } else {
            cpu.regs[self.index as usize] << self.shift
        };
        base.wrapping_add(index)
            .wrapping_add_signed(self.disp as i64)
    }
}

#[derive(Clone, Copy, Debug)]
enum Arg {
    Reg(u8),
    High(u8), // AH..BH, only without a REX prefix
    Mem(Address),
    // Only MOV can have an immediate wider than 32 bits. Keep that literal
    // in its own opcode so both operands here stay compact.
    Imm(i32),
}

fn mask(size: u8) -> u64 {
    u64::MAX >> (64 - 8 * size)
}

fn signed(value: u64, size: u8) -> i64 {
    let n = 64 - 8 * size;
    ((value << n) as i64) >> n
}

fn write_reg(cpu: &mut Cpu, r: u8, size: u8, value: u64) {
    // A 32-bit destination clears the upper half of its register.
    let slot = &mut cpu.regs[r as usize];
    let value = value & mask(size);
    *slot = if size >= 4 {
        value
    } else {
        (*slot & !mask(size)) | value
    };
}

impl Arg {
    fn read(self, cpu: &Cpu, mem: &Memory, size: u8) -> Result<u64, String> {
        let value = match self {
            Self::Reg(r) => cpu.regs[r as usize],
            Self::High(r) => cpu.regs[r as usize] >> 8,
            Self::Imm(v) => v as u64,
            Self::Mem(addr) => return mem.load(addr.resolve(cpu), size as usize),
        };
        Ok(value & mask(size))
    }

    fn write(self, cpu: &mut Cpu, mem: &mut Memory, size: u8, value: u64) -> Result<(), String> {
        match self {
            Self::Reg(r) => write_reg(cpu, r, size, value),
            Self::High(r) => {
                let slot = &mut cpu.regs[r as usize];
                *slot = (*slot & !0xff00) | ((value & 0xff) << 8);
            }
            Self::Mem(addr) => mem.store(addr.resolve(cpu), size as usize, value)?,
            Self::Imm(_) => unreachable!("immediate destination"),
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
enum Alu {
    Add,
    Adc,
    Sbb,
    Or,
    And,
    Sub,
    Xor,
    Cmp,
    Test,
    Inc,
    Dec,
}

impl Alu {
    // The register, accumulator and immediate groups use the same numbering.
    fn group(n: u8) -> Option<Self> {
        Some(match n {
            0 => Self::Add,
            1 => Self::Or,
            2 => Self::Adc,
            3 => Self::Sbb,
            4 => Self::And,
            5 => Self::Sub,
            6 => Self::Xor,
            7 => Self::Cmp,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum ShiftKind {
    Left,
    Right,
    SignedRight,
    DoubleLeft(u8),
    DoubleRight(u8),
}

#[derive(Clone, Copy, Debug)]
enum VectorOp {
    Load,
    Store,
    LoadAligned,
    StoreAligned,
    Shuffle(u8),
    EqualBytes,
    UnpackLowDwords,
    UnpackHighDoubles,
    FpPacked(FpOp),
    Xor,
    And,
}

#[derive(Clone, Copy, Debug)]
enum FpOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl FpOp {
    fn decode(code: u8) -> Option<Self> {
        Some(match code {
            0x58 => Self::Add,
            0x5c => Self::Sub,
            0x59 => Self::Mul,
            0x5e => Self::Div,
            _ => return None,
        })
    }

    fn apply(self, a: f64, b: f64) -> f64 {
        // Guest default nearest-even, exceptions masked. FP status flags
        // and NaN payload propagation are not modeled.
        match self {
            Self::Add => a + b,
            Self::Sub => a - b,
            Self::Mul => a * b,
            Self::Div => a / b,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Mov(u8, Arg, Arg),
    MovAbs(u8, u64),
    Movzx(u8, Arg, u8, Arg),
    Movsx(u8, u8, u8, Arg),
    Unary(u8, Arg, bool), // NEG or NOT
    Imul(u8, u8, Arg, Arg),
    Indirect(Arg, bool),   // CALL or JMP
    Repeat(u8, bool, u64), // REP MOVS or STOS
    Cmov(u8, u8, u8, Arg),
    Lea(u8, u8, Address),
    Binary(u8, Alu, Arg, Arg),
    Mul(u8, Arg),
    Div {
        size: u8,
        src: Arg,
        signed: bool,
    },
    Bswap(u8, u8),
    ExtendDividend(u8), // CWD / CDQ / CQO
    Rol(u8, Arg, Option<u8>),
    Shift(u8, ShiftKind, Arg, Option<u8>),
    ThreadLoad(u8, i32),
    BitTest(u8, Arg, Source),
    BitSetReg(u8, u8, u8),
    BitResetRegImm(u8, u8, u8),
    Tzcnt(u8, u8, Arg),
    BitScan {
        size: u8,
        dst: u8,
        src: Arg,
        reverse: bool,
    },
    Xmm(VectorOp, u8, Arg),
    ByteMask(u8, u8), // PMOVMSKB r32, xmm
    Movsd(u8, Arg, bool),
    MovLowPacked(u8, Address, bool),
    XmmGpr(u8, u8, Arg, bool),
    FpScalar(FpOp, u8, Arg),
    FpCompare(u8, Arg),
    IntToDouble(u8, u8, Arg),
    DoubleToInt(u8, u8, Arg),
    Movq(u8, Arg, bool), // XMM low qword load or store
    CmpXchg(u8, Address, u8),
    Xchg(u8, Address, u8, bool), // XCHG or XADD
    Set(u8, Arg),
    Push(Arg),
    Pop(Arg),
    Call(u64),
    Ret,
    Jump(u64),
    Branch(u8, u64),
    Syscall,
    Nop,
    // Block-local specializations for common register operands.
    NoFlags(u8, Alu, u8, Source),
    Compare(u8, u8, Source, u64),
    SetReg(u8, u8),
    Copy(u8, u8, u8, u8),
    Load(u8, u8, u8, Address),
    Store(u8, Address, u8),
}

#[derive(Clone, Copy, Debug)]
enum Source {
    Reg(u8),
    Imm(i32),
}

impl Source {
    fn read(self, cpu: &Cpu) -> u64 {
        match self {
            Self::Reg(r) => cpu.regs[r as usize],
            Self::Imm(n) => n as u64,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Inst(Op);

struct Decoder<'a> {
    pc: u64,
    bytes: &'a [u8],
    pos: usize,
    rex: u8,
}

impl Decoder<'_> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.bytes.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    fn imm(&mut self, size: u8) -> Option<u64> {
        let n = size as usize;
        let mut buf = [0; 8];
        buf[..n].copy_from_slice(self.bytes.get(self.pos..self.pos + n)?);
        self.pos += n;
        Some(u64::from_le_bytes(buf))
    }

    // A 64-bit ALU or C7 immediate occupies only four bytes. Group 83
    // instead sign-extends its one-byte immediate to the operand width.
    fn narrow_imm(&mut self, size: u8) -> Option<Arg> {
        let n = size.min(4);
        Some(Arg::Imm(signed(self.imm(n)?, n) as i32))
    }

    // Resolve a direct branch once when its block is decoded.
    fn target(&mut self, size: u8) -> Option<u64> {
        let delta = signed(self.imm(size)?, size);
        Some(
            self.pc
                .wrapping_add(self.pos as u64)
                .wrapping_add_signed(delta),
        )
    }

    fn reg(&self, r: u8, size: u8) -> Arg {
        if size == 1 && self.rex == 0 && r >= 4 {
            Arg::High(r - 4)
        } else {
            Arg::Reg(r)
        }
    }

    fn modrm(&mut self, size: u8) -> Option<(u8, Arg)> {
        let m = self.byte()?;
        let mode = m >> 6;
        let reg = ((m >> 3) & 7) | ((self.rex & 4) << 1);
        let ext = (self.rex & 1) << 3;
        let rm = m & 7;
        if mode == 3 {
            return Some((reg, self.reg(rm | ext, size)));
        }
        let mut index = NO_INDEX;
        let mut shift = 0;
        let base = if rm == 4 {
            let sib = self.byte()?;
            shift = sib >> 6;
            index = ((sib >> 3) & 7) | ((self.rex & 2) << 2);
            if mode == 0 && sib & 7 == 5 {
                Base::Zero
            } else {
                Base::Reg((sib & 7) | ext)
            }
        } else if mode == 0 && rm == 5 {
            Base::Rip
        } else {
            Base::Reg(rm | ext)
        };
        let disp = match (mode, base) {
            (0, Base::Reg(_)) => 0,
            (1, _) => self.byte()? as i8 as i32,
            _ => self.imm(4)? as i32,
        };
        Some((
            reg,
            Arg::Mem(Address {
                base,
                index,
                shift,
                disp,
            }),
        ))
    }

    fn instruction(&mut self) -> Option<Op> {
        use Op::*;
        let mut code = self.byte()?;
        // Musl reads the thread pointer through FS:disp32.
        if code == 0x64 {
            self.rex = self.byte()?;
            if !matches!(self.rex, 0x48 | 0x4c) || self.byte()? != 0x8b {
                return None;
            }
            let (
                dst,
                Arg::Mem(Address {
                    base: Base::Zero,
                    index: NO_INDEX,
                    disp,
                    ..
                }),
            ) = self.modrm(8)?
            else {
                return None;
            };
            return Some(ThreadLoad(dst, disp));
        }
        // The only LOCK forms admitted operate on guest memory. There is
        // one guest thread, so execution cannot interleave with another CPU.
        if code == 0xf0 {
            code = self.byte()?;
            if (0x40..=0x4f).contains(&code) {
                self.rex = code;
                code = self.byte()?;
            }
            let size = if self.rex & 8 == 0 { 4 } else { 8 };
            if code == 0x09 {
                let (r, dst @ Arg::Mem(_)) = self.modrm(size)? else {
                    return None;
                };
                return Some(Binary(size, Alu::Or, dst, Arg::Reg(r)));
            }
            if code != 0x0f {
                return None;
            }
            let sub = self.byte()?;
            let (r, Arg::Mem(addr)) = self.modrm(size)? else {
                return None;
            };
            return match sub {
                0xb1 => Some(CmpXchg(size, addr, r)),
                0xc1 => Some(Xchg(size, addr, r, true)),
                _ => None,
            };
        }
        if code == 0xf2 {
            // Mandatory SSE2 scalar-double prefix, not REPNE string ops.
            code = self.byte()?;
            if (0x40..=0x4f).contains(&code) {
                self.rex = code;
                code = self.byte()?;
            }
            if code != 0x0f {
                return None;
            }
            let sub = self.byte()?;
            return match sub {
                0x10 | 0x11 => {
                    let (r, rm) = self.modrm(8)?;
                    Some(Movsd(r, rm, sub == 0x11))
                }
                0x2a | 0x2c => {
                    let (r, rm) = self.modrm(8)?;
                    let size = if self.rex & 8 != 0 { 8 } else { 4 };
                    Some(if sub == 0x2a {
                        IntToDouble(size, r, rm)
                    } else {
                        DoubleToInt(size, r, rm)
                    })
                }
                _ => {
                    let op = FpOp::decode(sub)?;
                    let (r, rm) = self.modrm(8)?;
                    Some(FpScalar(op, r, rm))
                }
            };
        }
        let repeat = code == 0xf3;
        if repeat {
            code = self.byte()?;
        }
        let word = code == 0x66;
        if word {
            code = self.byte()?;
        }
        // Long alignment NOPs may have redundant size and CS prefixes.
        if matches!(code, 0x66 | 0x2e) {
            while code == 0x66 {
                code = self.byte()?;
            }
            if code == 0x2e {
                code = self.byte()?;
            }
            return (code == 0x0f && self.byte()? == 0x1f && self.modrm(4)?.0 & 7 == 0)
                .then_some(Nop);
        }
        if (0x40..=0x4f).contains(&code) {
            self.rex = code;
            code = self.byte()?;
        }
        let wide = if self.rex & 8 != 0 {
            8
        } else if word {
            2
        } else {
            4
        };
        let size = if code & 1 == 0 { 1 } else { wide };
        let embedded = (code & 7) | ((self.rex & 1) << 3);
        if repeat {
            return match code {
                0x0f => match self.byte()? {
                    0xbc => {
                        let (dst, src) = self.modrm(wide)?;
                        Some(Tzcnt(wide, dst, src))
                    }
                    0x7e if !word => {
                        let (r, rm) = self.modrm(8)?;
                        Some(Movq(r, rm, false))
                    }
                    // MOVDQU is the unaligned integer counterpart of MOVUPS.
                    c @ (0x6f | 0x7f) if !word => {
                        let (r, rm) = self.modrm(8)?;
                        let kind = if c == 0x6f {
                            VectorOp::Load
                        } else {
                            VectorOp::Store
                        };
                        Some(Xmm(kind, r, rm))
                    }
                    _ => None,
                },
                0xa4 | 0xa5 | 0xaa | 0xab => Some(Repeat(size, code < 0xaa, self.pc)),
                _ => None,
            };
        }
        Some(match code {
            0x0f => match self.byte()? {
                0x05 if !word => Syscall,
                c @ 0xc8..=0xcf if wide >= 4 => Bswap(wide, (c & 7) | ((self.rex & 1) << 3)),
                c @ (0x10 | 0x11 | 0x28 | 0x29 | 0x54 | 0x57 | 0x6f | 0x7f | 0xef) => {
                    let kind = match c {
                        0x10 => VectorOp::Load,
                        0x11 => VectorOp::Store,
                        0x28 => VectorOp::LoadAligned,
                        0x29 => VectorOp::StoreAligned,
                        0x54 => VectorOp::And,
                        0x57 => VectorOp::Xor,
                        0x6f if word => VectorOp::LoadAligned,
                        0x7f if word => VectorOp::StoreAligned,
                        0xef if word => VectorOp::Xor,
                        _ => return None,
                    };
                    let (r, rm) = self.modrm(8)?;
                    Xmm(kind, r, rm)
                }
                c @ (0x12 | 0x13) => {
                    let (r, Arg::Mem(m)) = self.modrm(8)? else {
                        return None;
                    };
                    MovLowPacked(r, m, c == 0x13)
                }
                0x2e | 0x2f if word => {
                    let (dst, src) = self.modrm(8)?;
                    FpCompare(dst, src)
                }
                c @ (0x6e | 0x7e) if word => {
                    let (r, rm) = self.modrm(8)?;
                    XmmGpr(if self.rex & 8 != 0 { 8 } else { 4 }, r, rm, c == 0x7e)
                }
                c @ (0x62 | 0x15 | 0x58 | 0x5c | 0x59 | 0x5e) if word => {
                    let kind = match c {
                        0x62 => VectorOp::UnpackLowDwords,
                        0x15 => VectorOp::UnpackHighDoubles,
                        _ => VectorOp::FpPacked(FpOp::decode(c)?),
                    };
                    let (r, rm) = self.modrm(8)?;
                    Xmm(kind, r, rm)
                }
                0x74 if word => {
                    let (dst, src) = self.modrm(8)?;
                    Xmm(VectorOp::EqualBytes, dst, src)
                }
                0xd7 if word => {
                    let (dst, Arg::Reg(src)) = self.modrm(8)? else {
                        return None;
                    };
                    ByteMask(dst, src)
                }
                0x70 if word => {
                    let (r, rm) = self.modrm(8)?;
                    Xmm(VectorOp::Shuffle(self.byte()?), r, rm)
                }
                0xd6 if word => {
                    let (r, rm) = self.modrm(8)?;
                    Movq(r, rm, true)
                }
                0x1f if self.modrm(wide)?.0 & 7 == 0 => Nop,
                c @ 0x40..=0x4f => {
                    let (dst, src) = self.modrm(wide)?;
                    Cmov(wide, c & 15, dst, src)
                }
                c @ 0x80..=0x8f if !word => Branch(c & 15, self.target(4)?),
                c @ 0x90..=0x9f => Set(c & 15, self.modrm(1)?.1),
                c @ (0xa4 | 0xa5 | 0xac | 0xad) if wide >= 4 => {
                    let (src, dst) = self.modrm(wide)?;
                    let kind = if c & 8 == 0 {
                        ShiftKind::DoubleLeft(src)
                    } else {
                        ShiftKind::DoubleRight(src)
                    };
                    let count = if c & 1 == 0 { Some(self.byte()?) } else { None };
                    Shift(wide, kind, dst, count)
                }
                c @ (0xbc | 0xbd) => {
                    let (dst, src) = self.modrm(wide)?;
                    BitScan {
                        size: wide,
                        dst,
                        src,
                        reverse: c == 0xbd,
                    }
                }
                0xab => {
                    let (bit, Arg::Reg(dst)) = self.modrm(wide)? else {
                        return None;
                    };
                    BitSetReg(wide, dst, bit)
                }
                0xa3 => {
                    let (bit, Arg::Reg(dst)) = self.modrm(wide)? else {
                        return None;
                    };
                    BitTest(wide, Arg::Reg(dst), Source::Reg(bit))
                }
                0xba => {
                    let (group, dst) = self.modrm(wide)?;
                    let bit = self.byte()?;
                    match group & 7 {
                        4 => BitTest(wide, dst, Source::Imm(bit as i32)),
                        6 => {
                            let Arg::Reg(r) = dst else {
                                return None;
                            };
                            BitResetRegImm(wide, r, bit)
                        }
                        _ => return None,
                    }
                }
                0xaf => {
                    let (dst, src) = self.modrm(wide)?;
                    Imul(wide, dst, Arg::Reg(dst), src)
                }
                c @ (0xbe | 0xbf) => {
                    let from = if c == 0xbe { 1 } else { 2 };
                    let (dst, src) = self.modrm(from)?;
                    Movsx(wide, dst, from, src)
                }
                c @ (0xb6 | 0xb7) => {
                    let from = if c == 0xb6 { 1 } else { 2 };
                    let (r, src) = self.modrm(from)?;
                    Movzx(wide, Arg::Reg(r), from, src)
                }
                _ => return None,
            },
            0x00..=0x3d if code & 7 <= 5 => {
                let op = Alu::group(code >> 3)?;
                if code & 4 != 0 {
                    Binary(size, op, Arg::Reg(0), self.narrow_imm(size)?)
                } else {
                    let (r, rm) = self.modrm(size)?;
                    let reg = self.reg(r, size);
                    let (dst, src) = if code & 2 == 0 { (rm, reg) } else { (reg, rm) };
                    Binary(size, op, dst, src)
                }
            }
            0x50..=0x57 if !word => Push(Arg::Reg(embedded)),
            0x58..=0x5f if !word => Pop(Arg::Reg(embedded)),
            0x63 if wide == 8 => {
                let (dst, src) = self.modrm(4)?;
                Movsx(8, dst, 4, src)
            }
            0x69 | 0x6b => {
                let (dst, src) = self.modrm(wide)?;
                Imul(
                    wide,
                    dst,
                    src,
                    self.narrow_imm(if code == 0x6b { 1 } else { wide })?,
                )
            }
            0x68 if !word => Push(self.narrow_imm(4)?),
            0x6a if !word => Push(self.narrow_imm(1)?),
            0x70..=0x7f => Branch(code & 15, self.target(1)?),
            0x80 | 0x81 | 0x83 => {
                let (group, dst) = self.modrm(size)?;
                let src = self.narrow_imm(if code == 0x83 { 1 } else { size })?;
                Binary(size, Alu::group(group & 7)?, dst, src)
            }
            0x84 | 0x85 => {
                let (r, rm) = self.modrm(size)?;
                Binary(size, Alu::Test, rm, self.reg(r, size))
            }
            0x87 => {
                let (r, Arg::Mem(addr)) = self.modrm(wide)? else {
                    return None;
                };
                Xchg(wide, addr, r, false)
            }
            0x88..=0x8b => {
                let (r, rm) = self.modrm(size)?;
                let reg = self.reg(r, size);
                if code & 2 == 0 {
                    Mov(size, rm, reg)
                } else {
                    Mov(size, reg, rm)
                }
            }
            0x8d => {
                let (r, Arg::Mem(address)) = self.modrm(wide)? else {
                    return None;
                };
                Lea(wide, r, address)
            }
            0x90 if self.rex & 1 == 0 => Nop,
            0x98 => Movsx(wide, 0, wide / 2, Arg::Reg(0)),
            0x99 => ExtendDividend(wide),
            0x9b => Nop, // FWAIT, no pending floating point exceptions
            0xa8 | 0xa9 => Binary(size, Alu::Test, Arg::Reg(0), self.narrow_imm(size)?),
            0xb0..=0xbf => {
                let n = if code < 0xb8 { 1 } else { wide };
                if n == 8 {
                    MovAbs(embedded, self.imm(n)?)
                } else {
                    Mov(n, self.reg(embedded, n), self.narrow_imm(n)?)
                }
            }
            0xc0 | 0xc1 | 0xd0..=0xd3 => {
                let (group, dst) = self.modrm(size)?;
                let count = match code {
                    0xc0 | 0xc1 => Some(self.byte()?),
                    0xd0 | 0xd1 => Some(1),
                    _ => None,
                };
                let kind = match group & 7 {
                    0 => return Some(Rol(size, dst, count)),
                    4 => ShiftKind::Left,
                    5 => ShiftKind::Right,
                    7 => ShiftKind::SignedRight,
                    _ => return None,
                };
                Shift(size, kind, dst, count)
            }
            0xc3 if !word => Ret,
            0xc6 | 0xc7 => {
                let (group, dst) = self.modrm(size)?;
                if group & 7 != 0 {
                    return None;
                }
                Mov(size, dst, self.narrow_imm(size)?)
            }
            0xe8 if !word => Call(self.target(4)?),
            0xe9 if !word => Jump(self.target(4)?),
            0xeb => Jump(self.target(1)?),
            0xf6 | 0xf7 => {
                let (group, src) = self.modrm(size)?;
                match group & 7 {
                    0 => Binary(size, Alu::Test, src, self.narrow_imm(size)?),
                    n @ (2 | 3) => Unary(size, src, n == 3),
                    4 => Mul(size, src),
                    n @ (6 | 7) => Div {
                        size,
                        src,
                        signed: n == 7,
                    },
                    _ => return None,
                }
            }
            0xfe | 0xff => {
                let (group, dst) = self.modrm(size)?;
                let op = match group & 7 {
                    0 => Alu::Inc,
                    1 => Alu::Dec,
                    n @ (2 | 4) if code == 0xff && !word => return Some(Indirect(dst, n == 2)),
                    6 if code == 0xff && !word => return Some(Push(dst)),
                    _ => return None,
                };
                Binary(size, op, dst, Arg::Imm(1))
            }
            _ => return None,
        })
    }
}

pub(super) fn decode(pc: u64, bytes: &[u8]) -> Result<(Inst, usize), String> {
    let bytes = &bytes[..bytes.len().min(15)];
    let mut decoder = Decoder {
        pc,
        bytes,
        pos: 0,
        rex: 0,
    };
    let op = decoder
        .instruction()
        .ok_or_else(|| format!("unsupported or truncated x86-64 instruction: {bytes:02x?}"))?;
    Ok((Inst(op), decoder.pos))
}

fn sign_zero_parity(v: u64, size: u8) -> u64 {
    let mut f = 0;
    if v & (1 << (8 * size - 1)) != 0 {
        f |= SF;
    }
    if v == 0 {
        f |= ZF;
    }
    if (v as u8).count_ones().is_multiple_of(2) {
        f |= PF;
    }
    f
}

impl Alu {
    fn apply(self, a: u64, b: u64, flags: u64) -> u64 {
        use Alu::*;
        match self {
            Add | Inc => a.wrapping_add(b),
            Adc => a.wrapping_add(b).wrapping_add(flags & CF),
            Sbb => a.wrapping_sub(b).wrapping_sub(flags & CF),
            Sub | Dec | Cmp => a.wrapping_sub(b),
            Or => a | b,
            And | Test => a & b,
            Xor => a ^ b,
        }
    }

    #[inline]
    fn eval(self, a: u64, b: u64, size: u8, flags: u64) -> (u64, u64) {
        use Alu::*;
        let result = self.apply(a, b, flags) & mask(size);
        let mut f = (flags & !STATUS) | sign_zero_parity(result, size);
        if matches!(self, Add | Inc | Sub | Dec | Cmp | Adc | Sbb) {
            let add = matches!(self, Add | Inc | Adc);
            let carry_in = matches!(self, Adc | Sbb) && flags & CF != 0;
            let carry = if add {
                result < a || (carry_in && result == a)
            } else {
                a < b || (carry_in && a == b)
            };
            if matches!(self, Inc | Dec) {
                f |= flags & CF;
            } else if carry {
                f |= CF;
            }
            f |= (a ^ b ^ result) & AF;
            let sign = 1 << (8 * size - 1);
            let different_signs = (a ^ b) & sign != 0;
            if different_signs != add && (a ^ result) & sign != 0 {
                f |= OF;
            }
        }
        (result, f)
    }
}

// Jcc and SETcc share the same four-bit condition encoding. The low bit
// negates the predicate selected by the three higher bits.
const CC_FLAGS: [u64; 8] = [OF, CF, ZF, CF | ZF, SF, PF, SF | OF, SF | OF | ZF];
fn condition(cc: u8, flags: u64) -> bool {
    let yes = if cc < 12 {
        flags & CC_FLAGS[(cc >> 1) as usize] != 0
    } else {
        let less = (flags & SF != 0) != (flags & OF != 0);
        less || (cc >= 14 && flags & ZF != 0)
    };
    yes ^ (cc & 1 != 0)
}

fn xmm_low_double(src: Arg, cpu: &Cpu, mem: &Memory) -> Result<f64, String> {
    Ok(f64::from_bits(match src {
        Arg::Reg(i) => cpu.vectors[usize::from(i)] as u64,
        Arg::Mem(a) => mem.load(a.resolve(cpu), 8)?,
        _ => unreachable!(),
    }))
}

fn xmm_write_double(cpu: &mut Cpu, reg: u8, value: f64) {
    let slot = &mut cpu.vectors[usize::from(reg)];
    *slot = (*slot & !u128::from(u64::MAX)) | u128::from(value.to_bits());
}

fn push(cpu: &mut Cpu, mem: &mut Memory, value: u64) -> Result<(), String> {
    let sp = cpu.regs[RSP].wrapping_sub(8);
    mem.store(sp, 8, value)?;
    cpu.regs[RSP] = sp;
    Ok(())
}

fn pop(cpu: &mut Cpu, mem: &Memory) -> Result<u64, String> {
    let sp = cpu.regs[RSP];
    let value = mem.load(sp, 8)?;
    cpu.regs[RSP] = sp.wrapping_add(8);
    Ok(value)
}

impl Inst {
    pub(super) fn optimize(steps: &mut [(Self, u64)]) {
        use Arg::*;
        use Op::*;
        // All flags are observable at the next block or syscall. Inside a
        // block SETcc and CMOVcc read a subset, and INC/DEC preserve carry.
        // Keep memory operands in place even for dead compares: they can fault.
        let mut live = STATUS;
        for (inst, _) in steps.iter_mut().rev() {
            inst.0 = match inst.0 {
                Binary(_, Alu::Adc | Alu::Sbb, _, _) => {
                    live = CF;
                    continue;
                }
                Binary(size, op, dst, src) => {
                    let needed = live;
                    live = match op {
                        Alu::Inc | Alu::Dec => live & CF,
                        _ => 0,
                    };
                    let Reg(d) = dst else { continue };
                    let rhs = match src {
                        Reg(r) => Source::Reg(r),
                        Imm(n) => Source::Imm(n),
                        _ => continue,
                    };
                    match op {
                        Alu::Cmp | Alu::Test if needed == 0 => Nop,
                        Alu::Cmp => Compare(size, d, rhs, needed),
                        _ if needed == 0 => NoFlags(size, op, d, rhs),
                        _ => continue,
                    }
                }
                Set(cc, dst) => {
                    live |= CC_FLAGS[(cc >> 1) as usize];
                    let Reg(r) = dst else { continue };
                    SetReg(cc, r)
                }
                Cmov(_, cc, _, _) => {
                    live |= CC_FLAGS[(cc >> 1) as usize];
                    continue;
                }
                Mov(size, Reg(d), Reg(s)) => Copy(size, d, size, s),
                Movzx(size, Reg(d), from, Reg(s)) => Copy(size, d, from, s),
                Mov(size, Reg(d), Mem(addr)) => Load(size, d, size, addr),
                Movzx(size, Reg(d), from, Mem(addr)) => Load(size, d, from, addr),
                Mov(size, Mem(addr), Reg(s)) => Store(size, addr, s),
                _ => continue,
            };
        }
    }

    pub(super) fn ends_block(&self) -> bool {
        use Op::*;
        matches!(
            self.0,
            Call(_) | Ret | Jump(_) | Indirect(..) | Repeat(..) | Branch(..) | Syscall
        )
    }

    pub(super) fn execute(&self, cpu: &mut Cpu, mem: &mut Memory) -> Result<bool, String> {
        use Op::*;
        match self.0 {
            MovAbs(dst, v) => cpu.regs[dst as usize] = v,
            NoFlags(size, op, d, src) => {
                // For these operations the low bits depend only on low
                // input bits. Truncate once when writing the result.
                let value = op.apply(cpu.regs[d as usize], src.read(cpu), cpu.flags);
                write_reg(cpu, d, size, value);
            }
            Compare(size, d, src, needed) => {
                let a = cpu.regs[d as usize] & mask(size);
                let b = src.read(cpu) & mask(size);
                cpu.flags = if needed & !(CF | ZF) == 0 {
                    (cpu.flags & !STATUS) | (u64::from(a < b) * CF) | (u64::from(a == b) * ZF)
                } else {
                    Alu::Cmp.eval(a, b, size, cpu.flags).1
                };
            }
            SetReg(cc, r) => write_reg(cpu, r, 1, u64::from(condition(cc, cpu.flags))),
            Copy(size, d, from, s) => write_reg(cpu, d, size, cpu.regs[s as usize] & mask(from)),
            Load(size, d, from, addr) => {
                write_reg(cpu, d, size, mem.load(addr.resolve(cpu), from as usize)?)
            }
            Store(size, addr, s) => {
                mem.store(addr.resolve(cpu), size as usize, cpu.regs[s as usize])?
            }
            Mov(size, dst, src) => dst.write(cpu, mem, size, src.read(cpu, mem, size)?)?,
            Movzx(size, dst, from, src) => dst.write(cpu, mem, size, src.read(cpu, mem, from)?)?,
            Movsx(size, dst, from, src) => {
                let n = signed(src.read(cpu, mem, from)?, from);
                write_reg(cpu, dst, size, n as u64);
            }
            Unary(size, dst, neg) => {
                let value = dst.read(cpu, mem, size)?;
                if neg {
                    let (result, flags) = Alu::Sub.eval(0, value, size, cpu.flags);
                    dst.write(cpu, mem, size, result)?;
                    cpu.flags = flags;
                } else {
                    dst.write(cpu, mem, size, !value)?;
                }
            }
            Imul(size, dst, a, b) => {
                let x = signed(a.read(cpu, mem, size)?, size);
                let y = signed(b.read(cpu, mem, size)?, size);
                let result = i128::from(x) * i128::from(y);
                write_reg(cpu, dst, size, result as u64);
                cpu.flags &= !(CF | OF);
                if result != i128::from(signed(result as u64, size)) {
                    cpu.flags |= CF | OF;
                }
            }
            Indirect(target, call) => {
                let value = target.read(cpu, mem, 8)?;
                if call {
                    push(cpu, mem, cpu.pc)?;
                }
                cpu.pc = value;
            }
            Repeat(size, copy, start) => {
                // Charge one guest step per element. Re-enter through normal
                // block dispatch so the instruction limit still bounds REP.
                if cpu.regs[1] != 0 {
                    let r = &mut cpu.regs;
                    let v = if copy {
                        mem.load(r[6], size as usize)?
                    } else {
                        r[0]
                    };
                    mem.store(r[7], size as usize, v)?;
                    let delta = if cpu.flags & (1 << 10) == 0 {
                        size as i64
                    } else {
                        -(size as i64)
                    };
                    if copy {
                        r[6] = r[6].wrapping_add_signed(delta);
                    }
                    r[7] = r[7].wrapping_add_signed(delta);
                    r[1] -= 1;
                    if r[1] != 0 {
                        cpu.pc = start;
                    }
                }
            }
            Cmov(size, cc, dst, src) => {
                // The source can fault even if the condition is false. Both
                // outcomes of a 32-bit CMOV clear the high half of the register.
                let value = src.read(cpu, mem, size)?;
                let old = cpu.regs[dst as usize];
                write_reg(
                    cpu,
                    dst,
                    size,
                    if condition(cc, cpu.flags) { value } else { old },
                );
            }
            Lea(size, dst, addr) => write_reg(cpu, dst, size, addr.resolve(cpu)),
            Binary(size, op, dst, src) => {
                let a = dst.read(cpu, mem, size)?;
                let b = src.read(cpu, mem, size)?;
                let (v, flags) = op.eval(a, b, size, cpu.flags);
                if !matches!(op, Alu::Cmp | Alu::Test) {
                    dst.write(cpu, mem, size, v)?;
                }
                cpu.flags = flags;
            }
            Bswap(size, r) => {
                let v = cpu.regs[r as usize].swap_bytes() >> (64 - size * 8);
                write_reg(cpu, r, size, v);
            }
            ExtendDividend(size) => {
                let high = signed(cpu.regs[0], size) >> 63;
                write_reg(cpu, 2, size, high as u64);
            }
            Div {
                size,
                src,
                signed: is_signed,
            } => {
                let divisor = src.read(cpu, mem, size)?;
                if divisor == 0 {
                    return Err("division by zero".into());
                }
                let dividend = if size == 1 {
                    u128::from(cpu.regs[0] & 0xffff)
                } else {
                    let low = u128::from(cpu.regs[0] & mask(size));
                    let high = u128::from(cpu.regs[2] & mask(size));
                    (high << (size * 8)) | low
                };
                let (quotient, rem) = if is_signed {
                    // The sign of the double-width dividend comes from the high
                    // half, not the accumulator. Trap before writing either half.
                    let shift = 128 - u32::from(size) * 16;
                    let dividend = ((dividend << shift) as i128) >> shift;
                    let divisor = i128::from(signed(divisor, size));
                    let q = dividend.checked_div(divisor).ok_or("division overflow")?;
                    let bound = 1i128 << (size * 8 - 1);
                    if !(-bound..bound).contains(&q) {
                        return Err("division overflow".into());
                    }
                    ((q as u64) & mask(size), (dividend % divisor) as u64)
                } else {
                    let divisor = u128::from(divisor);
                    let q = dividend / divisor;
                    if q > u128::from(mask(size)) {
                        return Err("division overflow".into());
                    }
                    (q as u64, (dividend % divisor) as u64)
                };
                if size == 1 {
                    write_reg(cpu, 0, 2, (rem << 8) | quotient);
                } else {
                    write_reg(cpu, 0, size, quotient);
                    write_reg(cpu, 2, size, rem);
                }
            }
            Mul(size, src) => {
                let a = Arg::Reg(0).read(cpu, mem, size)?;
                let b = src.read(cpu, mem, size)?;
                let product = u128::from(a) * u128::from(b);
                let high = (product >> (size * 8)) as u64;
                if size == 1 {
                    Arg::Reg(0).write(cpu, mem, 2, product as u64)?;
                } else {
                    Arg::Reg(0).write(cpu, mem, size, product as u64)?;
                    Arg::Reg(2).write(cpu, mem, size, high)?;
                }
                cpu.flags &= !(CF | OF);
                if high != 0 {
                    cpu.flags |= CF | OF;
                }
            }
            CmpXchg(size, addr, src) => {
                let p = addr.resolve(cpu);
                let old = mem.load(p, size as usize)?;
                let a = cpu.regs[0] & mask(size);
                let value = if a == old {
                    cpu.regs[src as usize]
                } else {
                    old
                };
                // Even a failed CMPXCHG requires write permission.
                mem.store(p, size as usize, value)?;
                if a != old {
                    write_reg(cpu, 0, size, old);
                }
                cpu.flags = Alu::Cmp.eval(a, old, size, cpu.flags).1;
            }
            Xchg(size, addr, r, add) => {
                let p = addr.resolve(cpu);
                let old = mem.load(p, size as usize)?;
                let value = cpu.regs[r as usize] & mask(size);
                let (new, flags) = if add {
                    Alu::Add.eval(old, value, size, cpu.flags)
                } else {
                    (value, cpu.flags)
                };
                mem.store(p, size as usize, new)?;
                write_reg(cpu, r, size, old);
                cpu.flags = flags;
            }
            BitScan {
                size,
                dst,
                src,
                reverse,
            } => {
                let value = src.read(cpu, mem, size)?;
                if value == 0 {
                    cpu.flags |= ZF;
                } else {
                    cpu.flags &= !ZF;
                    let index = if reverse {
                        value.ilog2()
                    } else {
                        value.trailing_zeros()
                    };
                    write_reg(cpu, dst, size, u64::from(index));
                }
            }
            Tzcnt(size, dst, src) => {
                let value = src.read(cpu, mem, size)?;
                let n = value.trailing_zeros().min(u32::from(size) * 8);
                write_reg(cpu, dst, size, n as u64);
                cpu.flags =
                    (cpu.flags & !(CF | ZF)) | u64::from(value == 0) | (u64::from(n == 0) * ZF);
            }
            BitResetRegImm(size, dst, bit) => {
                let old = cpu.regs[dst as usize];
                let shift = u64::from(bit) & (u64::from(size) * 8 - 1);
                cpu.flags = (cpu.flags & !CF) | ((old >> shift) & CF);
                write_reg(cpu, dst, size, old & !(1 << shift));
            }
            BitSetReg(size, dst, bit) => {
                let old = cpu.regs[dst as usize];
                let shift = cpu.regs[bit as usize] & (u64::from(size) * 8 - 1);
                cpu.flags = (cpu.flags & !CF) | ((old >> shift) & CF);
                write_reg(cpu, dst, size, old | (1 << shift));
            }
            BitTest(size, dst, bit) => {
                let shift = bit.read(cpu) & (size as u64 * 8 - 1);
                cpu.flags = (cpu.flags & !CF) | ((dst.read(cpu, mem, size)? >> shift) & CF);
            }
            ThreadLoad(dst, disp) => {
                cpu.regs[dst as usize] = mem.load(cpu.tp.wrapping_add_signed(disp as i64), 8)?;
            }
            XmmGpr(size, r, rm, store) => {
                let r = usize::from(r);
                if store {
                    rm.write(cpu, mem, size, cpu.vectors[r] as u64)?;
                } else {
                    cpu.vectors[r] = u128::from(rm.read(cpu, mem, size)?);
                }
            }
            FpScalar(op, r, rm) => {
                let lhs = f64::from_bits(cpu.vectors[usize::from(r)] as u64);
                let rhs = xmm_low_double(rm, cpu, mem)?;
                xmm_write_double(cpu, r, op.apply(lhs, rhs));
            }
            FpCompare(r, rm) => {
                let lhs = f64::from_bits(cpu.vectors[usize::from(r)] as u64);
                let rhs = xmm_low_double(rm, cpu, mem)?;
                let flags = match lhs.partial_cmp(&rhs) {
                    Some(std::cmp::Ordering::Less) => CF,
                    Some(std::cmp::Ordering::Equal) => ZF,
                    Some(std::cmp::Ordering::Greater) => 0,
                    None => CF | PF | ZF,
                };
                cpu.flags = (cpu.flags & !STATUS) | flags;
            }
            IntToDouble(size, r, rm) => {
                let input = signed(rm.read(cpu, mem, size)?, size);
                xmm_write_double(cpu, r, input as f64);
            }
            DoubleToInt(size, r, rm) => {
                let input = xmm_low_double(rm, cpu, mem)?.trunc();
                let limit = 1u64 << (u32::from(size) * 8 - 1);
                // Masked invalid conversion returns the integer indefinite.
                let result = if input >= -(limit as f64) && input < limit as f64 {
                    input as i64 as u64
                } else {
                    limit
                };
                write_reg(cpu, r, size, result);
            }
            MovLowPacked(r, addr, store) => {
                let r = usize::from(r);
                let addr = addr.resolve(cpu);
                if store {
                    mem.store(addr, 8, cpu.vectors[r] as u64)?;
                } else {
                    let low = mem.load(addr, 8)?;
                    cpu.vectors[r] = (cpu.vectors[r] & !u128::from(u64::MAX)) | u128::from(low);
                }
            }
            Movsd(r, rm, store) => {
                let r = usize::from(r);
                let low = cpu.vectors[r] as u64;
                match (store, rm) {
                    (true, Arg::Reg(i)) => {
                        let dst = &mut cpu.vectors[usize::from(i)];
                        *dst = (*dst & !u128::from(u64::MAX)) | u128::from(low);
                    }
                    (true, Arg::Mem(a)) => mem.store(a.resolve(cpu), 8, low)?,
                    (false, Arg::Reg(i)) => {
                        let src = cpu.vectors[usize::from(i)] as u64;
                        cpu.vectors[r] = (cpu.vectors[r] & !u128::from(u64::MAX)) | u128::from(src);
                    }
                    (false, Arg::Mem(a)) => {
                        cpu.vectors[r] = u128::from(mem.load(a.resolve(cpu), 8)?);
                    }
                    _ => unreachable!(),
                }
            }
            Movq(r, rm, store) => {
                // Register operands name XMM registers on both sides. The
                // destination's high qword is cleared on register writes.
                let r = usize::from(r);
                if store {
                    let low = cpu.vectors[r] as u64;
                    match rm {
                        Arg::Reg(i) => cpu.vectors[usize::from(i)] = u128::from(low),
                        Arg::Mem(a) => mem.store(a.resolve(cpu), 8, low)?,
                        _ => unreachable!(),
                    }
                } else {
                    let low = match rm {
                        Arg::Reg(i) => cpu.vectors[usize::from(i)] as u64,
                        Arg::Mem(a) => mem.load(a.resolve(cpu), 8)?,
                        _ => unreachable!(),
                    };
                    cpu.vectors[r] = u128::from(low);
                }
            }
            ByteMask(dst, src) => {
                let bytes = cpu.vectors[usize::from(src)].to_le_bytes();
                let bits = bytes
                    .into_iter()
                    .enumerate()
                    .fold(0, |out, (i, b)| out | (u64::from(b >> 7) << i));
                write_reg(cpu, dst, 4, bits);
            }
            Xmm(kind, r, rm) => {
                let r = r as usize;
                let store = matches!(kind, VectorOp::Store | VectorOp::StoreAligned);
                let old = cpu.vectors[r];
                let src = match rm {
                    Arg::Mem(addr) => {
                        let p = addr.resolve(cpu);
                        if !matches!(kind, VectorOp::Load | VectorOp::Store) && p & 15 != 0 {
                            return Err("misaligned XMM operand".into());
                        }
                        if store {
                            mem.writable(p, 16)?.copy_from_slice(&old.to_le_bytes());
                            return Ok(false);
                        }
                        u128::from_le_bytes(mem.read(p, 16)?.try_into().unwrap())
                    }
                    Arg::Reg(i) => {
                        if store {
                            cpu.vectors[i as usize] = old;
                            return Ok(false);
                        }
                        cpu.vectors[i as usize]
                    }
                    _ => unreachable!(),
                };
                cpu.vectors[r] = match kind {
                    VectorOp::Xor => old ^ src,
                    VectorOp::And => old & src,
                    VectorOp::UnpackLowDwords => {
                        let mask = u128::from(u32::MAX);
                        (old & mask)
                            | ((src & mask) << 32)
                            | (((old >> 32) & mask) << 64)
                            | (((src >> 32) & mask) << 96)
                    }
                    VectorOp::UnpackHighDoubles => (old >> 64) | (src & (!0u128 << 64)),
                    VectorOp::FpPacked(op) => {
                        let low = op.apply(f64::from_bits(old as u64), f64::from_bits(src as u64));
                        let high = op.apply(
                            f64::from_bits((old >> 64) as u64),
                            f64::from_bits((src >> 64) as u64),
                        );
                        u128::from(low.to_bits()) | (u128::from(high.to_bits()) << 64)
                    }
                    VectorOp::EqualBytes => {
                        let a = old.to_le_bytes();
                        let b = src.to_le_bytes();
                        u128::from_le_bytes(std::array::from_fn(|i| {
                            if a[i] == b[i] {
                                0xff
                            } else {
                                0
                            }
                        }))
                    }
                    VectorOp::Shuffle(control) => {
                        let mut value = 0u128;
                        for i in 0..4 {
                            let lane = (control >> (i * 2)) & 3;
                            let part = (src >> (lane * 32)) as u32;
                            value |= u128::from(part) << (i * 32);
                        }
                        value
                    }
                    _ => src,
                };
            }
            Rol(size, dst, count) => {
                let value = dst.read(cpu, mem, size)?;
                let count = count.unwrap_or(cpu.regs[1] as u8) & if size == 8 { 63 } else { 31 };
                let width = size * 8;
                let n = count % width;
                let result = if n == 0 {
                    value
                } else {
                    ((value << n) | (value >> (width - n))) & mask(size)
                };
                dst.write(cpu, mem, size, result)?;
                if count != 0 {
                    let carry = result & 1;
                    cpu.flags = (cpu.flags & !CF) | carry;
                    if count == 1 {
                        let overflow = (result >> (width - 1)) ^ carry;
                        cpu.flags = (cpu.flags & !OF) | (overflow * OF);
                    }
                }
            }
            Shift(size, kind, dst, count) => {
                let a = dst.read(cpu, mem, size)?;
                let n = count.unwrap_or(cpu.regs[1] as u8) & if size == 8 { 63 } else { 31 };
                let bits = 8 * size;
                let sign = 1u64 << (bits - 1);
                let result = match kind {
                    _ if n == 0 => a,
                    ShiftKind::Left => a << n,
                    ShiftKind::Right => a >> n,
                    ShiftKind::SignedRight => (signed(a, size) >> n) as u64,
                    ShiftKind::DoubleLeft(src) => {
                        (a << n) | ((cpu.regs[src as usize] & mask(size)) >> (bits - n))
                    }
                    ShiftKind::DoubleRight(src) => {
                        (a >> n) | (cpu.regs[src as usize] << (bits - n))
                    }
                } & mask(size);
                dst.write(cpu, mem, size, result)?;
                if n != 0 {
                    let carry = match kind {
                        ShiftKind::Left | ShiftKind::DoubleLeft(_) => (a << (n - 1)) & sign != 0,
                        ShiftKind::Right | ShiftKind::DoubleRight(_) => (a >> (n - 1)) & 1 != 0,
                        ShiftKind::SignedRight => (signed(a, size) >> (n - 1)) & 1 != 0,
                    };
                    cpu.flags =
                        (cpu.flags & !STATUS) | sign_zero_parity(result, size) | u64::from(carry);
                    if n == 1 && ((a ^ result) & sign != 0) {
                        cpu.flags |= OF;
                    }
                }
            }
            Set(cc, dst) => dst.write(cpu, mem, 1, u64::from(condition(cc, cpu.flags)))?,
            Push(src) => push(cpu, mem, src.read(cpu, mem, 8)?)?,
            Pop(dst) => {
                let value = pop(cpu, mem)?;
                dst.write(cpu, mem, 8, value)?;
            }
            Call(target) => {
                push(cpu, mem, cpu.pc)?;
                cpu.pc = target;
            }
            Ret => cpu.pc = pop(cpu, mem)?,
            Jump(target) => cpu.pc = target,
            Branch(cc, target) => {
                if condition(cc, cpu.flags) {
                    cpu.pc = target;
                }
            }
            Syscall => return Ok(true),
            Nop => {}
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(cpu: &mut Cpu, mem: &mut Memory, bytes: &[u8]) -> bool {
        let (inst, len) = decode(cpu.pc, bytes).unwrap();
        assert_eq!(len, bytes.len());
        cpu.pc = cpu.pc.wrapping_add(len as u64);
        inst.execute(cpu, mem).unwrap()
    }

    fn compare_block(mut code: &[u8], a: u64, b: u64) -> Result<(), String> {
        let mut original = Vec::new();
        let mut pc = 0;
        while !code.is_empty() {
            let (inst, len) = decode(pc, code)?;
            pc += len as u64;
            original.push((inst, pc));
            code = &code[len..];
        }
        let mut optimized = original.clone();
        Inst::optimize(&mut optimized);
        let initial = || {
            let mut cpu = Cpu {
                flags: 0x203,
                ..Cpu::default()
            };
            cpu.regs[..4].copy_from_slice(&[a, b, u64::MAX, 0x1000]);
            (cpu, Memory::for_test(0x1000, 8))
        };
        let (mut slow, mut mem) = initial();
        let (mut fast, mut other) = initial();
        for ((op, next_pc), (new, new_pc)) in original.into_iter().zip(optimized) {
            assert_eq!(new_pc, next_pc);
            slow.pc = next_pc;
            fast.pc = new_pc;
            let result = op.execute(&mut slow, &mut mem);
            assert_eq!(new.execute(&mut fast, &mut other), result, "{new:?}");
            assert_eq!(slow.regs, fast.regs, "{new:?}");
            assert_eq!(slow.pc, fast.pc);
            assert_eq!(mem.load(0x1000, 8), other.load(0x1000, 8));
            result?;
        }
        assert_eq!(slow.flags, fast.flags);
        Ok(())
    }

    #[test]
    fn repeat_charges_one_step_and_faults_before_advancing() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x1000, 8);
        cpu.regs[0] = 0x1234;
        cpu.regs[1] = 2;
        cpu.regs[7] = 0x1000;
        let rep = &[0xf3, 0x48, 0xab]; // rep stosq
        let (inst, _) = decode(0, rep).unwrap();
        assert!(inst.ends_block());
        step(&mut cpu, &mut mem, rep);
        assert_eq!(mem.load(0x1000, 8).unwrap(), 0x1234);
        assert_eq!((cpu.pc, cpu.regs[1], cpu.regs[7]), (0, 1, 0x1008));
        assert!(inst.execute(&mut cpu, &mut mem).is_err());
        assert_eq!((cpu.regs[1], cpu.regs[7]), (1, 0x1008));
        cpu.regs[1] = 0;
        step(&mut cpu, &mut mem, rep);
        assert_eq!(cpu.pc, 3);
    }

    #[test]
    fn scalar_double_moves_arithmetic_and_memory_bounds() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x1000, 9);
        let high = u128::MAX << 64;
        let two = u128::from(2.0f64.to_bits());
        let one = u128::from(1.0f64.to_bits());
        cpu.regs[0] = 0x1001;
        mem.store(0x1001, 8, two as u64).unwrap();
        cpu.vectors[0] = high | one;
        step(&mut cpu, &mut mem, &[0xf2, 0x0f, 0x10, 0x00]); // movsd xmm0,[rax]
        assert_eq!(cpu.vectors[0], two);
        cpu.vectors[1] = high | one;
        step(&mut cpu, &mut mem, &[0xf2, 0x0f, 0x10, 0xc8]); // movsd xmm1,xmm0
        assert_eq!(cpu.vectors[1], high | two);
        step(&mut cpu, &mut mem, &[0xf2, 0x0f, 0x58, 0x08]); // addsd xmm1,[rax]
        assert_eq!(cpu.vectors[1], high | u128::from(4.0f64.to_bits()));
        step(&mut cpu, &mut mem, &[0x0f, 0x13, 0x08]); // movlps [rax],xmm1
        assert_eq!(mem.load(0x1001, 8).unwrap(), 4.0f64.to_bits());
        let old = cpu.vectors[1];
        cpu.regs[0] = 0x1002;
        let (inst, _) = decode(0, &[0xf2, 0x0f, 0x10, 0x08]).unwrap();
        assert!(inst.execute(&mut cpu, &mut mem).is_err());
        assert_eq!(cpu.vectors[1], old);
        let (inst, _) = decode(0, &[0xf2, 0x0f, 0x11, 0x08]).unwrap();
        assert!(inst.execute(&mut cpu, &mut mem).is_err());
        assert_eq!(mem.load(0x1001, 8).unwrap(), 4.0f64.to_bits());
    }

    #[test]
    fn scalar_compare_and_conversion_at_integer_limits() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        for (input, result) in [
            (f64::NAN, 1 << 63),
            (f64::INFINITY, 1 << 63),
            (2f64.powi(63), 1 << 63),
            (-2f64.powi(63), 1 << 63),
            (-1.75, u64::MAX),
        ] {
            cpu.vectors[1] = u128::from(input.to_bits());
            step(&mut cpu, &mut mem, &[0xf2, 0x48, 0x0f, 0x2c, 0xc1]); // cvttsd2si rax,xmm1
            assert_eq!(cpu.regs[0], result);
        }
        cpu.regs[0] = u64::MAX;
        cpu.vectors[1] = u128::from(2f64.powi(31).to_bits());
        step(&mut cpu, &mut mem, &[0xf2, 0x0f, 0x2c, 0xc1]); // cvttsd2si eax,xmm1
        assert_eq!(cpu.regs[0], 1 << 31);
        cpu.vectors[0] = u128::from(f64::NAN.to_bits());
        cpu.flags = STATUS | (1 << 10);
        step(&mut cpu, &mut mem, &[0x66, 0x0f, 0x2e, 0xc1]); // ucomisd xmm0,xmm1
        assert_eq!(cpu.flags, CF | PF | ZF | (1 << 10));
        cpu.vectors[0] = u128::from((-0.0f64).to_bits());
        cpu.vectors[1] = 0;
        step(&mut cpu, &mut mem, &[0x66, 0x0f, 0x2e, 0xc1]);
        assert_eq!(cpu.flags, ZF | (1 << 10));
    }

    #[test]
    fn byte_swap_and_immediate_memory_bit_test() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x1000, 8);
        let value = 0x0123_4567_89ab_cdef_u64;
        cpu.regs[9] = value;
        step(&mut cpu, &mut mem, &[0x41, 0x0f, 0xc9]); // bswap r9d
        assert_eq!(cpu.regs[9], 0xefcd_ab89);
        cpu.regs[9] = value;
        step(&mut cpu, &mut mem, &[0x49, 0x0f, 0xc9]); // bswap r9
        assert_eq!(cpu.regs[9], value.swap_bytes());
        cpu.regs[1] = 0x1000;
        mem.store(0x1000, 4, 1 << 16).unwrap();
        for (imm, carry) in [(16, 1), (15, 0), (48, 1)] {
            step(&mut cpu, &mut mem, &[0x0f, 0xba, 0x21, imm]); // bt dword [rcx],imm8
            assert_eq!(cpu.flags & CF, carry);
        }
    }

    #[test]
    fn bit_set_scan_and_rotate_at_operand_width() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        cpu.regs[3] = u64::MAX << 32;
        cpu.regs[0] = 63;
        step(&mut cpu, &mut mem, &[0x0f, 0xab, 0xc3]); // bts ebx,eax
        assert_eq!(cpu.regs[3], 1 << 31);
        assert_eq!(cpu.flags & CF, 0);
        step(&mut cpu, &mut mem, &[0x0f, 0xab, 0xc3]);
        assert_eq!(cpu.flags & CF, CF);
        step(&mut cpu, &mut mem, &[0x0f, 0xbd, 0xc3]); // bsr eax,ebx
        assert_eq!(cpu.regs[0], 31);
        assert_eq!(cpu.flags & ZF, 0);
        cpu.regs[3] = 0;
        step(&mut cpu, &mut mem, &[0x0f, 0xbd, 0xc3]);
        assert_eq!(cpu.flags & ZF, ZF);

        cpu.regs[0] = 0x1234_8001;
        cpu.flags = PF | SF;
        step(&mut cpu, &mut mem, &[0x66, 0xc1, 0xc0, 1]); // rol ax,1
        assert_eq!(cpu.regs[0], 0x1234_0003);
        assert_eq!(cpu.flags, PF | SF | CF | OF);
        step(&mut cpu, &mut mem, &[0x66, 0xc1, 0xc0, 8]); // rol ax,8
        assert_eq!(cpu.regs[0], 0x1234_0300);
        assert_eq!(cpu.flags & (PF | SF | CF), PF | SF);
    }

    #[test]
    fn compare_bytes_and_extract_mask() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x1000, 32);
        cpu.regs[0] = 0x1000;
        cpu.vectors[8] = u128::from_le_bytes([42; 16]);
        let mut bytes = [0; 16];
        for i in [0, 5, 15] {
            bytes[i] = 42;
        }
        mem.writable(0x1000, 16).unwrap().copy_from_slice(&bytes);
        step(&mut cpu, &mut mem, &[0x66, 0x44, 0x0f, 0x74, 0x00]); // pcmpeqb xmm8,[rax]
        let mask_bytes = cpu.vectors[8].to_le_bytes();
        assert_eq!(mask_bytes, bytes.map(|v| if v == 42 { 255 } else { 0 }));
        step(&mut cpu, &mut mem, &[0x66, 0x45, 0x0f, 0xd7, 0xc8]); // pmovmskb r9d,xmm8
        assert_eq!(cpu.regs[9], 0x8021);
        cpu.regs[0] = 0x1001;
        let (cmp, _) = decode(0, &[0x66, 0x44, 0x0f, 0x74, 0x00]).unwrap();
        assert!(cmp.execute(&mut cpu, &mut mem).is_err());
        assert_eq!(cpu.vectors[8].to_le_bytes(), mask_bytes);
        assert!(decode(0, &[0x66, 0x0f, 0xd7, 0x00]).is_err());
    }

    #[test]
    fn division_faults_leave_registers_untouched() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        let (div, _) = decode(0, &[0xf7, 0xf1]).unwrap(); // div ecx
        cpu.regs[0] = 13;
        cpu.regs[2] = 1;
        for divisor in [0, 1] {
            cpu.regs[1] = divisor;
            assert!(div.execute(&mut cpu, &mut mem).is_err());
            assert_eq!((cpu.regs[0], cpu.regs[2]), (13, 1));
        }
        cpu.regs[1] = 2;
        div.execute(&mut cpu, &mut mem).unwrap();
        assert_eq!((cpu.regs[0], cpu.regs[2]), (0x8000_0006, 1));
    }

    #[test]
    fn carry_consumers_keep_their_producer() {
        for initial in [0, 1, 0x80, 0xff, u64::MAX] {
            compare_block(
                &[
                    0x3c, 0x80, // cmp al, 128
                    0x19, 0xc9, // sbb ecx, ecx
                    0x48, 0x11, 0xca, // adc rdx, rcx
                    0x31, 0xc0, // xor eax, eax
                ],
                initial,
                5,
            )
            .unwrap();
        }
        let (v, f) = Alu::Adc.eval(0x7f, 0, 1, CF);
        assert_eq!((v, f & (CF | OF)), (0x80, OF));
        let (v, f) = Alu::Sbb.eval(0, 0xff, 1, CF);
        assert_eq!((v, f & (CF | OF)), (0, CF));
    }

    #[test]
    fn thread_load_and_locked_memory_operate_on_guest_bytes() {
        let mut cpu = Cpu {
            tp: 0x1000,
            ..Cpu::default()
        };
        let mut mem = Memory::for_test(0x1000, 16);
        mem.store(0x1000, 8, 0x1008).unwrap();
        step(
            &mut cpu,
            &mut mem,
            &[0x64, 0x48, 0x8b, 0x1c, 0x25, 0, 0, 0, 0],
        ); // mov rbx, fs:0
        assert_eq!(cpu.regs[3], 0x1008);
        cpu.regs[1] = 42;
        let cmpxchg = &[0xf0, 0x0f, 0xb1, 0x0b]; // lock cmpxchg [rbx], ecx
        step(&mut cpu, &mut mem, cmpxchg);
        assert_eq!(mem.load(0x1008, 4).unwrap(), 42);
        assert_ne!(cpu.flags & ZF, 0);
        cpu.regs[1] = 7;
        step(&mut cpu, &mut mem, cmpxchg);
        assert_eq!(cpu.regs[0], 42);
        assert_eq!(cpu.flags & ZF, 0);
        step(&mut cpu, &mut mem, &[0xf0, 0x0f, 0xc1, 0x0b]); // lock xadd [rbx], ecx
        assert_eq!(cpu.regs[1], 42);
        assert_eq!(mem.load(0x1008, 4).unwrap(), 49);
    }

    #[test]
    fn unaligned_shuffle_and_low_qword_transfers() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x1000, 25);
        let lanes = [1u32, 2, 3, 4];
        let bytes = lanes.map(u32::to_le_bytes).concat();
        mem.writable(0x1001, 16).unwrap().copy_from_slice(&bytes);
        cpu.regs[14] = 0x1001;
        // movdqu xmm0, [r14] / pshufd xmm0, xmm0, 0xe8
        step(&mut cpu, &mut mem, &[0xf3, 0x41, 0x0f, 0x6f, 0x06]);
        step(&mut cpu, &mut mem, &[0x66, 0x0f, 0x70, 0xc0, 0xe8]);
        let expected = [1u32, 3, 3, 4].map(u32::to_le_bytes).concat();
        assert_eq!(cpu.vectors[0].to_le_bytes().as_slice(), expected);
        step(&mut cpu, &mut mem, &[0xf3, 0x41, 0x0f, 0x7f, 0x06]);
        assert_eq!(mem.read(0x1001, 16).unwrap(), expected);
        // MOVQ touches only eight bytes, right up to the mapping boundary.
        cpu.regs[0] = 0x1011;
        step(&mut cpu, &mut mem, &[0x66, 0x0f, 0xd6, 0x00]);
        step(&mut cpu, &mut mem, &[0xf3, 0x0f, 0x7e, 0x00]);
        assert_eq!(cpu.vectors[0], 0x3_0000_0001);
        cpu.vectors[1] = u128::MAX;
        step(&mut cpu, &mut mem, &[0x66, 0x0f, 0xd6, 0xc1]);
        assert_eq!(cpu.vectors[1], 0x3_0000_0001);
    }

    #[test]
    fn vector_memory_checks_alignment_and_entire_access() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x1000, 17);
        cpu.vectors[0] = u128::MAX;
        cpu.regs[0] = 0x1001;
        let (aligned, _) = decode(0, &[0x0f, 0x29, 0x00]).unwrap();
        assert!(aligned.execute(&mut cpu, &mut mem).is_err());
        step(&mut cpu, &mut mem, &[0x0f, 0x11, 0x00]); // movups [rax], xmm0
        step(&mut cpu, &mut mem, &[0x0f, 0x57, 0xc0]); // xorps xmm0, xmm0
        assert_eq!(cpu.vectors[0], 0);
        cpu.regs[0] += 1;
        let (load, _) = decode(0, &[0x0f, 0x10, 0x00]).unwrap();
        assert!(load.execute(&mut cpu, &mut mem).is_err());
        cpu.regs[0] -= 1;
        load.execute(&mut cpu, &mut mem).unwrap();
        assert_eq!(cpu.vectors[0], u128::MAX);
    }

    #[test]
    fn cmov_false_clears_upper_dword_and_still_reads_source() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        cpu.regs[0] = u64::MAX;
        cpu.regs[1] = 0x1234;
        step(&mut cpu, &mut mem, &[0x0f, 0x44, 0xc1]); // cmove eax, ecx
        assert_eq!(cpu.regs[0], u32::MAX as u64);
        let (op, _) = decode(0, &[0x0f, 0x44, 0x01]).unwrap(); // cmove eax, [rcx]
        assert!(op.execute(&mut cpu, &mut mem).is_err());
        cpu.flags = ZF;
        step(&mut cpu, &mut mem, &[0x66, 0x0f, 0x44, 0xc1]); // cmove ax, cx
        assert_eq!(cpu.regs[0], 0xffff_1234);
    }

    #[test]
    fn optimized_flags_across_setcc_and_inc() {
        for cc in 0..16 {
            for a in [0, 1, 0x7f, 0x80, 0x81, u64::MAX] {
                compare_block(
                    &[
                        0x3c,
                        0x80, // cmp al,128
                        0x0f,
                        0x90 | cc,
                        0xc1, // setcc cl
                        0x48,
                        0x01,
                        0xc8, // add rax,rcx
                        0x48,
                        0xff,
                        0xc2, // inc rdx preserves carry
                        0x0f,
                        5, // syscall observes all flags
                    ],
                    a,
                    0xff00,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn optimized_partial_writes_and_faults() {
        compare_block(
            &[
                0x04, 0xff, // add al,-1
                0x66, 0x01, 0xc8, // add ax,cx
                0x88, 0x03, // mov [rbx],al
                0x8a, 0x0b, // mov cl,[rbx]
                0x0f, 0xb6, 0xc1, // movzx eax,cl
                0x0f, 0xb6, 0x13, // movzx edx,[rbx]
                0x31, 0xd0, // xor eax,edx
                0x48, 0x39, 0xc8, // cmp rax,rcx
                0x75, 0x10, // jne
            ],
            0x1234_ffff_8000,
            u64::MAX,
        )
        .unwrap();

        // Even when its flags are dead, a memory compare must still fault.
        let error = compare_block(&[0x38, 0x43, 8, 0x31, 0xc0], 0, 0).unwrap_err();
        assert!(error.contains("0x1008"));
    }

    #[test]
    fn all_byte_comparisons() {
        for a in 0..=255 {
            for b in 0..=255 {
                let (_, f) = Alu::Cmp.eval(a, b, 1, 0x202);
                assert_eq!(f & !STATUS, 0x202);
                assert_eq!(condition(2, f), a < b);
                assert_eq!(condition(4, f), a == b);
                assert_eq!(condition(7, f), a > b);
                assert_eq!(condition(12, f), (a as i8) < (b as i8));
                assert_eq!(condition(14, f), (a as i8) <= (b as i8));
                assert_eq!(
                    condition(10, f),
                    (a.wrapping_sub(b) as u8).count_ones() & 1 == 0
                );
            }
        }
    }

    #[test]
    fn partial_registers_and_flags() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        step(&mut cpu, &mut mem, &[0x49, 0xb8, 1, 2, 3, 4, 5, 6, 7, 0x80]);
        assert_eq!(cpu.regs[8], 0x8007_0605_0403_0201);
        step(&mut cpu, &mut mem, &[0x41, 0xb8, 1, 2, 3, 0x80]);
        assert_eq!(cpu.regs[8], 0x8003_0201);
        cpu.regs[0] = u64::MAX;
        step(&mut cpu, &mut mem, &[0xb4, 0x7f]); // mov ah,127
        assert_eq!(cpu.regs[0], u64::MAX - 0x8000);
        step(&mut cpu, &mut mem, &[0x04, 1]); // add al,1
        assert_eq!(cpu.flags & STATUS, CF | PF | AF | ZF);
        step(&mut cpu, &mut mem, &[0xfe, 0xc4]); // inc ah
        assert_eq!(cpu.flags & STATUS, CF | OF | SF | AF);
        step(&mut cpu, &mut mem, &[0x40, 0x0f, 0x92, 0xc4]); // setb spl
        assert_eq!(cpu.regs[RSP], 1);
        step(&mut cpu, &mut mem, &[0x0f, 0xb6, 0xc4]); // movzx eax,ah
        assert_eq!(cpu.regs[0], 128);
        step(
            &mut cpu,
            &mut mem,
            &[0x49, 0xc7, 0xc4, 0xff, 0xff, 0xff, 0xff],
        );
        assert_eq!(cpu.regs[12], u64::MAX);
        step(&mut cpu, &mut mem, &[0x49, 0x83, 0xfc, 0xff]);
        assert_ne!(cpu.flags & ZF, 0);
    }

    #[test]
    fn rip_after_immediate_and_extended_sib() {
        let mut cpu = Cpu {
            pc: 0x1000,
            ..Cpu::default()
        };
        let mut mem = Memory::for_test(0x1000, 32);
        // mov byte [rip + 9], 42
        step(&mut cpu, &mut mem, &[0xc6, 5, 9, 0, 0, 0, 42]);
        assert_eq!(mem.load(0x1010, 1).unwrap(), 42);
        cpu.regs[3] = 0x1000;
        cpu.regs[13] = 2;
        step(&mut cpu, &mut mem, &[0x4e, 0x8b, 0x3c, 0xeb]); // mov r15,[rbx+r13*8]
        assert_eq!(cpu.regs[15], 42);
        cpu.regs[12] = 0x1010 - 43;
        step(&mut cpu, &mut mem, &[0x43, 0x80, 0x7c, 0x27, 1, 42]);
        assert_ne!(cpu.flags & ZF, 0); // cmp byte [r15+r12+1],42
    }

    #[test]
    fn decimal_quotient_uses_high_product() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        cpu.regs[6] = 0xcccc_cccc_cccc_cccd;
        for value in [0, 1, 9, 10, 99, 123456789, u64::MAX] {
            cpu.regs[0] = value;
            step(&mut cpu, &mut mem, &[0x48, 0xf7, 0xe6]); // mul rsi
            assert_eq!(cpu.regs[0], value.wrapping_mul(cpu.regs[6]));
            step(&mut cpu, &mut mem, &[0x48, 0xc1, 0xea, 3]); // shr rdx,3
            assert_eq!(cpu.regs[2], value / 10);
        }
    }

    #[test]
    fn stack_and_block_boundaries() {
        let mut cpu = Cpu {
            pc: 0x200,
            ..Cpu::default()
        };
        let mut mem = Memory::for_test(0x1000, 16);
        cpu.regs[RSP] = 0x1010;
        cpu.regs[14] = 123;
        assert!(!step(&mut cpu, &mut mem, &[0xe8, 0xfb, 0xfe, 0xff, 0xff]));
        assert_eq!(cpu.pc, 0x100);
        assert_eq!(mem.load(0x1008, 8).unwrap(), 0x205);
        step(&mut cpu, &mut mem, &[0x41, 0x56]);
        let (push, _) = decode(cpu.pc, &[0x50]).unwrap();
        assert!(!push.ends_block());
        assert!(push.execute(&mut cpu, &mut mem).is_err());
        assert_eq!(cpu.regs[RSP], 0x1000);
        step(&mut cpu, &mut mem, &[0x5b]);
        assert_eq!(cpu.regs[3], 123);
        step(&mut cpu, &mut mem, &[0xc3]);
        assert_eq!((cpu.pc, cpu.regs[RSP]), (0x205, 0x1010));
        cpu.flags = ZF;
        step(&mut cpu, &mut mem, &[0x74, 0xfe]);
        assert_eq!(cpu.pc, 0x205);
        step(&mut cpu, &mut mem, &[0x0f, 0x85, 1, 0, 0, 0]);
        assert_eq!(cpu.pc, 0x20b);
        assert!(step(&mut cpu, &mut mem, &[0x0f, 5]));
        for bytes in [
            &[0xc3][..],
            &[0xe8, 0, 0, 0, 0],
            &[0x74, 0],
            &[0xeb, 0],
            &[0x0f, 5],
        ] {
            assert!(decode(0, bytes).unwrap().0.ends_block());
        }
    }

    #[test]
    fn reject_truncation_and_unsupported_forms() {
        for bytes in [
            &[0x48, 0xb8, 1, 2, 3, 4, 5, 6, 7, 8][..],
            &[0x43, 0x80, 0xbc, 0x27, 1, 2, 3, 4, 0],
            &[0x0f, 0x85, 1, 2, 3, 4],
            &[0x66, 0x0f, 0x70, 0x44, 0x24, 0x20, 0xe8],
            &[0xf3, 0x41, 0x0f, 0x6f, 0x06],
            &[0x66, 0x0f, 0xd6, 0x40, 0x04],
        ] {
            for n in 0..bytes.len() {
                assert!(decode(0, &bytes[..n]).is_err());
            }
            assert_eq!(decode(0, bytes).unwrap().1, bytes.len());
        }
        for bytes in [
            &[0x0f, 0x0b][..],
            &[0x8d, 0xc0],
            &[0xc6, 0xc8, 0],
            &[0xf0, 0x01, 0x18],
            &[0x41, 0x90],
        ] {
            assert!(decode(0, bytes).is_err());
        }
    }
}
