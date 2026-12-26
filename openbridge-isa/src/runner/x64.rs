// SPDX-License-Identifier: Apache-2.0
//! Integer subset for the Linux x86-64 runner. Decoded operands retain guest
//! register numbers and displacements, never pointers into a memory mapping.
use super::{Cpu, Memory};

const RSP: usize = 4;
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
    index: Option<u8>,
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
        let index = self.index.map_or(0, |r| cpu.regs[r as usize] << self.shift);
        base.wrapping_add(index)
            .wrapping_add_signed(self.disp as i64)
    }
}

#[derive(Clone, Copy, Debug)]
enum Arg {
    Reg(u8),
    High(u8), // AH..BH, only without a REX prefix
    Mem(Address),
    Imm(u64),
}

fn mask(size: u8) -> u64 {
    u64::MAX >> (64 - 8 * size)
}

fn signed(value: u64, size: u8) -> i64 {
    let n = 64 - 8 * size;
    ((value << n) as i64) >> n
}

impl Arg {
    fn read(self, cpu: &Cpu, mem: &Memory, size: u8) -> Result<u64, String> {
        let value = match self {
            Self::Reg(r) => cpu.regs[r as usize],
            Self::High(r) => cpu.regs[r as usize] >> 8,
            Self::Imm(v) => v,
            Self::Mem(addr) => return mem.load(addr.resolve(cpu), size as usize),
        };
        Ok(value & mask(size))
    }

    fn write(self, cpu: &mut Cpu, mem: &mut Memory, size: u8, value: u64) -> Result<(), String> {
        let value = value & mask(size);
        match self {
            Self::Reg(r) => {
                // A 32-bit destination clears the upper half of its register.
                let slot = &mut cpu.regs[r as usize];
                *slot = if size >= 4 {
                    value
                } else {
                    (*slot & !mask(size)) | value
                };
            }
            Self::High(r) => {
                let slot = &mut cpu.regs[r as usize];
                *slot = (*slot & !0xff00) | (value << 8);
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
            4 => Self::And,
            5 => Self::Sub,
            6 => Self::Xor,
            7 => Self::Cmp,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Mov(u8, Arg, Arg),
    Movzx(u8, Arg, u8, Arg),
    Lea(u8, Arg, Address),
    Binary(u8, Alu, Arg, Arg),
    Mul(u8, Arg),
    Shr(u8, Arg, u8),
    Set(u8, Arg),
    Push(Arg),
    Pop(Arg),
    Call(u64),
    Ret,
    Jump(u64),
    Branch(u8, u64),
    Syscall,
    Nop,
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
        Some(Arg::Imm(signed(self.imm(n)?, n) as u64))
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
        let mut index = None;
        let mut shift = 0;
        let base = if rm == 4 {
            let sib = self.byte()?;
            shift = sib >> 6;
            let i = ((sib >> 3) & 7) | ((self.rex & 2) << 2);
            index = (i != 4).then_some(i); // REX.X makes 100 select R12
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
        let word = code == 0x66;
        if word {
            code = self.byte()?;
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
        Some(match code {
            0x0f => match self.byte()? {
                0x05 if !word => Syscall,
                0x1f if self.modrm(wide)?.0 & 7 == 0 => Nop,
                c @ 0x80..=0x8f if !word => Branch(c & 15, self.target(4)?),
                c @ 0x90..=0x9f => Set(c & 15, self.modrm(1)?.1),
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
                Lea(wide, Arg::Reg(r), address)
            }
            0x90 if self.rex & 1 == 0 => Nop,
            0xa8 | 0xa9 => Binary(size, Alu::Test, Arg::Reg(0), self.narrow_imm(size)?),
            0xb0..=0xbf => {
                let n = if code < 0xb8 { 1 } else { wide };
                Mov(n, self.reg(embedded, n), Arg::Imm(self.imm(n)?))
            }
            0xc0 | 0xc1 | 0xd0 | 0xd1 => {
                let (group, dst) = self.modrm(size)?;
                if group & 7 != 5 {
                    return None;
                }
                Shr(size, dst, if code < 0xd0 { self.byte()? } else { 1 })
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
                    4 => Mul(size, src),
                    _ => return None,
                }
            }
            0xfe | 0xff => {
                let (group, dst) = self.modrm(size)?;
                let op = match group & 7 {
                    0 => Alu::Inc,
                    1 => Alu::Dec,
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
    fn eval(self, a: u64, b: u64, size: u8, flags: u64) -> (u64, u64) {
        use Alu::*;
        let result = match self {
            Add | Inc => a.wrapping_add(b),
            Sub | Dec | Cmp => a.wrapping_sub(b),
            Or => a | b,
            And | Test => a & b,
            Xor => a ^ b,
        } & mask(size);
        let mut f = (flags & !STATUS) | sign_zero_parity(result, size);
        if matches!(self, Add | Inc | Sub | Dec | Cmp) {
            let add = matches!(self, Add | Inc);
            let carry = if add { result < a } else { a < b };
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
fn condition(cc: u8, flags: u64) -> bool {
    let less = (flags & SF != 0) != (flags & OF != 0);
    let yes = match cc >> 1 {
        0 => flags & OF != 0,
        1 => flags & CF != 0,
        2 => flags & ZF != 0,
        3 => flags & (CF | ZF) != 0,
        4 => flags & SF != 0,
        5 => flags & PF != 0,
        6 => less,
        7 => less || flags & ZF != 0,
        _ => unreachable!(),
    };
    yes ^ (cc & 1 != 0)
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
    pub(super) fn ends_block(&self) -> bool {
        use Op::*;
        matches!(self.0, Call(_) | Ret | Jump(_) | Branch(..) | Syscall)
    }

    pub(super) fn execute(&self, cpu: &mut Cpu, mem: &mut Memory) -> Result<bool, String> {
        use Op::*;
        match self.0 {
            Mov(size, dst, src) => dst.write(cpu, mem, size, src.read(cpu, mem, size)?)?,
            Movzx(size, dst, from, src) => dst.write(cpu, mem, size, src.read(cpu, mem, from)?)?,
            Lea(size, dst, addr) => dst.write(cpu, mem, size, addr.resolve(cpu))?,
            Binary(size, op, dst, src) => {
                let a = dst.read(cpu, mem, size)?;
                let b = src.read(cpu, mem, size)?;
                let (v, flags) = op.eval(a, b, size, cpu.flags);
                if !matches!(op, Alu::Cmp | Alu::Test) {
                    dst.write(cpu, mem, size, v)?;
                }
                cpu.flags = flags;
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
            Shr(size, dst, count) => {
                let a = dst.read(cpu, mem, size)?;
                let count = count & if size == 8 { 63 } else { 31 };
                let result = a >> count;
                dst.write(cpu, mem, size, result)?;
                if count != 0 {
                    cpu.flags = (cpu.flags & !STATUS) | sign_zero_parity(result, size);
                    cpu.flags |= (a >> (count - 1)) & CF;
                    if count == 1 && a & (1 << (size * 8 - 1)) != 0 {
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
