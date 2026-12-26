// SPDX-License-Identifier: Apache-2.0
//! System V AMD64. RDI points to slots, RSI walks the optional byte slice,
//! RDX counts iterations. RAX and RCX are scratch registers.
use super::ir::{Bin, Cmp, Expr, Op, Value, SLOTS};

const RAX: u8 = 0;
const RCX: u8 = 1;

// The first four distinct destinations stay in caller-saved R8..R11 for
// the entire loop. No eviction, stack storage or alternate entry points.
struct Emitter {
    code: Vec<u8>,
    cached: [Option<u8>; 4],
}

// ModR/M with a fixed RDI base. No guest value participates in addressing.
fn slot(code: &mut Vec<u8>, reg: u8, index: u8) -> Option<()> {
    if usize::from(index) >= SLOTS {
        return None;
    }
    let offset = u32::from(index) * 8;
    if offset < 128 {
        code.extend([0x47 | (reg << 3), offset as u8]);
    } else {
        code.push(0x87 | (reg << 3));
        code.extend(offset.to_le_bytes());
    }
    Some(())
}

impl Emitter {
    fn sync(&mut self, opcode: u8) -> Option<()> {
        for (r, &index) in self.cached.iter().flatten().enumerate() {
            self.code.extend([0x4c, opcode]); // REX.W + REX.R
            slot(&mut self.code, r as u8, index)?;
        }
        Some(())
    }

    fn access(&mut self, opcode: u8, reg: u8, index: u8) -> Option<()> {
        if let Some(r) = self.cached.iter().position(|&v| v == Some(index)) {
            self.code
                .extend([0x49, opcode, 0xc0 | (reg << 3) | r as u8]); // REX.W + REX.B
        } else {
            self.code.extend([0x48, opcode]);
            slot(&mut self.code, reg, index)?;
        }
        Some(())
    }

    fn load(&mut self, reg: u8, value: Value) -> Option<()> {
        match value {
            Value::Reg(index) => self.access(0x8b, reg, index)?,
            Value::Imm(n) if n <= u32::MAX as u64 => {
                self.code.push(0xb8 + reg); // mov r32, imm32 (zero extends)
                self.code.extend((n as u32).to_le_bytes());
            }
            Value::Imm(n) => {
                self.code.extend([0x48, 0xb8 + reg]); // movabs r64, imm64
                self.code.extend(n.to_le_bytes());
            }
        }
        Some(())
    }

    // ALU and CMP share the r, r/m form. The low opcode bit distinguishes
    // byte operations from those using the default or prefixed operand size.
    fn alu(&mut self, opcode: u8, width: u8, lhs: Value, rhs: Value) -> Option<()> {
        self.load(RAX, lhs)?;
        self.load(RCX, rhs)?;
        match width {
            1 => self.code.push(opcode - 1),
            2 => self.code.extend([0x66, opcode]),
            4 => self.code.push(opcode),
            8 => self.code.extend([0x48, opcode]),
            _ => return None,
        }
        self.code.push(0xc1); // rax, rcx
        Some(())
    }

    fn assignment(&mut self, op: Op) -> Option<()> {
        match op.expr {
            Expr::Byte => {
                self.code.extend([0x0f, 0xb6, 0x06]); // movzx eax, byte [rsi]
                self.code.extend([0x48, 0xff, 0xc6]); // inc rsi
            }
            Expr::Copy(value) => self.load(RAX, value)?,
            Expr::Binary(kind, width, lhs, rhs) => {
                let opcode = match kind {
                    Bin::Add => 0x03,
                    Bin::Sub => 0x2b,
                    Bin::And => 0x23,
                    Bin::Or => 0x0b,
                    Bin::Xor => 0x33,
                };
                self.alu(opcode, width, lhs, rhs)?;
                match width {
                    1 => self.code.extend([0x0f, 0xb6, 0xc0]), // movzx eax, al
                    2 => self.code.extend([0x0f, 0xb7, 0xc0]), // movzx eax, ax
                    _ => {} // EAX writes already clear the upper half.
                }
            }
            Expr::Compare(kind, width, lhs, rhs) => {
                self.alu(0x3b, width, lhs, rhs)?;
                let setcc = match kind {
                    Cmp::Eq => 0x94,
                    Cmp::Ne => 0x95,
                    Cmp::Lt => 0x92,
                    Cmp::Ge => 0x93,
                    Cmp::Le => 0x96,
                    Cmp::Gt => 0x97,
                };
                self.code.extend([0x0f, setcc, 0xc0]); // setcc al
                self.code.extend([0x0f, 0xb6, 0xc0]); // movzx eax, al
            }
            Expr::Select(Value::Imm(n), yes, no) => {
                self.load(RAX, if n != 0 { yes } else { no })?;
            }
            Expr::Select(Value::Reg(index), yes, no) => {
                self.access(0x83, 7, index)?; // cmp r/m64, 0
                self.code.push(0);
                // Both loads are MOVs, preserving the comparison flags.
                self.load(RAX, no)?;
                self.load(RCX, yes)?;
                self.code.extend([0x48, 0x0f, 0x45, 0xc1]); // cmovne rax, rcx
            }
        }
        self.access(0x89, RAX, op.dst)
    }
}

