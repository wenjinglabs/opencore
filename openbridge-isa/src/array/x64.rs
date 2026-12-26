// SPDX-License-Identifier: Apache-2.0
use super::{Alu, Body, Error, Op, Reg, ACC, SEED};

// System V. Keep the count in RSI and the cursor in RDI for the whole loop.
const ENTRY: &[u8] = &[0x48, 0x89, 0xd0, 0x48, 0x85, 0xf6]; // mov rax,rdx / test rsi,rsi
const STEP: &[u8] = &[0x48, 0x83, 0xc7, 8, 0x48, 0xff, 0xce]; // add rdi,8 / dec rsi
const INC_INDEX: &[u8] = &[0x48, 0xff, 0xc1, 0x48, 0x39, 0xce];
const ADD_INDEX: &[u8] = &[0x48, 0x83, 0xc1, 1, 0x48, 0x39, 0xce];
const ALIGN_NOP: &[u8] = &[0x66, 0x0f, 0x1f, 0x44, 0, 0];

fn logical(r: u8) -> Option<Reg> {
    match r {
        0 => Some(ACC),
        2 => Some(SEED),
        1 => Some(4),
        8..=11 => Some(r - 3),
        _ => None,
    }
}

fn physical(r: Reg) -> u8 {
    match r {
        ACC => 0,
        SEED => 2,
        4 => 1,
        5..=8 => r + 3,
        _ => unreachable!(),
    }
}

fn direct(code: &[u8]) -> Option<(Op, usize)> {
    let [rex @ 0x48..=0x4f, opcode, byte, rest @ ..] = code else {
        return None;
    };
    let reg = |b: u8| logical(((b >> 3) & 7) | ((rex & 4) << 1));
    let rm = |b: u8| logical((b & 7) | ((rex & 1) << 3));
    if *opcode == 0x8d {
        // lea D, [D + D * 2]
        let d = reg(*byte)?;
        if code.starts_with(&triple(physical(d))) {
            return Some((Op::Triple(d), 4));
        }
        return None;
    }
    if rex & 2 != 0 {
        return None;
    } // No SIB index in any other encoding.
    if byte & 0xc7 == 7 && rex & 1 == 0 {
        let r = reg(*byte)?;
        return match opcode {
            0x8b => Some((Op::Load(r), 3)),
            0x89 => Some((Op::Store(r), 3)),
            _ => None,
        };
    }
    if *opcode == 0x0f && *byte == 0xaf {
        let m = *rest.first()?;
        if m & 0xc0 != 0xc0 {
            return None;
        }
        return Some((Op::Binary(Alu::Mul, reg(m)?, rm(m)?), 4));
    }
    if byte & 0xc0 != 0xc0 {
        return None;
    }
    let d = rm(*byte)?;
    if byte & 0xf8 == 0xc8 && rex & 4 == 0 {
        match opcode {
            0xd1 => return Some((Op::Ror(d, 1), 3)),
            0xc1 => return Some((Op::Ror(d, rest.first().copied().filter(|n| *n < 64)?), 4)),
            _ => {}
        }
    }
    let s = reg(*byte)?;
    let kind = match opcode {
        0x89 => return Some((Op::Mov(d, s), 3)),
        0x01 => Alu::Add,
        0x29 => Alu::Sub,
        0x31 => Alu::Xor,
        0x21 => Alu::And,
        0x09 => Alu::Or,
        _ => return None,
    };
    Some((Op::Binary(kind, d, s), 3))
}

// Indexed compiler form. RCX is the index. RDX now holds a temporary (X5)
// distinct from the synthetic memory operand in X4.
fn indexed(code: &[u8], offset: usize, body: &mut Body<'_>) -> Result<usize, Error> {
    let first = body.len == 0;
    let mut push = |op| body.push(offset, op);
    match code {
        [0x48, op @ (0x03 | 0x33), 0x04, 0xcf, ..] => {
            push(Op::Load(4))?;
            push(Op::Binary(
                if *op == 3 { Alu::Add } else { Alu::Xor },
                ACC,
                4,
            ))?;
            Ok(4)
        }
        [0x48, 0x0f, 0xaf, 0x04, 0xcf, ..] => {
            push(Op::Load(4))?;
            push(Op::Binary(Alu::Mul, ACC, 4))?;
            Ok(5)
        }
        [0x48, 0x01, 0x04, 0xcf] if first => {
            push(Op::Load(4))?;
            push(Op::Binary(Alu::Add, 4, ACC))?;
            push(Op::Store(4))?;
            Ok(4)
        }
        [0x48, 0x89, 0x04, 0xcf, ..] => {
            push(Op::Store(ACC))?;
            Ok(4)
        }
        [0x48, 0x8b, 0x14, 0xcf, ..] => {
            push(Op::Load(5))?;
            Ok(4)
        }
        [0x48, 0x8d, 0x14, 0x52, ..] => {
            push(Op::Triple(5))?;
            Ok(4)
        }
        [0x48, 0x01, 0xc2, ..] => {
            push(Op::Binary(Alu::Add, 5, ACC))?;
            Ok(3)
        }
        [0x48, 0x89, 0x14, 0xcf, ..] => {
            push(Op::Store(5))?;
            Ok(4)
        }
        _ => Err(Error::Unsupported { offset }),
    }
}

fn rel32(bytes: [u8; 4]) -> i64 {
    i64::from(i32::from_le_bytes(bytes))
}

