// SPDX-License-Identifier: Apache-2.0
use super::{Alu, Body, Error, Op, Reg, ACC, SEED};

const INIT: u32 = 0xaa02_03e3; // mov x3,x2
const NEXT: u32 = 0x9100_2000; // add x0,x0,#8
const DEC: u32 = 0xf100_0421; // subs x1,x1,#1
const RET: u32 = 0xd65f_03c0;
const LOAD: u32 = 0xf940_0000;
const STORE: u32 = 0xf900_0000;
const LOAD_POST: u32 = 0xf840_8400; // ldr Xt,[x0],#8
const STORE_POST: u32 = 0xf800_8400;
const REG_BITS: u32 = 0x001f_03ff;

// CBZ X1 skips the entire loop when count is zero.
fn guard(words: usize) -> u32 {
    0xb400_0001 | ((words as u32) << 5)
}
fn back(words: usize) -> u32 {
    0x5400_0001 | ((0u32.wrapping_sub(words as u32) & 0x7ffff) << 5) // b.ne
}
fn result(r: Reg) -> u32 {
    0xaa00_03e0 | (u32::from(r) << 16)
}

fn binary(kind: Alu) -> u32 {
    match kind {
        Alu::Add => 0x8b00_0000,
        Alu::Sub => 0xcb00_0000,
        Alu::Xor => 0xca00_0000,
        Alu::And => 0x8a00_0000,
        Alu::Or => 0xaa00_0000,
        Alu::Mul => 0x9b00_7c00,
    }
}

fn operation(word: u32, compiled: bool) -> Option<Op> {
    // Compiled loops carry the accumulator in x2. They have no separate seed
    // register, so x3 must not alias the logical accumulator.
    let reg = |n: u32| match ((n & 31) as Reg, compiled) {
        (SEED, true) => ACC,
        (ACC, true) => 0, // reserved, rejected by Body::push
        (r, _) => r,
    };
    let (d, n, m) = (reg(word), reg(word >> 5), reg(word >> 16));
    match word & !31 {
        LOAD => return Some(Op::Load(d)),
        STORE => return Some(Op::Store(d)),
        _ => {}
    }
    if word & !0x001f_001f == 0xaa00_03e0 {
        return Some(Op::Mov(d, m));
    }
    let opcode = word & !REG_BITS;
    if d == n && n == m {
        if opcode == 0x8b00_0400 {
            return Some(Op::Triple(d));
        } // add Xd,Xd,Xd,lsl #1
        if opcode & !(63 << 10) == 0x93c0_0000 {
            return Some(Op::Ror(d, ((word >> 10) & 63) as u8));
        }
    }
    let kind = [Alu::Add, Alu::Sub, Alu::Xor, Alu::And, Alu::Or, Alu::Mul]
        .into_iter()
        .find(|&kind| binary(kind) == opcode)?;
    if n == d {
        Some(Op::Binary(kind, d, m))
    } else if m == d && kind != Alu::Sub {
        Some(Op::Binary(kind, d, n))
    } else {
        None
    }
}

pub(super) fn decode(input: &[u8], body: &mut Body<'_>) -> Result<(), Error> {
    let (words, extra) = input.as_chunks::<4>();
    let len = words.len();
    let at = |i: usize| u32::from_le_bytes(words[i]);
    if !extra.is_empty() || len < 7 || at(len - 1) != RET {
        return Err(Error::MissingReturn);
    }
    let compiled = at(0) != INIT;
    let check = usize::from(!compiled);
    let first = check + 1;
    let jump = len - 3;
    if at(check) != guard(len - 2 - check) {
        return Err(Error::InvalidTarget { offset: check * 4 });
    }
    if at(jump) != back(jump - first) {
        return Err(Error::InvalidTarget { offset: jump * 4 });
    }
    if at(len - 2) != result(if compiled { SEED } else { ACC }) {
        return Err(Error::Unsupported {
            offset: (len - 2) * 4,
        });
    }
    // The compiler schedules SUBS after LDR. Every permitted body operation
    // preserves flags and exactly one post-index access advances the pointer.
    let end = if compiled {
        if at(first + 1) != DEC {
            return Err(Error::Unsupported {
                offset: (first + 1) * 4,
            });
        }
        jump
    } else {
        if at(jump - 2) != NEXT || at(jump - 1) != DEC {
            return Err(Error::Unsupported {
                offset: (jump - 2) * 4,
            });
        }
        jump - 2
    };
    let mut advanced = false;
    for i in first..end {
        if compiled && i == first + 1 {
            continue;
        }
        let offset = i * 4;
        let mut word = at(i);
        if compiled {
            let opcode = word & !31;
            if i == first && !matches!(opcode, LOAD | LOAD_POST) {
                return Err(Error::Unsupported { offset });
            }
            if advanced && matches!(opcode, LOAD | STORE | LOAD_POST | STORE_POST) {
                return Err(Error::Unsupported { offset });
            }
            if matches!(opcode, LOAD_POST | STORE_POST) {
                advanced = true;
                word = (word & 31) | if opcode == LOAD_POST { LOAD } else { STORE };
            }
        }
        let op = operation(word, compiled).ok_or(Error::Unsupported { offset })?;
        body.push(offset, op)?;
    }
    if compiled && !advanced {
        return Err(Error::Unsupported { offset: end * 4 });
    }
    Ok(())
}

pub(super) fn size(ops: &[Op]) -> usize {
    (ops.len() + 7) * 4
}

pub(super) fn emit(ops: &[Op], emit: &mut impl FnMut(&[u8])) {
    let mut put = |word: u32| emit(&word.to_le_bytes());
    let regs = |d: Reg, m: Reg| u32::from(d) | (u32::from(d) << 5) | (u32::from(m) << 16);
    put(INIT);
    put(guard(ops.len() + 4));
    for &op in ops {
        put(match op {
            Op::Load(d) => LOAD | u32::from(d),
            Op::Store(s) => STORE | u32::from(s),
            Op::Mov(d, s) => 0xaa00_03e0 | u32::from(d) | (u32::from(s) << 16),
            Op::Binary(kind, d, s) => binary(kind) | regs(d, s),
            Op::Triple(d) => 0x8b00_0400 | regs(d, d),
            Op::Ror(d, n) => 0x93c0_0000 | regs(d, d) | (u32::from(n) << 10),
        });
    }
    put(NEXT);
    put(DEC);
    put(back(ops.len() + 2));
    put(result(ACC));
    put(RET);
}
