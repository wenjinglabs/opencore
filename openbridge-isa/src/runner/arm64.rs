// SPDX-License-Identifier: Apache-2.0
//! AArch64 integer, scalar FP and SIMD subset. Decode PC-relative addresses, register 31 and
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
    ReadTp,
    WriteTp,
    Exclusive {
        status: Option<Reg>,
        size: u8,
    },
    ClearExclusive,
    VectorFill {
        lane: Operand,
        width: u8,
        full: bool,
    },
    FpMove,
    FpImmediate(u8),
    FpSign {
        negate: bool,
    },
    FpMoveFromInt,
    FpCompare {
        rm: Option<Reg>,
        cond: Condition,
        fallback: u8,
    },
    FpSelect(Reg, Condition),
    FpBinary {
        rm: Reg,
        kind: u8,
    },
    FpFused {
        rm: Reg,
        ra: Reg,
        sub: bool,
    },
    FpToInt {
        dst_bits: u32,
        unsigned: bool,
        vector: bool,
    },
    IntToFp {
        src_bits: u32,
        unsigned: bool,
        vector: bool,
    },
    InsertDouble {
        src_shift: u8,
        dst_shift: u8,
    },
    VectorLane {
        shift: u8,
        width: u8,
    },
    VectorMemory {
        load: bool,
        size: u8,
        offset: u64,
        index: Index,
        pair: Option<u8>,
    },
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
        kind: u8,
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
    ShiftReg(Reg, u8),
    Extract(Reg, u8),
    UDiv(Reg),
    SDiv(Reg),
    Rbit,
    Rev,
    Rev16,
    Clz,
    LongMultiply {
        rm: Reg,
        ra: Reg,
        signed: bool,
        sub: bool,
    },
    Memory {
        load: bool,
        sign_extend: bool,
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
    let op = if matches!(w, 0xd503_201f | 0xd503_3bbf | 0xd503_3fbf) {
        // NOP or DMB ISH/SY. Guest execution is single threaded.
        Nop
    } else if w == 0xd400_0001 {
        Svc
    } else if w & 0xffff_ffe0 == 0xd53b_d040 {
        bits = 64;
        ReadTp
    } else if w & 0xffff_ffe0 == 0xd51b_d040 {
        WriteTp
    } else if w & 0xffff_ffe0 == 0xd53b_00e0 {
        // DCZID_EL0.DZP: advertise that DC ZVA is unavailable.
        Move(1 << 4)
    } else if w & 0xffff_f0ff == 0xd503_305f {
        ClearExclusive
    } else if w & 0xbfff_7c00 == 0x885f_7c00 || w & 0xbfe0_7c00 == 0x8800_7c00 {
        // LDXR / LDAXR and STXR / STLXR, W and X forms.
        rn = Reg(field(5, 5) as u8);
        let status = if bit(22) {
            None
        } else {
            if rm == rn || rm == rd {
                return None;
            }
            Some(rm)
        };
        Exclusive {
            status,
            size: if bit(30) { 8 } else { 4 },
        }
    } else if w & 0xbfe0_fc00 == 0x0e00_0c00 {
        // DUP Vd, Rn. Only 128-bit vectors can contain two D lanes.
        let bytes = field(16, 5) as u8;
        if !matches!(bytes, 1 | 2 | 4 | 8) || bytes == 8 && !bit(30) {
            return None;
        }
        rd = Reg(field(0, 5) as u8);
        VectorFill {
            lane: Operand::Reg(rn),
            width: bytes * 8,
            full: bit(30),
        }
    } else if w & 0xbff8_fc00 == 0x2f00_e400 {
        // MOVI Dd or Vd.2D: each immediate bit expands to one byte.
        let imm = (field(16, 3) << 5) | field(5, 5);
        let lane = (0..8).fold(0u64, |value, i| {
            value | ((u64::from((imm >> i) & 1) * 255) << (8 * i))
        });
        rd = Reg(field(0, 5) as u8);
        VectorFill {
            lane: Imm(lane),
            width: 64,
            full: bit(30),
        }
    } else if matches!(w & 0xffff_fc00, 0x9e66_0000 | 0x1e26_0000) {
        // FMOV Xd, Dn or Wd, Sn.
        rn = Reg(field(5, 5) as u8);
        VectorLane {
            shift: 0,
            width: bits as u8,
        }
    } else if matches!(w & 0xffff_fc00, 0x9e67_0000 | 0x1e27_0000) {
        // FMOV Dd, Xn or Sd, Wn is a bitwise transfer.
        rd = Reg(field(0, 5) as u8);
        FpMoveFromInt
    } else if w & 0xffa0_0000 == 0x1f00_0000 {
        // FMADD / FMSUB: use a single rounding step.
        bits = if bit(22) { 64 } else { 32 };
        rd = Reg(field(0, 5) as u8);
        rn = Reg(field(5, 5) as u8);
        FpFused {
            rm: Reg(field(16, 5) as u8),
            ra: Reg(field(10, 5) as u8),
            sub: bit(15),
        }
    } else if w & 0xffa0_fc17 == 0x1e20_2000 {
        // FCMP register or #0.0; bit 3 selects zero and requires Rm=0.
        if bit(3) && field(16, 5) != 0 {
            return None;
        }
        bits = if bit(22) { 64 } else { 32 };
        rn = Reg(field(5, 5) as u8);
        FpCompare {
            rm: (!bit(3)).then_some(Reg(field(16, 5) as u8)),
            cond: Condition::ALWAYS,
            fallback: 0,
        }
    } else if w & 0xffa0_0c10 == 0x1e20_0400 {
        // FCCMP: if condition is false, use the provided NZCV bits.
        bits = if bit(22) { 64 } else { 32 };
        rn = Reg(field(5, 5) as u8);
        FpCompare {
            rm: Some(Reg(field(16, 5) as u8)),
            cond,
            fallback: field(0, 4) as u8,
        }
    } else if w & 0xffa0_0c00 == 0x1e20_0c00 {
        // FCSEL.
        bits = if bit(22) { 64 } else { 32 };
        rd = Reg(field(0, 5) as u8);
        rn = Reg(field(5, 5) as u8);
        FpSelect(Reg(field(16, 5) as u8), cond)
    } else if w & 0xffa0_cc00 == 0x1e20_0800 {
        // FMUL, FDIV, FADD, FSUB.
        bits = if bit(22) { 64 } else { 32 };
        rd = Reg(field(0, 5) as u8);
        rn = Reg(field(5, 5) as u8);
        FpBinary {
            rm: Reg(field(16, 5) as u8),
            kind: field(12, 2) as u8,
        }
    } else if matches!(w & 0xdfbf_fc00, 0x5ea1_b800 | 0x5e21_d800) {
        // Scalar SIMD FCVTZ[SU] or [SU]CVTF, same-width S or D registers.
        bits = if bit(22) { 64 } else { 32 };
        rd = Reg(field(0, 5) as u8);
        rn = Reg(field(5, 5) as u8);
        if bit(23) {
            FpToInt {
                dst_bits: bits,
                unsigned: bit(29),
                vector: true,
            }
        } else {
            IntToFp {
                src_bits: bits,
                unsigned: bit(29),
                vector: true,
            }
        }
    } else if w & 0x7fbe_fc00 == 0x1e38_0000 {
        // FCVTZS / FCVTZU (toward zero).
        let dst_bits = bits;
        bits = if bit(22) { 64 } else { 32 };
        rn = Reg(field(5, 5) as u8);
        FpToInt {
            dst_bits,
            unsigned: bit(16),
            vector: false,
        }
    } else if w & 0x7fbe_fc00 == 0x1e22_0000 {
        // SCVTF / UCVTF (integer, not fixed-point).
        let src_bits = bits;
        bits = if bit(22) { 64 } else { 32 };
        rd = Reg(field(0, 5) as u8);
        IntToFp {
            src_bits,
            unsigned: bit(16),
            vector: false,
        }
    } else if w & 0xffa0_1fe0 == 0x1e20_1000 {
        // FMOV floating-point immediate.
        bits = if bit(22) { 64 } else { 32 };
        rd = Reg(field(0, 5) as u8);
        FpImmediate(field(13, 8) as u8)
    } else if matches!(w & 0xffbf_fc00, 0x1e20_c000 | 0x1e21_4000) {
        // FABS / FNEG: modify the sign bit only.
        bits = if bit(22) { 64 } else { 32 };
        rd = Reg(field(0, 5) as u8);
        rn = Reg(field(5, 5) as u8);
        FpSign { negate: bit(16) }
    } else if w & 0xffbf_fc00 == 0x1e20_4000 {
        // FMOV Sd, Sn / Dd, Dn copies bits and clears high lanes.
        bits = if bit(22) { 64 } else { 32 };
        rd = Reg(field(0, 5) as u8);
        rn = Reg(field(5, 5) as u8);
        FpMove
    } else if w & 0xffef_bc00 == 0x6e08_0400 {
        // INS Vd.D[i], Vn.D[j]
        rd = Reg(field(0, 5) as u8);
        rn = Reg(field(5, 5) as u8);
        InsertDouble {
            src_shift: u8::from(bit(14)) * 64,
            dst_shift: u8::from(bit(20)) * 64,
        }
    } else if w & 0xbfe0_fc00 == 0x0e00_3c00 {
        // UMOV. The lowest set bit of imm5 encodes lane size.
        let imm = field(16, 5);
        let scale = imm.trailing_zeros();
        if scale > 3 || bit(30) != (scale == 3) {
            return None;
        }
        let width = 8 << scale;
        let lane = imm >> (scale + 1);
        bits = if bit(30) { 64 } else { 32 };
        rn = Reg(field(5, 5) as u8);
        VectorLane {
            shift: (lane * width) as u8,
            width: width as u8,
        }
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
    } else if w & 0x1f80_0000 == 0x1300_0000 && kind != 3 {
        // SBFM, BFM and UBFM, including shift and extension aliases.
        let rotate = field(16, 6);
        if bit(22) != bit(31) || amount >= bits || rotate >= bits {
            return None;
        }
        Bitfield {
            kind,
            rotate: rotate as u8,
            top: amount as u8,
        }
    } else if w & 0x7fa0_0000 == 0x1380_0000 && bit(22) == bit(31) && amount < bits {
        Extract(rm, amount as u8)
    } else if w & 0x7fe0_f000 == 0x1ac0_2000 {
        ShiftReg(rm, field(10, 2) as u8)
    } else if w & 0x7fe0_fc00 == 0x1ac0_0800 {
        UDiv(rm)
    } else if w & 0x7fe0_fc00 == 0x1ac0_0c00 {
        SDiv(rm)
    } else if w & 0x7fff_fc00 == 0x5ac0_0000 {
        Rbit
    } else if w & 0x7fff_fc00 == 0x5ac0_0400 {
        Rev16
    } else if matches!(w & 0xffff_fc00, 0x5ac0_0800 | 0xdac0_0c00) {
        Rev // REV Wd, Wn / REV Xd, Xn
    } else if w & 0x7fff_fc00 == 0x5ac0_1000 {
        Clz
    } else if w & 0xff60_0000 == 0x9b20_0000 {
        LongMultiply {
            rm,
            ra: reg(10),
            signed: !bit(23),
            sub: bit(15),
        }
    } else if w & 0x7fe0_0000 == 0x1b00_0000 {
        Multiply {
            rm,
            ra: reg(10),
            sub: bit(15),
        }
    } else if w & 0xffe0_fc00 == 0x9bc0_7c00 {
        UMulH(rm)
    } else if w & 0x3e00_0000 == 0x2c00_0000 || w & 0x3e00_0000 == 0x3c00_0000 {
        // SIMD registers have their own numbering: V31 is a real register.
        rd = Reg(field(0, 5) as u8);
        rn = Reg(field(5, 5) as u8);
        vector_memory(w)?
    } else {
        rn = Reg(field(5, 5) as u8); // The memory base always allows SP.
        let memory = decode_memory(w, rd, rn, rm, reg(10))?;
        if matches!(
            memory,
            Memory {
                sign_extend: true,
                ..
            }
        ) {
            bits = if bit(28) && bit(22) { 32 } else { 64 };
        }
        memory
    };
    Some(Inst { op, rd, rn, bits })
}

