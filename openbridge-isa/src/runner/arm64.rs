// SPDX-License-Identifier: Apache-2.0
//! AArch64 integer subset. Decode PC-relative addresses, register 31 and
//! instruction-specific immediates once, before a block enters the cache.
mod lift;

use super::{Cpu, Memory};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reg(u8);

// Reg(31) is SP. Place ZR one past the array so the bounds check
// also handles reads as zero and discarded writes.
const ZR: Reg = Reg(32);

impl Reg {
    fn get(self, cpu: &Cpu) -> u64 {
        cpu.regs.get(self.0 as usize).copied().unwrap_or(0)
    }

    fn put(self, cpu: &mut Cpu, value: u64) {
        if let Some(slot) = cpu.regs.get_mut(self.0 as usize) {
            *slot = value;
        }
    }
}

fn mask(bits: u32) -> u64 {
    u64::MAX >> (64 - bits)
}

fn signed(value: u64, bits: u32) -> u64 {
    (((value << (64 - bits)) as i64) >> (64 - bits)) as u64
}

#[derive(Clone, Copy, Debug)]
enum Operand {
    Imm(u64),
    Reg(Reg),
    Shift(Reg, u8, u8),
    Extend(Reg, u8, u8),
}

impl Operand {
    // ALU consumers truncate to the instruction width, so shifts by
    // zero need no work even if the upper half of Xm is nonzero.
    fn shift(reg: Reg, kind: u8, amount: u8) -> Self {
        if amount == 0 {
            Self::Reg(reg)
        } else {
            Self::Shift(reg, kind, amount)
        }
    }

    fn extend(reg: Reg, option: u8, amount: u8) -> Self {
        // Unshifted UXTX and SXTX already have the desired width.
        if amount == 0 && option & 3 == 3 {
            Self::Reg(reg)
        } else {
            Self::Extend(reg, option, amount)
        }
    }

