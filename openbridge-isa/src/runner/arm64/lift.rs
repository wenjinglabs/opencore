// SPDX-License-Identifier: Apache-2.0
//! Translate a counted loop with no live-in flags. The interpreter executes
//! its last iteration, including the final update of NZCV.
use super::{mask, Condition, Index, Inst, Op, Operand, Reg, ZR};
use crate::runner::jit::ir::{self, Bin, Cmp, Expr, Input, Plan, Value, Value::Imm};

const PRED: u8 = 32;
const TMP: u8 = 33;

fn value(reg: Reg) -> Option<Value> {
    match reg {
        ZR => Some(Imm(0)),
        Reg(31) => None, // SP
        Reg(n) => Some(Value::Reg(n)),
    }
}

fn operand(rhs: Operand) -> Option<Value> {
    match rhs {
        Operand::Imm(n) => Some(Imm(n)),
        Operand::Reg(r) => value(r),
        _ => None,
    }
}

// Materialize the required predicate at the flag producer, before either
// operand can be overwritten. A conditional compare consumes the preceding
// predicate and produces a new one. Decline multiple distinct uses of NZCV.
fn predicates(body: &[(Inst, u64)]) -> Option<Vec<Option<Condition>>> {
    let mut result = vec![None; body.len()];
    let mut needed = None;
    for (&(inst, _), out) in body.iter().zip(&mut result).rev() {
        if matches!(inst.op, Op::Add { flags: true, .. } | Op::Compare { .. }) {
            *out = needed.take();
        }
        let cond = match inst.op {
            // CINC and CSET add one if the encoded condition is false.
            Op::Select {
                rm,
                cond,
                increment: true,
                ..
            } if inst.rn == rm => Condition(!cond.0),
            Op::Select { cond, .. } | Op::Compare { cond, .. } => cond,
            _ => continue,
        };
        if needed.replace(cond).is_some_and(|old| old != cond) {
            return None;
        }
    }
    needed.is_none().then_some(result)
}

fn test(cond: Condition, sub: bool, width: u8, lhs: Value, rhs: Value) -> Option<Expr> {
    let cmp = [
        (0, Cmp::Eq),
        (1, Cmp::Ne),
        (2, Cmp::Ge),
        (3, Cmp::Lt),
        (8, Cmp::Gt),
        (9, Cmp::Le),
    ]
    .into_iter()
    .find(|&(code, _)| Condition::decode(code) == cond)?
    .1;
    if sub {
        return Some(Expr::Compare(cmp, width, lhs, rhs));
    }
    // CMN/CCMN with an immediate: x + n wraps to zero at -n and has
    // unsigned carry exactly when x > ~n, at the instruction width.
    let Imm(n) = rhs else { return None };
    let (cmp, limit) = match cmp {
        Cmp::Eq | Cmp::Ne => (cmp, n.wrapping_neg()),
        Cmp::Ge => (Cmp::Gt, !n),
        Cmp::Lt => (Cmp::Le, !n),
        _ => return None,
    };
    Some(Expr::Compare(
        cmp,
        width,
        lhs,
        Imm(limit & mask(u32::from(width) * 8)),
    ))
}

// Identify the backedge's comparison at the point it executes. The common
// verifier checks uniqueness of the update and invariance of the bound.
fn induction(ops: &[ir::Op], rd: Reg, lhs: Value, rhs: Value) -> Option<(u8, Value, bool)> {
    if rd != ZR {
        // SUBS Xn, Xn, #1
        return (lhs == Value::Reg(rd.0) && rhs == Imm(1)).then_some((rd.0, Imm(0), true));
    }
    // CMP after a full-width increment or decrement, in either order.
    for (counter, bound) in [(lhs, rhs), (rhs, lhs)] {
        let Value::Reg(n) = counter else { continue };
        if let Some(update) = ops.iter().find(|op| op.dst == n) {
            let Expr::Binary(bin @ (Bin::Add | Bin::Sub), 8, src, Imm(1)) = update.expr else {
                return None;
            };
            return (src == counter).then_some((n, bound, bin == Bin::Sub));
        }
    }
    None
}

impl Inst {
    pub(in crate::runner) fn backedge(&self) -> Option<u64> {
        match self.op {
            Op::Branch {
                target: Operand::Imm(pc),
                cond,
                link: false,
            } if cond == Condition::decode(1) => Some(pc),
            _ => None,
        }
    }