pub(super) fn emit(ops: &[Op]) -> Option<Vec<u8>> {
    if !(1..=96).contains(&ops.len()) {
        return None;
    }
    let mut emitter = Emitter {
        code: Vec::with_capacity(ops.len() * 16 + 64),
        cached: [None; 4],
    };
    for op in ops {
        if emitter.cached.contains(&Some(op.dst)) {
            continue;
        }
        let Some(entry) = emitter.cached.iter_mut().find(|r| r.is_none()) else {
            break;
        };
        *entry = Some(op.dst);
    }
    emitter.code.extend([0xf3, 0x0f, 0x1e, 0xfa]); // endbr64
    emitter.sync(0x8b)?; // load cached slots
    let start = emitter.code.len();
    for (index, &op) in ops.iter().enumerate() {
        if index != 0 && op.expr == Expr::Byte {
            return None;
        }
        emitter.assignment(op)?;
    }
    // The caller supplies a nonzero count. Only this fixed backedge can
    // transfer control within the generated function.
    emitter.code.extend([0x48, 0xff, 0xca, 0x0f, 0x85]); // dec rdx / jnz rel32
    let distance = i32::try_from(emitter.code.len() + 4 - start).ok()?;
    emitter.code.extend((-distance).to_le_bytes());
    emitter.sync(0x89)?; // write back cached slots
    emitter.code.push(0xc3); // ret
    Some(emitter.code)
}

#[test]
fn backedge_skips_cached_slots() {
    use Value::Reg;
    let bytes = emit(&[
        Op {
            dst: 1,
            expr: Expr::Byte,
        },
        Op {
            dst: 47,
            expr: Expr::Binary(Bin::Add, 8, Reg(47), Reg(1)),
        },
    ])
    .unwrap();
    // Both short and wide slot offsets. The relative jump must land at the
    // byte load, keeping the running sum in R9 until the epilogue.
    let expected = [
        0xf3, 0x0f, 0x1e, 0xfa, // endbr64
        0x4c, 0x8b, 0x47, 0x08, // mov r8, [rdi+8]
        0x4c, 0x8b, 0x8f, 0x78, 1, 0, 0, // mov r9, [rdi+376]
        0x0f, 0xb6, 0x06, 0x48, 0xff, 0xc6, // movzx eax, byte [rsi], inc rsi
        0x49, 0x89, 0xc0, 0x49, 0x8b, 0xc1, // mov r8, rax / mov rax, r9
        0x49, 0x8b, 0xc8, 0x48, 0x03, 0xc1, // mov rcx, r8 / add rax, rcx
        0x49, 0x89, 0xc1, 0x48, 0xff, 0xca, // mov r9, rax / dec rdx
        0x0f, 0x85, 0xe2, 0xff, 0xff, 0xff, // jnz -30
        0x4c, 0x89, 0x47, 0x08, // mov [rdi+8], r8
        0x4c, 0x89, 0x8f, 0x78, 1, 0, 0, // mov [rdi+376], r9
        0xc3,
    ];
    assert_eq!(bytes, expected);
}

#[test]
fn uncached_access_stays_within_slots() {
    let mut ops: Vec<_> = (0..4)
        .map(|dst| Op {
            dst,
            expr: Expr::Copy(Value::Imm(0)),
        })
        .collect();
    ops.push(Op {
        dst: 46,
        expr: Expr::Copy(Value::Reg(47)),
    });
    let bytes = emit(&ops).unwrap();
    let access = [
        0x48, 0x8b, 0x87, 0x78, 1, 0, 0, // mov rax, [rdi+376]
        0x48, 0x89, 0x87, 0x70, 1, 0, 0, // mov [rdi+368], rax
    ];
    assert!(bytes.windows(access.len()).any(|window| window == access));
    ops[4].expr = Expr::Copy(Value::Reg(48));
    assert!(emit(&ops).is_none());
}