fn vector_memory(w: u32) -> Option<Op> {
    use Index::*;
    let scale = w >> 30;
    let load = w & (1 << 22) != 0;
    let (size, offset, index, pair) = if w & (1 << 28) == 0 {
        let other = ((w >> 10) & 31) as u8;
        if scale == 3 || (load && w as u8 & 31 == other) {
            return None;
        }
        let index = match (w >> 23) & 3 {
            1 => Post,
            2 => Offset,
            3 => Pre,
            _ => return None,
        };
        let size = 4 << scale;
        (
            size,
            signed(u64::from(w >> 15), 7).wrapping_mul(size),
            index,
            Some(other),
        )
    } else {
        let size = match (w >> 23) & 1 {
            0 => 1 << scale,
            _ if scale == 0 => 16,
            _ => return None,
        };
        if w & (1 << 24) != 0 {
            (size, u64::from((w >> 10) & 4095) * size, Offset, None)
        } else {
            if w & (1 << 21) != 0 {
                return None;
            }
            let index = match (w >> 10) & 3 {
                0 => Offset,
                1 => Post,
                3 => Pre,
                _ => return None,
            };
            (size, signed(u64::from(w >> 12), 9), index, None)
        }
    };
    Some(Op::VectorMemory {
        load,
        size: size as u8,
        offset,
        index,
        pair,
    })
}

