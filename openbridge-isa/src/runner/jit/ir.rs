// SPDX-License-Identifier: Apache-2.0
//! One straight-line iteration. Slots 0..32 are guest registers, the rest
//! are compiler temporaries. Every assignment writes a full u64.
pub(in crate::runner) const SLOTS: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runner) enum Value {
    Reg(u8),
    Imm(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runner) enum Bin {
    Add,
    Sub,
    And,
    Or,
    Xor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runner) enum Cmp {
    Eq,
    Ne,
    Lt,
    Ge,
    Le,
    Gt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runner) enum Expr {
    Byte, // input[i] zero extended, at most once, always first if present
    Copy(Value),
    // Width in bytes (1, 2, 4 or 8). Truncate both operands and result.
    Binary(Bin, u8, Value, Value),
    // Unsigned, compare low width bytes and return 0 or 1.
    Compare(Cmp, u8, Value, Value),
    // Full-width nonzero test, then true and false arms.
    Select(Value, Value, Value),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runner) struct Op {
    pub dst: u8,
    pub expr: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runner) struct Input {
    pub base: Value,
    pub index: Value,
    pub disp: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::runner) struct Plan {
    pub ops: Vec<Op>,
    pub input: Option<Input>,
    // Continue as long as counter != bound after a full-width +/-1 step.
    pub counter: u8,
    pub bound: Value,
    pub down: bool,
}

impl Value {
    pub(super) fn get(self, regs: &[u64; 32]) -> u64 {
        match self {
            Self::Reg(r) => regs[r as usize],
            Self::Imm(n) => n,
        }
    }
}

impl Plan {
    fn fixed(&self, value: Value) -> bool {
        match value {
            Value::Imm(_) => true,
            Value::Reg(reg) => reg < 32 && self.ops.iter().all(|op| op.dst != reg),
        }
    }

    fn advances(&self, value: Value, down: bool) -> bool {
        let Value::Reg(r @ 0..32) = value else {
            return false;
        };
        let mut writes = self.ops.iter().filter(|op| op.dst == r);
        let kind = if down { Bin::Sub } else { Bin::Add };
        let step = Expr::Binary(kind, 8, value, Value::Imm(1));
        writes.next().is_some_and(|op| op.expr == step) && writes.next().is_none()
    }

    // Verify the invariants used by both native emitters. A buffer address
    // must advance by one byte per iteration, without any other writes to
    // its components. The loop bound must remain invariant.
    pub(in crate::runner) fn valid(&self) -> bool {
        if self.ops.is_empty()
            || self.ops.len() > 96
            || !self.advances(Value::Reg(self.counter), self.down)
            || !self.fixed(self.bound)
        {
            return false;
        }
        if let Some(input) = self.input {
            if !(self.fixed(input.base) && self.advances(input.index, false)
                || self.fixed(input.index) && self.advances(input.base, false))
            {
                return false;
            }
        }
        if self.input.is_some() != (self.ops[0].expr == Expr::Byte) {
            return false;
        }
        let mut defined = [false; SLOTS];
        defined[..32].fill(true);
        for (i, op) in self.ops.iter().enumerate() {
            let ready = |v| match v {
                Value::Reg(r) => defined.get(usize::from(r)) == Some(&true),
                Value::Imm(_) => true,
            };
            let ok = match op.expr {
                Expr::Byte => i == 0,
                Expr::Copy(v) => ready(v),
                Expr::Binary(_, w, a, b) | Expr::Compare(_, w, a, b) => {
                    matches!(w, 1 | 2 | 4 | 8) && ready(a) && ready(b)
                }
                Expr::Select(a, b, c) => ready(a) && ready(b) && ready(c),
            };
            if !ok || usize::from(op.dst) >= SLOTS {
                return false;
            }
            defined[usize::from(op.dst)] = true;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::{Imm, Reg};

    #[test]
    fn require_one_linear_address_update_and_one_counter_step() {
        let plan = Plan {
            input: Some(Input {
                base: Reg(4),
                index: Reg(5),
                disp: 3,
            }),
            counter: 5,
            bound: Reg(6),
            down: false,
            ops: vec![
                Op {
                    dst: 32,
                    expr: Expr::Byte,
                },
                Op {
                    dst: 7,
                    expr: Expr::Binary(Bin::Add, 8, Reg(7), Reg(32)),
                },
                Op {
                    dst: 5,
                    expr: Expr::Binary(Bin::Add, 8, Reg(5), Imm(1)),
                },
            ],
        };
        assert!(plan.valid());
        for extra in [
            Op {
                dst: 4,
                expr: Expr::Copy(Imm(0)),
            }, // changes the base
            Op {
                dst: 6,
                expr: Expr::Copy(Imm(0)),
            }, // changes the bound
            plan.ops[2], // a second increment
            Op {
                dst: 8,
                expr: Expr::Byte,
            },
            Op {
                dst: 8,
                expr: Expr::Copy(Reg(33)),
            }, // undefined temporary
            Op {
                dst: 8,
                expr: Expr::Copy(Reg(48)),
            },
            Op {
                dst: 8,
                expr: Expr::Binary(Bin::Add, 3, Imm(0), Imm(0)),
            },
            Op {
                dst: 48,
                expr: Expr::Copy(Imm(1)),
            },
        ] {
            let mut bad = plan.clone();
            bad.ops.push(extra);
            assert!(!bad.valid(), "{bad:?}");
        }
        let mut bad = plan.clone();
        bad.input = None;
        assert!(!bad.valid());
        let mut bad = plan.clone();
        bad.input.as_mut().unwrap().base = Reg(5);
        assert!(!bad.valid());
        let mut bad = plan.clone();
        bad.down = true;
        assert!(!bad.valid());
        let mut bad = plan;
        bad.ops[2].expr = Expr::Binary(Bin::Add, 4, Reg(5), Imm(1));
        assert!(!bad.valid());
    }
}
