// SPDX-License-Identifier: Apache-2.0
//! Lift straight-line x86-64 integer loops to the shared iteration IR.
use super::{Address, Alu, Arg, Base, Inst, Op, ShiftKind, Source, NO_INDEX};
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

fn address(addr: Address) -> Option<Input> {
    if addr.shift != 0 {
        return None;
    }
    Some(Input {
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
    })
}

fn changed(ops: &[ir::Op], input: Input) -> bool {
    ops.iter()
        .any(|op| Reg(op.dst) == input.base || Reg(op.dst) == input.index)
}

fn table(addr: Address) -> Option<Expr> {
    if addr.shift != 3 || addr.index == NO_INDEX {
        return None;
    }
    // The common verifier requires a fixed base and a proven byte index.
    let base = match addr.base {
        Base::Zero => Imm(addr.disp as u64),
        Base::Reg(r) if addr.disp == 0 => Reg(r),
        _ => return None,
    };
    Some(Expr::Table(base, Reg(addr.index)))
}

fn copy_reg(ops: &mut Vec<ir::Op>, size: u8, dst: u8, from: u8, src: u8) {
    put(
        ops,
        dst,
        size,
        Expr::Binary(Bin::And, from, Reg(src), Imm(super::mask(from))),
    );
}

fn unsigned(cc: u8) -> Option<Cmp> {
    Some(match cc {
        2 => Cmp::Lt,
        3 => Cmp::Ge,
        4 => Cmp::Eq,
        5 => Cmp::Ne,
        6 => Cmp::Le,
        7 => Cmp::Gt,
        _ => return None,
    })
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
        const BYTE: u8 = 35;
        const TABLE: u8 = 36;
        let mut ops = Vec::with_capacity(body.len());
        let mut input = None;
        let mut iter = body.iter();
        while let Some(&(Inst(op), _)) = iter.next() {
            match op {
                Load(size, dst, 1, addr) if input.is_none() => {
                    let read = address(addr)?;
                    if changed(&ops, read) {
                        return None;
                    }
                    input = Some(read);
                    // The byte stream is read at loop entry. If the guest
                    // reads later, delay the destination write until then.
                    let expr = if ops.is_empty() {
                        Expr::Byte
                    } else {
                        ops.insert(
                            0,
                            ir::Op {
                                dst: BYTE,
                                expr: Expr::Byte,
                            },
                        );
                        Expr::Copy(Reg(BYTE))
                    };
                    put(&mut ops, dst, size, expr);
                }
                Load(8, dst, 8, addr) => put(&mut ops, dst, 8, table(addr)?),
                Binary(4, Alu::Xor, Arg::Reg(dst), Arg::Mem(addr)) => {
                    // Only the low dword of each eight-byte entry is used.
                    ops.push(ir::Op {
                        dst: TABLE,
                        expr: table(addr)?,
                    });
                    put(
                        &mut ops,
                        dst,
                        4,
                        Expr::Binary(Bin::Xor, 4, Reg(dst), Reg(TABLE)),
                    );
                }
                Shift(4, kind, Arg::Reg(dst), Some(count)) => {
                    let expr = match kind {
                        ShiftKind::Left => Expr::Shl32(Reg(dst), count & 31),
                        ShiftKind::Right => Expr::Shr32(Reg(dst), count & 31),
                        _ => return None,
                    };
                    put(&mut ops, dst, 4, expr);
                }
                Store(1, addr, src) => {
                    // A store must update this iteration's byte, before any
                    // change to either component of its guest address.
                    let read = input?;
                    if address(addr)? != read
                        || changed(&ops, read)
                        || ops.iter().any(|op| matches!(op.expr, Expr::StoreByte(_)))
                    {
                        return None;
                    }
                    ops.push(ir::Op {
                        dst: 47,
                        expr: Expr::StoreByte(Reg(src)),
                    });
                }
                Lea(size, dst, addr) if addr.index == NO_INDEX && addr.shift == 0 => {
                    let Base::Reg(base) = addr.base else {
                        return None;
                    };
                    put(
                        &mut ops,
                        dst,
                        size,
                        Expr::Binary(Bin::Add, size, Reg(base), Imm(addr.disp as u64)),
                    );
                }
                NoFlags(size, kind, dst, rhs) => {
                    put(&mut ops, dst, size, alu(kind, size, dst, source(rhs))?);
                }
                Compare(size, r, rhs, _) => {
                    let &(Inst(next), _) = iter.next()?;
                    let predicate =
                        |cc| Some(Expr::Compare(unsigned(cc)?, size, Reg(r), source(rhs)));
                    if let SetReg(cc, dst) = next {
                        put(&mut ops, dst, 1, predicate(cc)?);
                        continue;
                    }
                    // CMP may be followed by one flag-preserving register
                    // move and then CMOVcc. Capture the predicate before
                    // MOVZX can overwrite an input of CMP (e.g. DL).
                    const PRED: u8 = 33;
                    const SELECTED: u8 = 34;
                    let consumer = if matches!(next, Copy(..)) {
                        let &(Inst(consumer), _) = iter.next()?;
                        consumer
                    } else {
                        next
                    };
                    let Cmov(width, cc, dst, Arg::Reg(src)) = consumer else {
                        return None;
                    };
                    ops.push(ir::Op {
                        dst: PRED,
                        expr: predicate(cc)?,
                    });
                    if let Copy(w, d, from, s) = next {
                        copy_reg(&mut ops, w, d, from, s);
                    }
                    let select = Expr::Select(Reg(PRED), Reg(src), Reg(dst));
                    if width == 8 {
                        put(&mut ops, dst, width, select);
                    } else {
                        // CMOV r32 zero extends even on its false path.
                        ops.push(ir::Op {
                            dst: SELECTED,
                            expr: select,
                        });
                        copy_reg(&mut ops, width, dst, width, SELECTED);
                    }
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
                Copy(size, dst, from, r) => copy_reg(&mut ops, size, dst, from, r),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn lift(body: &[u8]) -> Option<Plan> {
        let mut code = body.to_vec();
        // cmp rbx, rax / jne start
        code.extend([0x48, 0x39, 0xc3, 0x75, (-(body.len() as i8 + 5)) as u8]);
        let mut steps = Vec::new();
        let mut pc = 0;
        while pc < code.len() {
            let (op, len) = super::super::decode(pc as u64, &code[pc..]).unwrap();
            pc += len;
            steps.push((op, pc as u64));
        }
        Inst::optimize(&mut steps);
        Inst::lift(0, &steps)
    }

    #[test]
    fn require_same_byte_before_address_changes() {
        let load = &[0x0f, 0xb6, 0x0c, 0x06][..]; // movzx ecx, [rsi+rax]
        let store = &[0x88, 0x0c, 0x06][..]; // mov [rsi+rax], cl
        let inc = &[0x48, 0xff, 0xc0][..]; // inc rax
        assert!(lift(&[load, store, inc].concat()).unwrap().valid());
        for other in [
            &[0x88, 0x0c, 0x30][..],   // swapped base and index
            &[0x88, 0x0c, 0x46],       // scaled index
            &[0x88, 0x4c, 0x06, 1],    // different displacement
            &[0x88, 0x0d, 0, 0, 0, 0], // RIP-relative
        ] {
            assert!(lift(&[load, other, inc].concat()).is_none());
        }
        assert!(lift(&[load, inc, store].concat()).is_none());
        assert!(lift(&[load, store, store, inc].concat()).is_none());
        assert!(lift(&[store, inc].concat()).is_none());
    }

    #[test]
    fn shift_and_table_hoist_only_the_input_read() {
        let body = [
            0x89, 0xca, // mov edx, ecx
            0xc1, 0xe2, 8, // shl edx, 8
            0xc1, 0xe9, 24, // shr ecx, 24
            0x0f, 0xb6, 0x34, 0x38, // movzx esi, [rax+rdi]
            0x31, 0xce, // xor esi, ecx
            0x89, 0xd1, // mov ecx, edx
            0x33, 0x0c, 0xf5, 0, 0x20, 0, 0, // xor ecx, [rsi*8+0x2000]
            0x48, 0xff, 0xc0, // inc rax
        ];
        let plan = lift(&body).unwrap();
        assert!(plan.valid());
        assert_eq!(plan.ops[0].expr, Expr::Byte);
        assert_eq!(plan.ops[4].expr, Expr::Copy(Reg(plan.ops[0].dst)));
        assert_eq!(plan.ops[7].expr, Expr::Table(Imm(0x2000), Reg(6)));
        let mut bad = body;
        bad[7] = 23; // A nine-bit index cannot be used.
        assert!(!lift(&bad).unwrap().valid());
        bad = body;
        bad[18] = 0xb5; // Scale of four.
        assert!(lift(&bad).is_none());
        bad = body;
        bad[11] = 0x10; // [rax+rdx] with RDX changed before the load.
        assert!(lift(&bad).is_none());
    }

    #[test]
    fn compare_precedes_overwriting_movzx() {
        let plan = lift(&[
            0x0f, 0xb6, 0x08, // movzx ecx, [rax]
            0x8d, 0x51, 0x9f, // lea edx, [rcx-97]
            0x8d, 0x71, 0xe0, // lea esi, [rcx-32]
            0x80, 0xfa, 26, // cmp dl, 26
            0x40, 0x0f, 0xb6, 0xd6, // movzx edx, sil
            0x0f, 0x43, 0xd1, // cmovae edx, ecx
            0x88, 0x10, // mov [rax], dl
            0x48, 0xff, 0xc0, // inc rax
        ])
        .unwrap();
        assert!(plan.valid());
        assert_eq!(plan.ops[3].expr, Expr::Compare(Cmp::Ge, 1, Reg(2), Imm(26)));
        assert_eq!(plan.ops[4].dst, 2);
        assert_eq!(
            plan.ops[5].expr,
            Expr::Select(Reg(plan.ops[3].dst), Reg(1), Reg(2))
        );
        // No comparison in this iteration. CMOVE must not consume live-in flags.
        assert!(lift(&[0x0f, 0x44, 0xd1, 0x48, 0xff, 0xc0]).is_none());
    }
}
