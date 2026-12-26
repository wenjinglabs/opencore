// SPDX-License-Identifier: Apache-2.0
//! Lift straight-line x86-64 integer loops to the shared iteration IR.
use super::{Alu, Arg, Base, Inst, Op, Source, NO_INDEX};
use crate::runner::jit::ir::{
    self, Bin, Cmp, Expr, Input, Plan,
    Value::{self, Imm, Reg},
};

fn arg(v: Arg) -> Option<Value> {
    match v {
        Arg::Reg(r) => Some(Reg(r)),
        Arg::Imm(n) => Some(Imm(n as u64)),
        _ => None,
    }
}

fn source(src: Source) -> Value {
    match src {
        Source::Reg(r) => Reg(r),
        Source::Imm(n) => Imm(n as u64),
    }
}

// All expressions already truncate to the operand width. Preserve high bits
// for AL/AX writes, including when the expression reads the old destination.
fn put(ops: &mut Vec<ir::Op>, dst: u8, size: u8, expr: Expr) {
    if size < 4 {
        const LOW: u8 = 32;
        ops.push(ir::Op { dst: LOW, expr });
        ops.push(ir::Op {
            dst,
            expr: Expr::Binary(Bin::And, 8, Reg(dst), Imm(!super::mask(size))),
        });
        ops.push(ir::Op {
            dst,
            expr: Expr::Binary(Bin::Or, 8, Reg(dst), Reg(LOW)),
        });
    } else {
        ops.push(ir::Op { dst, expr });
    }
}

fn alu(op: Alu, size: u8, dst: u8, src: Value) -> Option<Expr> {
    let kind = match op {
        Alu::Add | Alu::Inc => Bin::Add,
        Alu::Sub | Alu::Dec => Bin::Sub,
        Alu::Xor if src == Reg(dst) => return Some(Expr::Copy(Imm(0))),
        Alu::Xor => Bin::Xor,
        Alu::Or => Bin::Or,
        Alu::And => Bin::And,
        _ => return None,
    };
    Some(Expr::Binary(kind, size, Reg(dst), src))
}

impl Inst {
    pub(in crate::runner) fn backedge(&self) -> Option<u64> {
        match self.0 {
            Op::Branch(5, target) => Some(target),
            _ => None,
        }
    }

    pub(in crate::runner) fn lift(start: u64, steps: &[(Self, u64)]) -> Option<Plan> {
        use Op::*;
        let ((branch, _), body) = steps.split_last()?;
        if branch.backedge()? != start {
            return None;
        }
        // Only consume flags from the adjacent producer. In particular, do
        // not infer a compare after an arbitrary intervening register write.
        let (left, right, body) = match body.split_last()? {
            ((Inst(Compare(8, reg, rhs, _)), _), rest) => (Reg(*reg), source(*rhs), rest),
            (
                (Inst(Binary(8, Alu::Inc | Alu::Dec | Alu::Add | Alu::Sub, Arg::Reg(reg), _)), _),
                _,
            ) => (Reg(*reg), Imm(0), body),
            _ => return None,
        };
        let mut ops = Vec::with_capacity(body.len());
        let mut input = None;
        let mut iter = body.iter();
        while let Some(&(Inst(op), _)) = iter.next() {
            match op {
                Load(size, dst, 1, addr) if ops.is_empty() && addr.shift == 0 => {
                    input = Some(Input {
                        base: match addr.base {
                            Base::Reg(r) => Reg(r),
                            Base::Zero => Imm(0),
                            Base::Rip => return None,
                        },
                        index: if addr.index == NO_INDEX {
                            Imm(0)
                        } else {
                            Reg(addr.index)
                        },
                        disp: addr.disp as u64,
                    });
                    put(&mut ops, dst, size, Expr::Byte);
                }
                NoFlags(size, kind, dst, rhs) => {
                    put(&mut ops, dst, size, alu(kind, size, dst, source(rhs))?);
                }
                Compare(size, r, rhs, _) => {
                    let &(Inst(SetReg(cc, dst)), _) = iter.next()? else {
                        return None;
                    };
                    let cmp = match cc {
                        2 => Cmp::Lt,
                        3 => Cmp::Ge,
                        4 => Cmp::Eq,
                        5 => Cmp::Ne,
                        6 => Cmp::Le,
                        7 => Cmp::Gt,
                        _ => return None,
                    };
                    put(
                        &mut ops,
                        dst,
                        1,
                        Expr::Compare(cmp, size, Reg(r), source(rhs)),
                    );
                }
                Binary(size, Alu::Test, Arg::Reg(a), Arg::Reg(b)) if a == b => {
                    let &(Inst(SetReg(cc, dst)), _) = iter.next()? else {
                        return None;
                    };
                    let cmp = match cc {
                        4 => Cmp::Eq,
                        5 => Cmp::Ne,
                        _ => return None,
                    };
                    put(&mut ops, dst, 1, Expr::Compare(cmp, size, Reg(a), Imm(0)));
                }
                Binary(size, kind, Arg::Reg(dst), rhs) => {
                    put(&mut ops, dst, size, alu(kind, size, dst, arg(rhs)?)?);
                }
                Copy(size, dst, from, r) => {
                    put(
                        &mut ops,
                        dst,
                        size,
                        Expr::Binary(Bin::And, from, Reg(r), Imm(super::mask(from))),
                    );
                }
                Nop => {}
                _ => return None,
            }
        }
        // CMP is symmetric for JNE. The common verifier will also check the
        // unique counter update, stable bound and address induction.
        for (reg, bound) in [(left, right), (right, left)] {
            let Reg(counter) = reg else { continue };
            for op in &ops {
                if op.dst == counter {
                    if let Expr::Binary(kind @ (Bin::Add | Bin::Sub), 8, src, Imm(1)) = op.expr {
                        if src == reg {
                            return Some(Plan {
                                ops,
                                input,
                                counter,
                                bound,
                                down: kind == Bin::Sub,
                            });
                        }
                    }
                }
            }
        }
        None
    }
}