    pub(in crate::runner) fn lift(start: u64, steps: &[(Self, u64)]) -> Option<Plan> {
        let ((branch, _), body) = steps.split_last()?;
        if branch.backedge()? != start {
            return None;
        }
        let mut ops = Vec::<ir::Op>::with_capacity(body.len());
        let mut input = None;
        let mut exit = None;
        for (i, (&(Self { op, rd, rn, bits }, _), need)) in
            body.iter().zip(predicates(body)?).enumerate()
        {
            let width = (bits / 8) as u8;
            let lhs = value(rn)?;
            let dst = rd.0;
            let expr = match op {
                Op::Nop => continue,
                Op::Memory {
                    load: true,
                    sign_extend: false,
                    size: 8,
                    offset: Operand::Extend(index, 2 | 3, 3),
                    index: Index::Offset,
                    pair: None,
                } if input.is_some() => {
                    // The verifier proves the index fits in a byte before
                    // the load. UXTW and UXTX therefore address the same entry.
                    Expr::Table(lhs, value(index)?)
                }
                Op::Memory {
                    load,
                    sign_extend: false,
                    size: 1,
                    offset,
                    index,
                    pair: None,
                } => {
                    let (idx, disp) = match (index, offset) {
                        (Index::Post, Operand::Imm(1)) if load => (Imm(0), 0),
                        (Index::Offset, Operand::Imm(n)) => (Imm(0), n),
                        (Index::Offset, Operand::Reg(r)) => (value(r)?, 0),
                        _ => return None,
                    };
                    let address = Input {
                        base: lhs,
                        index: idx,
                        disp,
                    };
                    if !load {
                        // The native store targets the byte just read. Both
                        // address registers must still hold their entry values.
                        if input? != address
                            || ops.iter().any(|op| {
                                matches!(op.expr, Expr::StoreByte(_))
                                    || lhs == Value::Reg(op.dst)
                                    || idx == Value::Reg(op.dst)
                            })
                        {
                            return None;
                        }
                        ops.push(ir::Op {
                            dst: 47,
                            expr: Expr::StoreByte(value(rd)?),
                        });
                        continue;
                    }
                    if i != 0 || dst >= 31 {
                        return None;
                    }
                    input = Some(address);
                    ops.push(ir::Op {
                        dst,
                        expr: Expr::Byte,
                    });
                    if index == Index::Post {
                        ops.push(ir::Op {
                            dst: rn.0,
                            expr: Expr::Binary(Bin::Add, 8, lhs, Imm(1)),
                        });
                    }
                    continue;
                }
                Op::Move(n) => Expr::Copy(Imm(n & mask(bits))),
                Op::Copy(r) if bits == 64 => Expr::Copy(value(r)?),
                Op::Copy(r) => Expr::Binary(Bin::And, 4, value(r)?, Imm(mask(32))),
                Op::AddImm(n) => {
                    if (n as i64) < 0 {
                        Expr::Binary(Bin::Sub, width, lhs, Imm(n.wrapping_neg()))
                    } else {
                        Expr::Binary(Bin::Add, width, lhs, Imm(n))
                    }
                }
                Op::Add { rhs, sub, flags } => {
                    let rhs = operand(rhs)?;
                    if flags {
                        exit = if sub && bits == 64 {
                            induction(&ops, rd, lhs, rhs)
                        } else {
                            None
                        };
                        if let Some(cond) = need {
                            ops.push(ir::Op {
                                dst: PRED,
                                expr: test(cond, sub, width, lhs, rhs)?,
                            });
                        }
                        if rd == ZR {
                            continue;
                        }
                    }
                    Expr::Binary(if sub { Bin::Sub } else { Bin::Add }, width, lhs, rhs)
                }
                Op::Compare {
                    rhs, sub, fallback, ..
                } => {
                    exit = None;
                    if let Some(cond) = need {
                        let expr = test(cond, sub, width, lhs, operand(rhs)?)?;
                        ops.push(ir::Op { dst: TMP, expr });
                        let default = Imm(cond.matches(fallback.into()).into());
                        let expr = Expr::Select(Value::Reg(PRED), Value::Reg(TMP), default);
                        ops.push(ir::Op { dst: PRED, expr });
                    }
                    continue;
                }
                Op::Select {
                    rm,
                    increment: true,
                    invert: false,
                    ..
                } if rn == rm => Expr::Binary(Bin::Add, width, lhs, Value::Reg(PRED)),
                Op::Select {
                    rm,
                    increment: false,
                    invert: false,
                    ..
                } => {
                    let select = Expr::Select(Value::Reg(PRED), lhs, value(rm)?);
                    if bits == 32 {
                        ops.push(ir::Op {
                            dst: TMP,
                            expr: select,
                        });
                        Expr::Binary(Bin::And, 4, Value::Reg(TMP), Imm(mask(32)))
                    } else {
                        select
                    }
                }
                Op::Bitfield {
                    kind: 2,
                    rotate,
                    top: 31,
                } if bits == 32 && rotate != 0 => Expr::Shr32(lhs, rotate),
                Op::Bitfield {
                    kind: 2,
                    rotate,
                    top,
                } if bits == 32 && rotate == top + 1 => Expr::Shl32(lhs, 32 - rotate),
                Op::Logic {
                    rhs,
                    kind,
                    invert: false,
                } => {
                    let bin = match kind {
                        0 => Bin::And,
                        1 => Bin::Or,
                        2 => Bin::Xor,
                        _ => return None, // ANDS would also change NZCV.
                    };
                    // Shift into a temporary even when the old destination
                    // supplies either operand.
                    let rhs = match rhs {
                        Operand::Shift(r, kind @ (0 | 1), amount) if bits == 32 => {
                            let expr = if kind == 0 {
                                Expr::Shl32(value(r)?, amount)
                            } else {
                                Expr::Shr32(value(r)?, amount)
                            };
                            ops.push(ir::Op { dst: TMP, expr });
                            Value::Reg(TMP)
                        }
                        _ => operand(rhs)?,
                    };
                    Expr::Binary(bin, width, lhs, rhs)
                }
                _ => return None,
            };
            if dst >= 31 {
                return None;
            }
            // A later write must not change the values tested by B.NE.
            // SUBS itself writes the new counter and sets NZCV together.
            if !matches!(op, Op::Add { flags: true, .. })
                && exit.is_some_and(|(r, bound, _)| dst == r || Value::Reg(dst) == bound)
            {
                exit = None;
            }
            ops.push(ir::Op { dst, expr });
        }
        let (counter, bound, down) = exit?;
        Some(Plan {
            ops,
            input,
            counter,
            bound,
            down,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::arm64::decode_word;

    fn lift(body: &[u32]) -> Option<Plan> {
        let back = 0x5400_0001 | ((0u32.wrapping_sub(body.len() as u32) & 0x7ffff) << 5);
        let steps: Vec<_> = body
            .iter()
            .copied()
            .chain([back])
            .enumerate()
            .map(|(i, w)| {
                let pc = i as u64 * 4;
                (decode_word(pc, w).unwrap(), pc + 4)
            })
            .collect();
        Inst::lift(0, &steps).filter(Plan::valid)
    }

    #[test]
    fn unsigned_predicates_precede_clobbers_and_respect_fallback() {
        let p = lift(&[
            0x3840_156c, // ldrb w12,[x11],#1
            0x7100_299f, // cmp w12,#10
            0x5100_398c, // sub w12,w12,#14
            0x9a89_1529, // cinc x9,x9,eq
            0x7100_819f, // cmp w12,#32
            0x3a45_1982, // ccmn w12,#5,#2,ne
            0x1a9f_27ec, // cset w12,lo
            0xf100_0400, // subs x0,x0,#1
            0x2a0c_03ea, // mov w10,w12
        ])
        .unwrap();
        assert_eq!((p.counter, p.bound, p.down), (0, Imm(0), true));
        assert_eq!(p.input.unwrap().base, Value::Reg(11));
        assert_eq!(
            p.ops[2].expr,
            Expr::Compare(Cmp::Eq, 4, Value::Reg(12), Imm(10))
        );
        assert_eq!(p.ops[3].dst, 12);
        assert_eq!(
            p.ops[6].expr,
            Expr::Compare(Cmp::Le, 4, Value::Reg(12), Imm(0xffff_fffa))
        );
        // NZCV=2 has C set, so LO must be false on the fallback path.
        assert_eq!(
            p.ops[7].expr,
            Expr::Select(Value::Reg(PRED), Value::Reg(TMP), Imm(0))
        );
    }

    #[test]
    fn shifted_logic_and_guarded_table_preserve_aliases() {
        let body = [
            0x3868_6b09, // ldrb w9,[x24,x8]
            0x9100_0508, // add x8,x8,#1
            0xeb08_001f, // cmp x0,x8
            0x4a56_6129, // eor w9,w9,w22,lsr #24
            0xf869_5ae9, // ldr x9,[x23,w9,uxtw #3]
            0x4a16_2136, // eor w22,w9,w22,lsl #8
        ];
        let p = lift(&body).unwrap();
        assert_eq!(p.ops[2].expr, Expr::Shr32(Value::Reg(22), 24));
        assert_eq!(p.ops[4].expr, Expr::Table(Value::Reg(23), Value::Reg(9)));
        assert_eq!(p.ops[4].dst, 9);
        assert_eq!(p.ops[5].expr, Expr::Shl32(Value::Reg(22), 8));
        assert_eq!(p.ops[6].dst, 22);
        for (i, word) in [
            (3, 0x4a56_5d29), // LSR #23 leaves nine possible index bits
            (3, 0x4a96_6129), // ASR may set high bits
            (4, 0xf869_4ae9), // unscaled UXTW
            (4, 0xf869_5ac9), // table base x22 is modified
        ] {
            let mut changed = body;
            changed[i] = word;
            assert!(lift(&changed).is_none(), "{word:#x}");
        }
    }

    #[test]
    fn byte_transforms_store_the_selected_register_before_advancing() {
        for (offset, adjust) in [
            (0x5101_852a, 0x5100_812b), // subtract 'a', subtract 32
            (0x5101_052a, 0x1100_812b), // subtract 'A', add 32
        ] {
            let p = lift(&[
                0x3868_6a69, // ldrb w9,[x19,x8]
                offset,
                adjust,
                0x7100_695f, // cmp w10,#26
                0x1a89_3169, // csel w9,w11,w9,lo
                0x3828_6a69, // strb w9,[x19,x8]
                0x9100_0508, // add x8,x8,#1
                0xeb08_029f, // cmp x20,x8
            ])
            .unwrap();
            assert_eq!(p.ops[p.ops.len() - 2].expr, Expr::StoreByte(Value::Reg(9)));
            assert_eq!(p.ops.last().unwrap().dst, 8);
        }
        let p = lift(&[
            0x386a_6a6b, // ldrb w11,[x19,x10]
            0x6b08_017f, // cmp w11,w8
            0x1a8b_012b, // csel w11,w9,w11,eq
            0x382a_6a6b, // strb w11,[x19,x10]
            0x9100_054a, // add x10,x10,#1
            0xeb0a_029f, // cmp x20,x10
        ])
        .unwrap();
        assert_eq!(p.ops[p.ops.len() - 2].expr, Expr::StoreByte(Value::Reg(11)));
    }

    #[test]
    fn stores_require_the_original_address_and_a_single_byte() {
        const LOAD: u32 = 0x3868_6a69; // ldrb w9,[x19,x8]
        const STORE: u32 = 0x3828_6a69;
        const INC: u32 = 0x9100_0508;
        const CMP: u32 = 0xeb08_029f;
        assert!(lift(&[LOAD, STORE, INC, CMP]).is_some());
        for bad in [
            0x3828_6a49, // different base
            0x3829_6a69, // different index
            0x7828_6a69, // STRH
            0x3800_1669, // STRB with writeback
        ] {
            assert!(lift(&[LOAD, bad, INC, CMP]).is_none());
        }
        assert!(lift(&[STORE, INC, CMP]).is_none());
        assert!(lift(&[LOAD, STORE, STORE, INC, CMP]).is_none());
        assert!(lift(&[LOAD, INC, STORE, CMP]).is_none());
        assert!(lift(&[LOAD, STORE, CMP, INC]).is_none());
        assert!(lift(&[LOAD, STORE, INC, CMP, INC]).is_none());
        assert!(lift(&[LOAD, STORE, INC, CMP, 0x9100_0694]).is_none()); // bound changed

        // LDRB w9,[x19],#1 moves the base before STRB w9,[x19].
        assert!(lift(&[0x3840_1669, 0x3900_0269, 0xf100_0400]).is_none());
    }

    #[test]
    fn counted_loops_require_a_post_update_test_and_local_flags() {
        let p = lift(&[
            0x3868_6a69, // ldrb w9,[x19,x8]
            0x9100_0508, // add x8,x8,#1
            0xeb08_029f, // cmp x20,x8
        ])
        .unwrap();
        assert_eq!((p.counter, p.bound, p.down), (8, Value::Reg(20), false));
        assert_eq!(p.input.unwrap().index, Value::Reg(8));
        assert!(lift(&[0xd100_0400, 0xf100_001f]).is_some()); // sub; cmp x0,#0
        assert!(lift(&[0xf100_001f, 0xd100_0400]).is_none()); // update too late
        for first in [
            0x9a89_1529, // CINC using incoming flags
            0x7100_0400, // second write of the counter
            0x3840_1560, // LDRB into the counter
            0x3800_156c, // STRB
            0x9100_07ff, // ADD SP,SP,#1
        ] {
            assert!(lift(&[first, 0xf100_0400]).is_none(), "{first:#x}");
        }
        assert!(lift(&[0x7100_0400]).is_none()); // 32-bit counter
        assert!(lift(&[0xf100_0400, 0x7100_299f]).is_none()); // clobbered NZCV
    }
}