    fn read(self, cpu: &Cpu, bits: u32) -> u64 {
        match self {
            Self::Imm(n) => n,
            Self::Reg(r) => r.get(cpu),
            Self::Shift(r, kind, amount) => {
                let x = r.get(cpu) & mask(bits);
                match kind {
                    0 => x << amount,
                    1 => x >> amount,
                    2 => ((signed(x, bits) as i64) >> amount) as u64,
                    _ if bits == 32 => (x as u32).rotate_right(amount.into()) as u64,
                    _ => x.rotate_right(amount.into()),
                }
            }
            Self::Extend(r, option, amount) => {
                let width = 8 << (option & 3);
                let x = r.get(cpu);
                let extended = if option & 4 != 0 {
                    signed(x, width)
                } else {
                    x & mask(width)
                };
                extended << amount
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Index {
    Offset,
    Pre,
    Post,
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Nop,
    Svc,
    Branch {
        target: Operand,
        cond: Condition,
        link: bool,
    },
    TestBranch {
        target: u64,
        test: u64,
        nonzero: bool,
    },
    Move(u64),
    Copy(Reg),
    Keep {
        value: u64,
        shift: u8,
    },
    AddImm(u64),
    Add {
        rhs: Operand,
        sub: bool,
        flags: bool,
    },
    Compare {
        rhs: Operand,
        sub: bool,
        cond: Condition,
        fallback: u8,
    },
    Logic {
        rhs: Operand,
        kind: u8,
        invert: bool,
    },
    Bitfield {
        rotate: u8,
        top: u8,
    },
    Select {
        rm: Reg,
        cond: Condition,
        invert: bool,
        increment: bool,
    },
    Multiply {
        rm: Reg,
        ra: Reg,
        sub: bool,
    },
    UMulH(Reg),
    Memory {
        load: bool,
        size: u8,
        offset: Operand,
        index: Index,
        pair: Option<Reg>,
    },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Inst {
    op: Op,
    rd: Reg,
    rn: Reg,
    bits: u32,
}

// Logical immediates are rotated runs of ones repeated in 2..64-bit lanes.
fn logical_imm(word: u32, bits: u32) -> Option<u64> {
    let s = (word >> 10) & 63;
    let encoded = ((word >> 16) & 64) | (!s & 63);
    if encoded < 2 {
        return None;
    }
    let lane = 1 << encoded.ilog2();
    let ones = (s & (lane - 1)) + 1;
    if lane > bits || ones == lane {
        return None;
    }
    let mut value = mask(ones);
    let mut width = lane;
    while width < 64 {
        value |= value << width;
        width *= 2;
    }
    Some(value.rotate_right((word >> 16) & (lane - 1)))
}

pub(super) fn decode(pc: u64, bytes: &[u8]) -> Result<(Inst, usize), String> {
    if pc & 3 != 0 {
        return Err(format!("unaligned AArch64 instruction at {pc:#x}"));
    }
    let word = bytes
        .first_chunk::<4>()
        .map(|b| u32::from_le_bytes(*b))
        .ok_or_else(|| format!("truncated AArch64 instruction at {pc:#x}"))?;
    decode_word(pc, word)
        .map(|inst| (inst, 4))
        .ok_or_else(|| format!("unsupported AArch64 instruction {word:#010x} at {pc:#x}"))
}

fn decode_word(pc: u64, w: u32) -> Option<Inst> {
    use Op::*;
    use Operand::Imm;
    let bit = |n: u32| w & (1 << n) != 0;
    let field = |lo: u32, count: u32| (w >> lo) & ((1 << count) - 1);
    let reg = |lo| match field(lo, 5) {
        31 => ZR,
        n => Reg(n as u8),
    };
    let relative = |lo, count| pc.wrapping_add(signed(field(lo, count).into(), count) << 2);
    let mut bits = if bit(31) { 64 } else { 32 };
    let mut rd = reg(0);
    let mut rn = reg(5);
    let rm = reg(16);
    let cond = Condition::decode(field(12, 4) as u8);
    let kind = field(29, 2) as u8;
    let shift = field(22, 2) as u8;
    let amount = field(10, 6);
    let op = if w == 0xd503_201f {
        Nop
    } else if w == 0xd400_0001 {
        Svc
    } else if w & 0x7c00_0000 == 0x1400_0000 {
        // B / BL
        Branch {
            target: Imm(relative(0, 26)),
            cond: Condition::ALWAYS,
            link: bit(31),
        }
    } else if matches!(w & 0xffff_fc1f, 0xd61f_0000 | 0xd63f_0000 | 0xd65f_0000) {
        // BR / BLR / RET
        Branch {
            target: Operand::Reg(rn),
            cond: Condition::ALWAYS,
            link: bit(21),
        }
    } else if w & 0xff00_0010 == 0x5400_0000 {
        Branch {
            target: Imm(relative(5, 19)),
            cond: Condition::decode(field(0, 4) as u8),
            link: false,
        }
    } else if w & 0x7e00_0000 == 0x3400_0000 {
        TestBranch {
            target: relative(5, 19),
            test: mask(bits),
            nonzero: bit(24),
        }
    } else if w & 0x7e00_0000 == 0x3600_0000 {
        let position = (field(31, 1) << 5) | field(19, 5);
        TestBranch {
            target: relative(5, 14),
            test: 1 << position,
            nonzero: bit(24),
        }
    } else if w & 0x1f00_0000 == 0x1000_0000 {
        // ADR / ADRP both write Xd. ADRP uses the instruction's 4 KiB page.
        bits = 64;
        let delta = signed(((field(5, 19) << 2) | field(29, 2)).into(), 21);
        Move(if bit(31) {
            (pc & !4095).wrapping_add(delta << 12)
        } else {
            pc.wrapping_add(delta)
        })
    } else if w & 0x1f80_0000 == 0x1280_0000 {
        let shift = field(21, 2) * 16;
        if shift >= bits {
            return None;
        }
        let value = u64::from(field(5, 16)) << shift;
        match kind {
            0 => Move(!value),
            2 => Move(value),
            3 => Keep {
                value,
                shift: shift as u8,
            },
            _ => return None,
        }
    } else if w & 0x1f80_0000 == 0x1100_0000 || w & 0x1f00_0000 == 0x0b00_0000 {
        // ADD[S] / SUB[S]. Immediate and extended forms allow SP as Rn
        // and as Rd unless S is set. Shifted registers always use ZR.
        if bit(28) || bit(21) {
            rn = Reg(field(5, 5) as u8);
            if !bit(29) {
                rd = Reg(field(0, 5) as u8);
            }
        }
        let rhs = if bit(28) {
            Imm(u64::from(field(10, 12)) << (12 * field(22, 1)))
        } else if bit(21) {
            if shift != 0 || field(10, 3) > 4 {
                return None;
            }
            Operand::extend(rm, field(13, 3) as u8, field(10, 3) as u8)
        } else {
            if shift == 3 || amount >= bits {
                return None;
            }
            Operand::shift(rm, shift, amount as u8)
        };
        // Fold subtraction into the immediate only when NZCV is preserved.
        match rhs {
            Imm(n) if !bit(29) => AddImm(if bit(30) { n.wrapping_neg() } else { n }),
            _ => Add {
                rhs,
                sub: bit(30),
                flags: bit(29),
            },
        }
    } else if w & 0x3fe0_0410 == 0x3a40_0000 {
        // CCMP / CCMN
        let rhs = if bit(11) {
            Imm(field(16, 5).into())
        } else {
            Operand::Reg(rm)
        };
        Compare {
            rhs,
            sub: bit(30),
            cond,
            fallback: field(0, 4) as u8,
        }
    } else if w & 0x3fe0_0800 == 0x1a80_0000 {
        Select {
            rm,
            cond,
            invert: bit(30),
            increment: bit(10),
        }
    } else if w & 0x1f80_0000 == 0x1200_0000 {
        if kind != 3 {
            rd = Reg(field(0, 5) as u8);
        }
        Logic {
            rhs: Imm(logical_imm(w, bits)?),
            kind,
            invert: false,
        }
    } else if w & 0x1f00_0000 == 0x0a00_0000 && amount < bits {
        if kind == 1 && rn == ZR && !bit(21) && amount == 0 {
            Copy(rm) // MOV (register) is an alias for ORR.
        } else {
            Logic {
                rhs: Operand::shift(rm, shift, amount as u8),
                kind,
                invert: bit(21),
            }
        }
    } else if w & 0x7f80_0000 == 0x5300_0000 {
        // UBFM, including LSL / LSR / UBFX aliases.
        let rotate = field(16, 6);
        if bit(22) != bit(31) || amount >= bits || rotate >= bits {
            return None;
        }
        Bitfield {
            rotate: rotate as u8,
            top: amount as u8,
        }
    } else if w & 0x7fe0_0000 == 0x1b00_0000 {
        Multiply {
            rm,
            ra: reg(10),
            sub: bit(15),
        }
    } else if w & 0xffe0_fc00 == 0x9bc0_7c00 {
        UMulH(rm)
    } else {
        rn = Reg(field(5, 5) as u8); // The memory base always allows SP.
        decode_memory(w, rd, rn, rm, reg(10))?
    };
    Some(Inst { op, rd, rn, bits })
}

fn decode_memory(w: u32, rt: Reg, base: Reg, rm: Reg, rt2: Reg) -> Option<Op> {
    use Index::*;
    use Operand::Imm;
    let load = w & (1 << 22) != 0;
    let scale = w >> 30;
    let (size, offset, index, pair) = if w & 0x7e00_0000 == 0x2800_0000 {
        // LDP / STP, signed offset scaled by the size of one register.
        let size = if scale == 2 { 8 } else { 4 };
        let index = match (w >> 23) & 3 {
            1 => Post,
            2 => Offset,
            3 => Pre,
            _ => return None,
        };
        if load && rt == rt2 {
            return None;
        }
        let delta = signed(u64::from(w >> 15), 7).wrapping_mul(size);
        (size as u8, Imm(delta), index, Some(rt2))
    } else if w & 0x3f80_0000 == 0x3900_0000 {
        let offset = u64::from((w >> 10) & 4095) << scale;
        (1 << scale, Imm(offset), Offset, None)
    } else if w & 0x3fa0_0000 == 0x3800_0000 {
        let index = match (w >> 10) & 3 {
            0 => Offset,
            1 => Post,
            3 => Pre,
            _ => return None,
        };
        (1 << scale, Imm(signed(u64::from(w >> 12), 9)), index, None)
    } else if w & 0x3fa0_4c00 == 0x3820_4800 {
        let option = ((w >> 13) & 7) as u8;
        let shift = if w & 4096 != 0 { scale as u8 } else { 0 };
        (1 << scale, Operand::extend(rm, option, shift), Offset, None)
    } else {
        return None;
    };
    if index != Offset && (base == rt || Some(base) == pair) {
        // Overlapping writeback and data registers are unpredictable.
        return None;
    }
    Some(Op::Memory {
        load,
        size,
        offset,
        index,
        pair,
    })
}

// Bit i tells whether this condition holds for NZCV = i. Combine the
// individual flag masks at decode time, including the inverted conditions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Condition(u16);

impl Condition {
    const ALWAYS: Self = Self(u16::MAX);

    fn decode(code: u8) -> Self {
        const N: u16 = 0xff00;
        const Z: u16 = 0xf0f0;
        const C: u16 = 0xcccc;
        const V: u16 = 0xaaaa;
        let pass = match code >> 1 {
            0 => Z,
            1 => C,
            2 => N,
            3 => V,
            4 => C & !Z,
            5 => !(N ^ V),
            6 => !Z & !(N ^ V),
            _ => return Self::ALWAYS, // AL and NV
        };
        Self(if code & 1 != 0 { !pass } else { pass })
    }

    fn matches(self, flags: u64) -> bool {
        self.0 & (1 << (flags & 15)) != 0
    }
}

fn nz(value: u64, bits: u32) -> u64 {
    ((value >> (bits - 1)) << 3) | (u64::from(value == 0) << 2)
}

fn arithmetic(a: u64, b: u64, bits: u32, sub: bool) -> (u64, u64) {
    let a = a & mask(bits);
    let b = b & mask(bits);
    let result = if sub {
        a.wrapping_sub(b)
    } else {
        a.wrapping_add(b)
    } & mask(bits);
    let carry = if sub { a >= b } else { result < a };
    let overflow = (a ^ result) & if sub { a ^ b } else { !(a ^ b) };
    let flags = nz(result, bits) | (u64::from(carry) << 1) | (overflow >> (bits - 1));
    (result, flags)
}

impl Inst {
    pub(super) fn ends_block(&self) -> bool {
        matches!(self.op, Op::Svc | Op::Branch { .. } | Op::TestBranch { .. })
    }

    pub(super) fn execute(&self, cpu: &mut Cpu, mem: &mut Memory) -> Result<bool, String> {
        let Self { op, rd, rn, bits } = *self;
        let result = match op {
            Op::Nop => return Ok(false),
            Op::Svc => return Ok(true),
            Op::Branch { target, cond, link } => {
                if cond.matches(cpu.flags) {
                    let dest = target.read(cpu, 64); // BLR X30 reads the old link.
                    if link {
                        cpu.regs[30] = cpu.pc;
                    }
                    cpu.pc = dest;
                }
                return Ok(false);
            }
            Op::TestBranch {
                target,
                test,
                nonzero,
            } => {
                if (rd.get(cpu) & test != 0) == nonzero {
                    cpu.pc = target;
                }
                return Ok(false);
            }
            Op::Move(value) => value,
            Op::Copy(rm) => rm.get(cpu),
            Op::AddImm(n) => rn.get(cpu).wrapping_add(n),
            Op::Keep { value, shift } => (rd.get(cpu) & !(0xffff << shift)) | value,
            Op::Add { rhs, sub, flags } => {
                let (value, nzcv) = arithmetic(rn.get(cpu), rhs.read(cpu, bits), bits, sub);
                if flags {
                    cpu.flags = nzcv;
                }
                value
            }
            Op::Compare {
                rhs,
                sub,
                cond,
                fallback,
            } => {
                cpu.flags = if cond.matches(cpu.flags) {
                    arithmetic(rn.get(cpu), rhs.read(cpu, bits), bits, sub).1
                } else {
                    u64::from(fallback)
                };
                return Ok(false);
            }
            Op::Logic { rhs, kind, invert } => {
                let a = rn.get(cpu);
                let b = rhs.read(cpu, bits);
                let b = if invert { !b } else { b };
                match kind {
                    0 => a & b,
                    1 => a | b,
                    2 => a ^ b,
                    _ => {
                        let value = a & b & mask(bits);
                        cpu.flags = nz(value, bits);
                        value
                    }
                }
            }
            Op::Bitfield { rotate, top } => {
                let source = rn.get(cpu) & mask(u32::from(top) + 1);
                if rotate <= top {
                    source >> rotate
                } else {
                    source << (bits - u32::from(rotate))
                }
            }
            Op::Select {
                rm,
                cond,
                invert,
                increment,
            } => {
                if cond.matches(cpu.flags) {
                    rn.get(cpu)
                } else {
                    let other = rm.get(cpu);
                    (if invert { !other } else { other }).wrapping_add(increment.into())
                }
            }
            Op::Multiply { rm, ra, sub } => {
                let product = rn.get(cpu).wrapping_mul(rm.get(cpu));
                if sub {
                    ra.get(cpu).wrapping_sub(product)
                } else {
                    ra.get(cpu).wrapping_add(product)
                }
            }
            Op::UMulH(rm) => ((u128::from(rn.get(cpu)) * u128::from(rm.get(cpu))) >> 64) as u64,
            Op::Memory {
                load,
                size,
                offset,
                index,
                pair,
            } => {
                let size = usize::from(size);
                let base = rn.get(cpu);
                let adjusted = base.wrapping_add(offset.read(cpu, 64));
                let addr = if index == Index::Post { base } else { adjusted };
                if load {
                    let first = mem.load(addr, size)?;
                    if let Some(second) = pair {
                        second.put(cpu, mem.load(addr.wrapping_add(size as u64), size)?);
                    }
                    rd.put(cpu, first);
                } else {
                    mem.store(addr, size, rd.get(cpu))?;
                    if let Some(second) = pair {
                        mem.store(addr.wrapping_add(size as u64), size, second.get(cpu))?;
                    }
                }
                if index != Index::Offset {
                    rn.put(cpu, adjusted);
                }
                return Ok(false);
            }
        };
        // Every write to Wd also clears the upper half of Xd.
        rd.put(cpu, result & mask(bits));
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(cpu: &mut Cpu, mem: &mut Memory, word: u32) -> Result<bool, String> {
        let (inst, len) = decode(cpu.pc, &word.to_le_bytes())?;
        assert_eq!(len, 4);
        cpu.pc = cpu.pc.wrapping_add(4);
        inst.execute(cpu, mem)
    }

    #[test]
    fn flags_and_conditions_at_both_widths() {
        for bits in [32, 64] {
            let max = mask(bits);
            let min_signed = 1 << (bits - 1);
            assert_eq!(arithmetic(max, 1, bits, false), (0, 0b0110));
            assert_eq!(arithmetic(0, 1, bits, true), (max, 0b1000));
            assert_eq!(
                arithmetic(min_signed - 1, 1, bits, false),
                (min_signed, 0b1001)
            );
            assert_eq!(
                arithmetic(min_signed, 1, bits, true),
                (min_signed - 1, 0b0011)
            );
            let edge = [0, 1, min_signed - 1, min_signed, max];
            for a in edge {
                for b in edge {
                    let (_, flags) = arithmetic(a, b, bits, true);
                    let x = signed(a, bits) as i64;
                    let y = signed(b, bits) as i64;
                    let difference = i128::from(x) - i128::from(y);
                    let limit = i128::from(min_signed);
                    let overflow = !(-limit..limit).contains(&difference);
                    let negative = difference & limit != 0;
                    let expected = [
                        a == b,
                        a != b,
                        a >= b,
                        a < b,
                        negative,
                        !negative,
                        overflow,
                        !overflow,
                        a > b,
                        a <= b,
                        x >= y,
                        x < y,
                        x > y,
                        x <= y,
                        true,
                        true,
                    ];
                    for (code, pass) in expected.into_iter().enumerate() {
                        assert_eq!(Condition::decode(code as u8).matches(flags), pass);
                    }
                }
            }
        }
    }

    #[test]
    fn all_conditions_for_every_ccmp_fallback() {
        // Conditional compares can produce any NZCV nibble, including
        // combinations that subtraction alone cannot generate.
        for flags in 0..16 {
            let n = flags & 8 != 0;
            let z = flags & 4 != 0;
            let c = flags & 2 != 0;
            let v = flags & 1 != 0;
            let expected = [
                z,
                !z,
                c,
                !c,
                n,
                !n,
                v,
                !v,
                c && !z,
                !c || z,
                n == v,
                n != v,
                !z && n == v,
                z || n != v,
                true,
                true,
            ];
            for (code, pass) in expected.into_iter().enumerate() {
                assert_eq!(Condition::decode(code as u8).matches(flags), pass);
            }
        }
    }

    #[test]
    fn simplified_operands_preserve_width_and_flags() {
        let mut cpu = Cpu {
            flags: 0xb,
            ..Cpu::default()
        };
        let mut mem = Memory::default();
        cpu.regs[2] = 17;
        for (sf, bits) in [(0, 32), (1 << 31, 64)] {
            for value in [0, 1, 0x1234_5678_8000_0001, u64::MAX] {
                cpu.regs[1] = value;
                for (op, sub) in [(0x1140_0420, false), (0x5140_0420, true)] {
                    step(&mut cpu, &mut mem, sf | op).unwrap(); // add/sub r0,r1,#1,lsl #12
                    assert_eq!(cpu.regs[0], arithmetic(value, 4096, bits, sub).0);
                }
                for shift in 0..4 {
                    // ORR r0,ZR,r1 with each shift type and amount zero.
                    step(&mut cpu, &mut mem, sf | 0x2a01_03e0 | (shift << 22)).unwrap();
                    assert_eq!(cpu.regs[0], value & mask(bits));
                    // EOR r0,r2,r1 still uses the ALU path.
                    step(&mut cpu, &mut mem, sf | 0x4a01_0040 | (shift << 22)).unwrap();
                    assert_eq!(cpu.regs[0], (17 ^ value) & mask(bits));
                }
                for op in [0x8b21_6040, 0x8b21_e040] {
                    // add x0,x2,x1,uxtx/sxtx
                    step(&mut cpu, &mut mem, op).unwrap();
                    assert_eq!(cpu.regs[0], value.wrapping_add(17));
                }
                assert_eq!(cpu.flags, 0xb);
            }
        }
    }

    #[test]
    fn sp_zero_register_and_conditional_compare() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        cpu.regs[31] = 0x3000;
        step(&mut cpu, &mut mem, 0xd101_c3ff).unwrap(); // sub sp,sp,#112
        step(&mut cpu, &mut mem, 0x9100_23e1).unwrap(); // add x1,sp,#8
        assert_eq!(cpu.regs[1], 0x3000 - 112 + 8);
        step(&mut cpu, &mut mem, 0xaa1f_03e1).unwrap(); // mov x1,xzr
        assert_eq!(cpu.regs[1], 0);
        for (byte, in_word) in [(9, 0), (13, 0), (14, 1), (32, 0), (65, 1)] {
            cpu.regs[12] = 0xffff_ffff_0000_0000 | byte;
            step(&mut cpu, &mut mem, 0x5100_398d).unwrap(); // sub w13,w12,#14
            step(&mut cpu, &mut mem, 0x7100_819f).unwrap(); // cmp w12,#32
            step(&mut cpu, &mut mem, 0x3a45_19a2).unwrap(); // ccmn w13,#5,#2,ne
            step(&mut cpu, &mut mem, 0x1a9f_27ec).unwrap(); // cset w12,lo
            assert_eq!(cpu.regs[12], in_word);
        }
        assert_eq!(cpu.regs[31], 0x3000 - 112);
    }

    #[test]
    fn address_generation_calls_and_branch_width() {
        let mut cpu = Cpu {
            pc: 0x101_025c,
            ..Cpu::default()
        };
        let mut mem = Memory::default();
        step(&mut cpu, &mut mem, 0x10f7_f9b3).unwrap(); // adr x19,0x1000190
        assert_eq!(cpu.regs[19], 0x100_0190);
        step(&mut cpu, &mut mem, 0x90ff_ff93).unwrap(); // adrp x19,0x1000000
        assert_eq!(cpu.regs[19], 0x100_0000);
        step(&mut cpu, &mut mem, 0x97ff_ffff).unwrap(); // bl .-4
        assert_eq!((cpu.pc, cpu.regs[30]), (0x101_0260, 0x101_0268));
        step(&mut cpu, &mut mem, 0xd65f_03c0).unwrap(); // ret
        assert_eq!(cpu.pc, 0x101_0268);
        cpu.regs[9] = 1 << 63;
        step(&mut cpu, &mut mem, 0x35ff_ffc9).unwrap(); // cbnz w9,.-8
        assert_eq!(cpu.pc, 0x101_026c);
        step(&mut cpu, &mut mem, 0xb7ff_ffc9).unwrap(); // tbnz x9,#63,.-8
        assert_eq!(cpu.pc, 0x101_0264);
        assert!(step(&mut cpu, &mut mem, 0xd400_0001).unwrap());
    }

    #[test]
    fn pair_writeback_scaled_index_and_faults() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x2000, 32);
        cpu.regs[31] = 0x2020;
        cpu.regs[30] = 1234;
        cpu.regs[21] = u64::MAX;
        step(&mut cpu, &mut mem, 0xa9be_57fe).unwrap(); // stp x30,x21,[sp,#-32]!
        assert_eq!(cpu.regs[31], 0x2000);
        cpu.regs[20] = 0x2000;
        cpu.regs[23] = 1;
        cpu.regs[21] = 0;
        step(&mut cpu, &mut mem, 0xf877_7a95).unwrap(); // ldr x21,[x20,x23,lsl #3]
        assert_eq!(cpu.regs[21], u64::MAX);
        cpu.regs[30] = 0;
        step(&mut cpu, &mut mem, 0xa8c2_57fe).unwrap(); // ldp x30,x21,[sp],#32
        assert_eq!((cpu.regs[30], cpu.regs[31]), (1234, 0x2020));
        cpu.regs[31] = 0x2018;
        assert!(step(&mut cpu, &mut mem, 0xa8c2_57fe).is_err());
        assert_eq!((cpu.regs[30], cpu.regs[31]), (1234, 0x2018));
    }

    #[test]
    fn compiler_decimal_conversion() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        cpu.regs[9] = 10;
        for value in [0, 9, 10, 98765, u64::MAX] {
            cpu.regs[10] = value;
            for word in [
                0xb202_e7eb, // mov x11,#0xcccccccccccccccc
                0xf299_99ab, // movk x11,#0xcccd
                0x9bcb_7d4d, // umulh x13,x10,x11
                0xd343_fdad, // lsr x13,x13,#3
                0x1b09_a9ae, // msub w14,w13,w9,w10
                0x321c_05ce, // orr w14,w14,#0x30
            ] {
                assert!(!step(&mut cpu, &mut mem, word).unwrap());
            }
            assert_eq!(cpu.regs[13], value / 10);
            assert_eq!(cpu.regs[14], 48 + value % 10);
        }
    }

    #[test]
    fn reject_bad_encodings_and_mark_block_boundaries() {
        assert!(decode(0, &[0; 3]).is_err());
        assert!(decode(2, &0xd503_201fu32.to_le_bytes()).is_err());
        for word in [
            0,
            0xffff_ffff,
            0xd400_0021, // undefined or unsupported SVC
            0x52c0_0000,
            0x0b00_8000, // 32-bit shifts out of range
            0xb27f_ffff, // reserved logical immediate
            0xf840_8400, // ldr x0,[x0],#8, overlapping writeback
            0x3dc0_0000, // vector load
        ] {
            assert!(decode_word(0, word).is_none(), "{word:#010x}");
        }
        for word in [
            0x9400_0000,
            0x5400_0001,
            0xb400_0000,
            0xb700_0000,
            0xd65f_03c0,
            0xd400_0001,
        ] {
            assert!(decode_word(0, word).unwrap().ends_block());
        }
        assert!(!decode_word(0, 0xd503_201f).unwrap().ends_block());
    }
}