pub(super) fn decode(input: &[u8], body: &mut Body<'_>) -> Result<(), Error> {
    let code = input
        .strip_prefix(ENTRY)
        .ok_or(Error::Unsupported { offset: 0 })?;
    let (forward, rest) = match code {
        [0x74, d, rest @ ..] => (i64::from(*d as i8), rest),
        [0x0f, 0x84, a, b, c, d, rest @ ..] => (rel32([*a, *b, *c, *d]), rest),
        _ => {
            return Err(Error::Unsupported {
                offset: ENTRY.len(),
            })
        }
    };
    if rest.last() != Some(&0xc3) {
        return Err(Error::MissingReturn);
    }
    if forward != rest.len() as i64 - 1 {
        return Err(Error::InvalidTarget {
            offset: ENTRY.len(),
        });
    }
    let use_index = rest.starts_with(&[0x31, 0xc9]);
    let loop_code = if use_index {
        let code = &rest[2..];
        code.strip_prefix(ALIGN_NOP).unwrap_or(code)
    } else {
        rest
    };
    let (back, before_jump, jump_len) = match loop_code {
        [tail @ .., 0x0f, 0x85, a, b, c, d, 0xc3] => (rel32([*a, *b, *c, *d]), tail, 6),
        [tail @ .., 0x75, d, 0xc3] => (i64::from(*d as i8), tail, 2),
        _ => {
            return Err(Error::Unsupported {
                offset: input.len() - 1,
            })
        }
    };
    let jump_at = input.len() - 1 - jump_len;
    if back != 1 - loop_code.len() as i64 {
        return Err(Error::InvalidTarget { offset: jump_at });
    }
    let mut code = if use_index {
        before_jump
            .strip_suffix(INC_INDEX)
            .or_else(|| before_jump.strip_suffix(ADD_INDEX))
    } else {
        before_jump.strip_suffix(STEP)
    }
    .ok_or(Error::Unsupported { offset: jump_at })?;
    let mut offset = input.len() - loop_code.len();
    while !code.is_empty() {
        let width = if use_index {
            indexed(code, offset, body)?
        } else {
            let (op, width) = direct(code).ok_or(Error::Unsupported { offset })?;
            body.push(offset, op)?;
            width
        };
        code = &code[width..];
        offset += width;
    }
    Ok(())
}

fn rex(reg: u8, rm: u8) -> u8 {
    0x48 | ((reg >> 3) << 2) | (rm >> 3)
}
fn rr(reg: u8, rm: u8) -> u8 {
    0xc0 | ((reg & 7) << 3) | (rm & 7)
}
fn triple(r: u8) -> [u8; 4] {
    [
        if r < 8 { 0x48 } else { 0x4f },
        0x8d,
        4 | ((r & 7) << 3),
        0x40 | ((r & 7) << 3) | (r & 7),
    ]
}

fn emit_op(op: Op, emit: &mut impl FnMut(&[u8])) {
    match op {
        Op::Load(r) | Op::Store(r) => {
            let r = physical(r);
            emit(&[
                rex(r, 7),
                if matches!(op, Op::Load(_)) {
                    0x8b
                } else {
                    0x89
                },
                ((r & 7) << 3) | 7,
            ]);
        }
        Op::Triple(d) => emit(&triple(physical(d))),
        Op::Ror(d, n) => {
            let d = physical(d);
            if n == 1 {
                emit(&[rex(0, d), 0xd1, rr(1, d)]);
            } else {
                emit(&[rex(0, d), 0xc1, rr(1, d), n]);
            }
        }
        Op::Binary(Alu::Mul, d, s) => {
            let (d, s) = (physical(d), physical(s));
            emit(&[rex(d, s), 0x0f, 0xaf, rr(d, s)]);
        }
        Op::Binary(_, d, s) | Op::Mov(d, s) => {
            let (d, s) = (physical(d), physical(s));
            let opcode = match op {
                Op::Mov(..) => 0x89,
                Op::Binary(Alu::Add, ..) => 0x01,
                Op::Binary(Alu::Sub, ..) => 0x29,
                Op::Binary(Alu::Xor, ..) => 0x31,
                Op::Binary(Alu::And, ..) => 0x21,
                Op::Binary(Alu::Or, ..) => 0x09,
                _ => unreachable!(),
            };
            emit(&[rex(s, d), opcode, rr(s, d)]);
        }
    }
}

// Both displacements have the same magnitude. -128 fits rel8, +128 does not.
pub(super) fn layout(ops: &[Op]) -> (usize, i32) {
    let mut bytes = STEP.len();
    for &op in ops {
        emit_op(op, &mut |part| bytes += part.len());
    }
    let gap = bytes + if bytes + 2 <= 128 { 2 } else { 6 };
    let guard = if gap <= 127 { 2 } else { 6 };
    (ENTRY.len() + guard + gap + 1, gap as i32)
}

pub(super) fn emit(ops: &[Op], gap: i32, emit: &mut impl FnMut(&[u8])) {
    emit(ENTRY);
    if gap <= 127 {
        emit(&[0x74, gap as u8]);
    } else {
        emit(&[0x0f, 0x84]);
        emit(&gap.to_le_bytes());
    }
    for &op in ops {
        emit_op(op, emit);
    }
    emit(STEP);
    if gap <= 128 {
        emit(&[0x75, (-gap) as u8]);
    } else {
        emit(&[0x0f, 0x85]);
        emit(&(-gap).to_le_bytes());
    }
    emit(&[0xc3]);
}