fn decode_memory(w: u32, rt: Reg, base: Reg, rm: Reg, rt2: Reg) -> Option<Op> {
    use Index::*;
    use Operand::Imm;
    let scale = w >> 30;
    let pair_form = w & 0x3e00_0000 == 0x2800_0000;
    let signed_pair = pair_form && scale == 1;
    if pair_form && (scale == 3 || signed_pair && w & (1 << 22) == 0) {
        return None;
    }
    let sign_extend = signed_pair || w & (1 << 28) != 0 && w & (1 << 23) != 0;
    if sign_extend && (scale == 3 || scale == 2 && w & (1 << 22) != 0) {
        return None;
    }
    let load = sign_extend || w & (1 << 22) != 0;
    let (size, offset, index, pair) = if pair_form {
        // LDP / STP / LDPSW, signed offset scaled by one memory element.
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
    } else if w & 0x3f00_0000 == 0x3900_0000 {
        let offset = u64::from((w >> 10) & 4095) << scale;
        (1 << scale, Imm(offset), Offset, None)
    } else if w & 0x3f20_0000 == 0x3800_0000 {
        let index = match (w >> 10) & 3 {
            0 => Offset,
            1 => Post,
            3 => Pre,
            _ => return None,
        };
        (1 << scale, Imm(signed(u64::from(w >> 12), 9)), index, None)
    } else if w & 0x3f20_4c00 == 0x3820_4800 {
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
        sign_extend,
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
            Op::ReadTp => cpu.tp,
            Op::WriteTp => {
                cpu.tp = rd.get(cpu);
                return Ok(false);
            }
            Op::ClearExclusive => {
                cpu.exclusive = None;
                return Ok(false);
            }
            Op::Exclusive { status, size } => {
                let addr = rn.get(cpu);
                if addr & (u64::from(size) - 1) != 0 {
                    return Err(format!("unaligned exclusive access at {addr:#x}"));
                }
                if let Some(r) = status {
                    let matched = cpu.exclusive.take() == Some((addr, size));
                    if matched {
                        mem.store(addr, usize::from(size), rd.get(cpu))?;
                    }
                    r.put(cpu, u64::from(!matched));
                } else {
                    let value = mem.load(addr, usize::from(size))?;
                    rd.put(cpu, value);
                    cpu.exclusive = Some((addr, size));
                }
                return Ok(false);
            }
            Op::VectorFill { lane, width, full } => {
                let mask = mask(u32::from(width));
                let all = if full {
                    u128::MAX
                } else {
                    u128::from(u64::MAX)
                };
                let value = lane.read(cpu, 64) & mask;
                cpu.vectors[usize::from(rd.0)] = (all / u128::from(mask)) * u128::from(value);
                return Ok(false);
            }
            Op::FpSelect(rm, cond) => {
                let r = if cond.matches(cpu.flags) { rn } else { rm };
                cpu.vectors[usize::from(rd.0)] =
                    cpu.vectors[usize::from(r.0)] & u128::from(mask(bits));
                return Ok(false);
            }
            Op::FpCompare { rm, cond, fallback } => {
                if !cond.matches(cpu.flags) {
                    cpu.flags = u64::from(fallback);
                    return Ok(false);
                }
                let lhs = cpu.vectors[usize::from(rn.0)] as u64;
                let rhs = rm.map_or(0, |r| cpu.vectors[usize::from(r.0)] as u64);
                let order = if bits == 32 {
                    f32::from_bits(lhs as u32).partial_cmp(&f32::from_bits(rhs as u32))
                } else {
                    f64::from_bits(lhs).partial_cmp(&f64::from_bits(rhs))
                };
                cpu.flags = match order {
                    Some(std::cmp::Ordering::Less) => 0b1000,
                    Some(std::cmp::Ordering::Equal) => 0b0110,
                    Some(std::cmp::Ordering::Greater) => 0b0010,
                    None => 0b0011,
                };
                return Ok(false);
            }
            Op::FpFused { rm, ra, sub } => {
                let a = cpu.vectors[usize::from(rn.0)] as u64;
                let b = cpu.vectors[usize::from(rm.0)] as u64;
                let c = cpu.vectors[usize::from(ra.0)] as u64;
                let value = if bits == 32 {
                    let a = f32::from_bits(a as u32);
                    let b = f32::from_bits(b as u32);
                    let c = f32::from_bits(c as u32);
                    u64::from((if sub { -a } else { a }).mul_add(b, c).to_bits())
                } else {
                    let a = f64::from_bits(a);
                    let b = f64::from_bits(b);
                    let c = f64::from_bits(c);
                    (if sub { -a } else { a }).mul_add(b, c).to_bits()
                };
                cpu.vectors[usize::from(rd.0)] = u128::from(value);
                return Ok(false);
            }
            Op::FpBinary { rm, kind } => {
                let lhs = cpu.vectors[usize::from(rn.0)] as u64;
                let rhs = cpu.vectors[usize::from(rm.0)] as u64;
                macro_rules! arithmetic {
                    ($a:expr, $b:expr) => {{
                        let (a, b) = ($a, $b);
                        match kind {
                            0 => a * b,
                            1 => a / b,
                            2 => a + b,
                            _ => a - b,
                        }
                        .to_bits()
                    }};
                }
                let value = if bits == 32 {
                    u64::from(arithmetic!(
                        f32::from_bits(lhs as u32),
                        f32::from_bits(rhs as u32)
                    ))
                } else {
                    arithmetic!(f64::from_bits(lhs), f64::from_bits(rhs))
                };
                cpu.vectors[usize::from(rd.0)] = u128::from(value);
                return Ok(false);
            }
            Op::FpToInt {
                dst_bits,
                unsigned,
                vector,
            } => {
                let src = cpu.vectors[usize::from(rn.0)] as u64;
                let input = if bits == 32 {
                    f64::from(f32::from_bits(src as u32))
                } else {
                    f64::from_bits(src)
                };
                // Rust float-to-integer casts saturate, with NaN -> zero,
                // matching ARM's masked invalid result for FCVTZ[SU].
                let value = match (dst_bits, unsigned) {
                    (32, true) => u64::from(input as u32),
                    (32, false) => u64::from((input as i32) as u32),
                    (64, true) => input as u64,
                    _ => input as i64 as u64,
                };
                if vector {
                    cpu.vectors[usize::from(rd.0)] = u128::from(value);
                } else {
                    rd.put(cpu, value);
                }
                return Ok(false);
            }
            Op::IntToFp {
                src_bits,
                unsigned,
                vector,
            } => {
                let input = (if vector {
                    cpu.vectors[usize::from(rn.0)] as u64
                } else {
                    rn.get(cpu)
                }) & mask(src_bits);
                // Convert directly to target precision to avoid double rounding.
                let value = match (bits, unsigned) {
                    (32, true) => u64::from((input as f32).to_bits()),
                    (32, false) => u64::from(((signed(input, src_bits) as i64) as f32).to_bits()),
                    (64, true) => (input as f64).to_bits(),
                    _ => ((signed(input, src_bits) as i64) as f64).to_bits(),
                };
                cpu.vectors[usize::from(rd.0)] = u128::from(value);
                return Ok(false);
            }
            Op::FpMoveFromInt => {
                cpu.vectors[usize::from(rd.0)] = u128::from(rn.get(cpu) & mask(bits));
                return Ok(false);
            }
            Op::FpImmediate(imm) => {
                let exponent_bits = if bits == 32 { 8 } else { 11 };
                let fraction_bits = bits - exponent_bits - 1;
                let b = u64::from((imm >> 6) & 1);
                let exp = ((b ^ 1) << (exponent_bits - 1))
                    | ((mask(exponent_bits - 3) * b) << 2)
                    | u64::from((imm >> 4) & 3);
                let value = (u64::from(imm >> 7) << (bits - 1))
                    | (exp << fraction_bits)
                    | (u64::from(imm & 15) << (fraction_bits - 4));
                cpu.vectors[usize::from(rd.0)] = u128::from(value);
                return Ok(false);
            }
            Op::FpSign { negate } => {
                let value = cpu.vectors[usize::from(rn.0)] as u64 & mask(bits);
                let sign = 1 << (bits - 1);
                cpu.vectors[usize::from(rd.0)] =
                    u128::from(if negate { value ^ sign } else { value & !sign });
                return Ok(false);
            }
            Op::FpMove => {
                cpu.vectors[usize::from(rd.0)] =
                    cpu.vectors[usize::from(rn.0)] & u128::from(mask(bits));
                return Ok(false);
            }
            Op::InsertDouble {
                src_shift,
                dst_shift,
            } => {
                let value = (cpu.vectors[usize::from(rn.0)] >> src_shift) as u64;
                let dst = &mut cpu.vectors[usize::from(rd.0)];
                *dst = (*dst & !(u128::from(u64::MAX) << dst_shift))
                    | (u128::from(value) << dst_shift);
                return Ok(false);
            }
            Op::VectorLane { shift, width } => {
                (cpu.vectors[usize::from(rn.0)] >> shift) as u64 & mask(width.into())
            }
            Op::VectorMemory {
                load,
                size,
                offset,
                index,
                pair,
            } => {
                let base = rn.get(cpu);
                let adjusted = base.wrapping_add(offset);
                let addr = if index == Index::Post { base } else { adjusted };
                let size = usize::from(size);
                let len = if pair.is_some() { size * 2 } else { size };
                let regs = std::iter::once(rd.0).chain(pair);
                if load {
                    for (r, data) in regs.zip(mem.read(addr, len)?.chunks_exact(size)) {
                        let mut bytes = [0; 16];
                        bytes[..size].copy_from_slice(data);
                        cpu.vectors[usize::from(r)] = u128::from_le_bytes(bytes);
                    }
                } else {
                    cpu.exclusive = None;
                    for (r, data) in regs.zip(mem.writable(addr, len)?.chunks_exact_mut(size)) {
                        data.copy_from_slice(&cpu.vectors[usize::from(r)].to_le_bytes()[..size]);
                    }
                }
                if index != Index::Offset {
                    rn.put(cpu, adjusted);
                }
                return Ok(false);
            }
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
            Op::Bitfield { kind, rotate, top } => {
                let rotate = u32::from(rotate);
                let top = u32::from(top);
                let (start, width, shift) = if rotate <= top {
                    (rotate, top + 1 - rotate, 0)
                } else {
                    (0, top + 1, bits - rotate)
                };
                let field = (rn.get(cpu) >> start) & mask(width);
                match kind {
                    0 => signed(field, width) << shift,
                    1 => (rd.get(cpu) & !(mask(width) << shift)) | (field << shift),
                    _ => field << shift,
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
            Op::ShiftReg(rm, kind) => {
                let amount = (rm.get(cpu) as u8) & (bits as u8 - 1);
                Operand::shift(rn, kind, amount).read(cpu, bits)
            }
            Op::Extract(rm, shift) => {
                let pair = (u128::from(rn.get(cpu)) << bits) | u128::from(rm.get(cpu) & mask(bits));
                (pair >> shift) as u64
            }
            Op::UDiv(rm) => (rn.get(cpu) & mask(bits))
                .checked_div(rm.get(cpu) & mask(bits))
                .unwrap_or(0),
            Op::SDiv(rm) => {
                let dividend = signed(rn.get(cpu), bits) as i64;
                let divisor = signed(rm.get(cpu), bits) as i64;
                // AArch64 returns zero for /0 and wraps MIN / -1.
                if divisor == 0 {
                    0
                } else {
                    dividend.wrapping_div(divisor) as u64
                }
            }
            Op::Rev16 => {
                let x = rn.get(cpu);
                let lo = 0x00ff_00ff_00ff_00ff;
                ((x & lo) << 8) | ((x >> 8) & lo)
            }
            Op::Rev => rn.get(cpu).swap_bytes() >> (64 - bits),
            Op::Rbit => rn.get(cpu).reverse_bits() >> (64 - bits),
            Op::Clz => u64::from((rn.get(cpu) & mask(bits)).leading_zeros() - (64 - bits)),
            Op::LongMultiply {
                rm,
                ra,
                signed: is_signed,
                sub,
            } => {
                let extend = |r: Reg| {
                    if is_signed {
                        signed(r.get(cpu), 32)
                    } else {
                        r.get(cpu) & mask(32)
                    }
                };
                let product = extend(rn).wrapping_mul(extend(rm));
                if sub {
                    ra.get(cpu).wrapping_sub(product)
                } else {
                    ra.get(cpu).wrapping_add(product)
                }
            }
            Op::Memory {
                load,
                sign_extend,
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
                    let extend = |v| {
                        if sign_extend {
                            signed(v, size as u32 * 8) & mask(bits)
                        } else {
                            v
                        }
                    };
                    let first = extend(mem.load(addr, size)?);
                    if let Some(second) = pair {
                        second.put(cpu, extend(mem.load(addr.wrapping_add(size as u64), size)?));
                    }
                    rd.put(cpu, first);
                } else {
                    cpu.exclusive = None;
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
    fn thread_pointer_and_local_exclusive_monitor() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x2000, 16);
        cpu.regs[0] = 0x1234_5678_9abc_def0;
        step(&mut cpu, &mut mem, 0xd51b_d040).unwrap(); // msr tpidr_el0,x0
        step(&mut cpu, &mut mem, 0xd53b_d041).unwrap(); // mrs x1,tpidr_el0
        assert_eq!(cpu.regs[1], cpu.regs[0]);
        cpu.regs[8] = 0x2000;
        mem.store(0x2000, 4, 13).unwrap();
        const LOAD: u32 = 0x885f_fd0a; // ldaxr w10,[x8]
        const STORE: u32 = 0x880b_fd0a; // stlxr w11,w10,[x8]
        step(&mut cpu, &mut mem, LOAD).unwrap();
        assert_eq!(cpu.regs[10], 13);
        cpu.regs[10] = 42;
        step(&mut cpu, &mut mem, STORE).unwrap();
        assert_eq!((cpu.regs[11], mem.load(0x2000, 4).unwrap()), (0, 42));
        for clear in [0xd503_3f5f, 0xb900_011f] {
            // clrex, str wzr,[x8]
            step(&mut cpu, &mut mem, LOAD).unwrap();
            step(&mut cpu, &mut mem, clear).unwrap();
            cpu.regs[10] = 77;
            step(&mut cpu, &mut mem, STORE).unwrap();
            assert_eq!(cpu.regs[11], 1);
            assert_ne!(mem.load(0x2000, 4).unwrap(), 77);
        }
        cpu.regs[8] += 1;
        assert!(step(&mut cpu, &mut mem, LOAD).is_err());
    }

    #[test]
    fn fp_moves_immediate_and_conditional_flags() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        cpu.regs[31] = 0x4321;
        cpu.regs[1] = u64::MAX;
        cpu.vectors[31] = u128::MAX;
        step(&mut cpu, &mut mem, 0x1e27_003f).unwrap(); // fmov s31,w1
        assert_eq!(cpu.vectors[31], u128::from(u32::MAX));
        step(&mut cpu, &mut mem, 0x9e67_03ff).unwrap(); // fmov d31,xzr
        assert_eq!(cpu.vectors[31], 0);
        cpu.vectors[31] = u128::MAX;
        step(&mut cpu, &mut mem, 0x1e26_03ff).unwrap(); // fmov wzr,s31
        assert_eq!(cpu.regs[31], 0x4321);
        step(&mut cpu, &mut mem, 0x1e64_9000).unwrap(); // fmov d0,#10.0
        assert_eq!(cpu.vectors[0], u128::from(10.0f64.to_bits()));
        step(&mut cpu, &mut mem, 0x1e61_4000).unwrap(); // fneg d0,d0
        assert_eq!(cpu.vectors[0], u128::from((-10.0f64).to_bits()));
        step(&mut cpu, &mut mem, 0x1e60_c000).unwrap(); // fabs d0,d0
        assert_eq!(cpu.vectors[0], u128::from(10.0f64.to_bits()));
        cpu.vectors[1] = u128::from(f64::NAN.to_bits());
        step(&mut cpu, &mut mem, 0x1e61_2000).unwrap(); // fcmp d0,d1
        assert_eq!(cpu.flags, 0b0011);
        step(&mut cpu, &mut mem, 0x1e61_0405).unwrap(); // fccmp d0,d1,#5,eq
        assert_eq!(cpu.flags, 5);
        step(&mut cpu, &mut mem, 0x1e61_1c00).unwrap(); // fcsel d0,d0,d1,ne
        assert_eq!(cpu.vectors[0], cpu.vectors[1]);
        cpu.flags = 0;
        cpu.vectors[0] = u128::from(10.0f64.to_bits());
        step(&mut cpu, &mut mem, 0x1e61_1c00).unwrap();
        assert_eq!(cpu.vectors[0], u128::from(10.0f64.to_bits()));
    }

    #[test]
    fn fp_fused_and_saturating_conversions() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        // Separately rounded multiplication would produce 1.0.
        let eps = 2f64.powi(-27);
        cpu.vectors[1] = u128::from((1.0 + eps).to_bits());
        cpu.vectors[2] = u128::from((1.0 - eps).to_bits());
        cpu.vectors[3] = u128::from((-1.0f64).to_bits());
        cpu.flags = 0b1010;
        step(&mut cpu, &mut mem, 0x1f42_0c20).unwrap(); // fmadd d0,d1,d2,d3
        assert_eq!(cpu.vectors[0], u128::from((-2f64.powi(-54)).to_bits()));
        cpu.vectors[3] = u128::from(1.0f64.to_bits());
        step(&mut cpu, &mut mem, 0x1f42_8c20).unwrap(); // fmsub d0,d1,d2,d3
        assert_eq!(cpu.vectors[0], u128::from(2f64.powi(-54).to_bits()));
        for (input, expected) in [
            (f64::INFINITY, i64::MAX as u64),
            (f64::NEG_INFINITY, i64::MIN as u64),
            (f64::NAN, 0),
            (-1.75, -1i64 as u64),
        ] {
            cpu.vectors[31] = u128::from(input.to_bits());
            step(&mut cpu, &mut mem, 0x9e78_03e0).unwrap(); // fcvtzs x0,d31
            assert_eq!(cpu.regs[0], expected);
            cpu.vectors[0] = u128::from(input.to_bits());
            step(&mut cpu, &mut mem, 0x5ee1_b801).unwrap(); // fcvtzs d1,d0
            assert_eq!(cpu.vectors[1], u128::from(expected));
        }
        cpu.regs[1] = u64::MAX;
        step(&mut cpu, &mut mem, 0x9e63_0020).unwrap(); // ucvtf d0,x1
        assert_eq!(cpu.vectors[0], u128::from((u64::MAX as f64).to_bits()));
        assert_eq!(cpu.flags, 0b1010);
    }

    #[test]
    fn vector_constants_duplication_and_insertion() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::default();
        cpu.regs[1] = 0xabcd_1234_5678_9abc;
        step(&mut cpu, &mut mem, 0x6f07_e7ff).unwrap(); // movi v31.2d,#-1
        assert_eq!(cpu.vectors[31], u128::MAX);
        step(&mut cpu, &mut mem, 0x2f05_e4bf).unwrap(); // movi d31,byte mask 0xa5
        assert_eq!(cpu.vectors[31], 0xff00_ff00_00ff_00ff);
        step(&mut cpu, &mut mem, 0x4e08_0c22).unwrap(); // dup v2.2d,x1
        let lane = u128::from(cpu.regs[1]);
        assert_eq!(cpu.vectors[2], lane | (lane << 64));
        step(&mut cpu, &mut mem, 0x0e02_0c22).unwrap(); // dup v2.4h,w1
        assert_eq!(cpu.vectors[2], 0x9abc_9abc_9abc_9abc);
        cpu.vectors[1] = u128::MAX;
        step(&mut cpu, &mut mem, 0x9e67_0021).unwrap(); // fmov d1,x1
        assert_eq!(cpu.vectors[1], lane);
        step(&mut cpu, &mut mem, 0x6e18_0421).unwrap(); // mov v1.d[1],v1.d[0]
        assert_eq!(cpu.vectors[1], lane | (lane << 64));
        step(&mut cpu, &mut mem, 0x6e08_443f).unwrap(); // mov v31.d[0],v1.d[1]
        assert_eq!(cpu.vectors[31], lane);
        for invalid in [0x0e08_0c22, 0x4e00_0c20, 0x4e00_3c00] {
            assert!(decode_word(0, invalid).is_none());
        }
    }

    #[test]
    fn vector_lanes_pairs_and_writeback_bounds() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x2000, 32);
        cpu.regs[1] = 0x1a5;
        cpu.regs[31] = 0x2020;
        cpu.vectors[0] = u128::MAX;
        step(&mut cpu, &mut mem, 0x4e01_0c3f).unwrap(); // dup v31.16b,w1
        step(&mut cpu, &mut mem, 0x6f00_e400).unwrap(); // movi v0.2d,#0
        step(&mut cpu, &mut mem, 0xadbf_03ff).unwrap(); // stp q31,q0,[sp,#-32]!
        assert_eq!(cpu.regs[31], 0x2000);
        assert_eq!(mem.read(0x2000, 16).unwrap(), [0xa5; 16]);
        assert_eq!(mem.read(0x2010, 16).unwrap(), [0; 16]);
        assert!(step(&mut cpu, &mut mem, 0xadbf_03ff).is_err());
        assert_eq!(cpu.regs[31], 0x2000);
        step(&mut cpu, &mut mem, 0xacc1_0be1).unwrap(); // ldp q1,q2,[sp],#32
        assert_eq!(cpu.regs[31], 0x2020);
        assert_eq!(cpu.vectors[1], cpu.vectors[31]);
        cpu.vectors[31] = 7 << 64;
        step(&mut cpu, &mut mem, 0x4e18_3fe3).unwrap(); // mov x3,v31.d[1]
        assert_eq!(cpu.regs[3], 7);
    }

    #[test]
    fn sign_extending_loads_and_integer_widths() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x2000, 8);
        cpu.regs[0] = 0x2000;
        mem.store(0x2000, 4, 0x8000_8080).unwrap();
        for (w, value) in [
            (0x3980_0001, 0xffff_ffff_ffff_ff80), // ldrsb x1,[x0]
            (0x39c0_0001, 0x0000_0000_ffff_ff80), // ldrsb w1,[x0]
            (0x7980_0001, 0xffff_ffff_ffff_8080), // ldrsh x1,[x0]
            (0xb980_0001, 0xffff_ffff_8000_8080), // ldrsw x1,[x0]
        ] {
            step(&mut cpu, &mut mem, w).unwrap();
            assert_eq!(cpu.regs[1], value);
        }
        cpu.regs[0] = 0x1234_5678_8000_0001;
        cpu.regs[1] = 33;
        for (w, value) in [
            (0x1ac1_2002, 2),                             // lsl w2,w0,w1
            (0x1ac1_2802, 0xc000_0000),                   // asr w2,w0,w1
            (0x9340_7c02, 0xffff_ffff_8000_0001),         // sxtw x2,w0
            (0x1381_0402, 0x8000_0010),                   // extr w2,w0,w1,#1
            (0x9ba1_7c02, 0x8000_0001 * 33),              // umull x2,w0,w1
            (0x9b21_7c02, (-0x7fff_ffffi64 * 33) as u64), // smull x2,w0,w1
            (0x1ac1_0802, 0x8000_0001 / 33),              // udiv w2,w0,w1
            (0x1adf_0802, 0),                             // udiv w2,w0,wzr
            (0x5ac0_0402, 0x0080_0100),                   // rev16 w2,w0
            (0xdac0_0402, 0x3412_7856_0080_0100),         // rev16 x2,x0
            (0x5ac0_0802, 0x0100_0080),                   // rev w2,w0
            (0xdac0_0c02, 0x0100_0080_7856_3412),         // rev x2,x0
            (0x5ac0_1022, 26),                            // clz w2,w1
            (0x5ac0_0022, 0x8400_0000),                   // rbit w2,w1
        ] {
            step(&mut cpu, &mut mem, w).unwrap();
            assert_eq!(cpu.regs[2], value, "{w:#x}");
        }
        cpu.regs[2] = 0xaaaa_aaaa;
        step(&mut cpu, &mut mem, 0x3318_1c22).unwrap(); // bfi w2,w1,#8,#8
        assert_eq!(cpu.regs[2], 0xaaaa_21aa);
    }

    #[test]
    fn signed_pairs_scale_extend_both_words_and_write_back() {
        let mut cpu = Cpu::default();
        let mut mem = Memory::for_test(0x2000, 16);
        mem.store(0x2004, 4, 0x8000_0000).unwrap();
        mem.store(0x2008, 4, 0xffff_ffff).unwrap();
        // ldpsw x1,x2,[x0,#4]{!}; ldpsw x1,x2,[x0],#-4
        for (word, base, after) in [
            (0x6940_8801, 0x2000, 0x2000),
            (0x69c0_8801, 0x2000, 0x2004),
            (0x68ff_8801, 0x2004, 0x2000),
        ] {
            cpu.regs[0] = base;
            step(&mut cpu, &mut mem, word).unwrap();
            assert_eq!(cpu.regs[..3], [after, 0xffff_ffff_8000_0000, u64::MAX]);
        }
        assert!(decode_word(0, 0x6900_8801).is_none()); // no STPSW
        assert!(decode_word(0, 0xe940_8801).is_none()); // reserved pair size
        assert!(decode_word(0, 0x69c0_8800).is_none()); // overlapping writeback
        assert!(decode_word(0, 0x6940_8401).is_none()); // overlapping targets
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
            0x7dc0_0000, // reserved vector load size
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
