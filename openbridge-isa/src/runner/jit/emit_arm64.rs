// SPDX-License-Identifier: Apache-2.0
//! AArch64 leaf function. x0 is the slot array, x1 the optional byte stream,
//! x2 the trip count and x3 the optional host table. Guest base addresses
//! never appear in the generated memory accesses.
use super::ir::{Bin, Cmp, Expr, Op, Value, SLOTS};

#[derive(Clone, Copy, Default)]
struct Slot {
    reg: u32,
    load: bool,
    dirty: bool,
}

struct Emitter {
    body: Vec<u32>,
    slots: [Slot; SLOTS],
    next: u32,
    cache_end: u32,
    can_store: bool,
}

fn size_flag(width: u8) -> Option<u32> {
    match width {
        1 | 2 | 4 => Some(0), // W writes clear the high half
        8 => Some(1 << 31),
        _ => None,
    }
}

fn mask(width: u8) -> u64 {
    u64::MAX >> (64 - 8 * width)
}

impl Emitter {
    // x3..x5 hold up to three temporary operands, x6..x17 cache slots
    // (x17 is reserved when using the table). Other slots use fixed offsets.
    fn register(&mut self, slot: u8, scratch: u32) -> Option<u32> {
        let entry = self.slots.get_mut(usize::from(slot))?;
        if entry.reg == 0 {
            if self.next == self.cache_end {
                return Some(scratch);
            }
            entry.reg = self.next;
            self.next += 1;
        }
        Some(entry.reg)
    }

    fn constant(&mut self, dst: u32, value: u64) {
        // MOVN builds common partial-register masks in one instruction.
        if let Ok(inverted) = u16::try_from(!value) {
            self.body
                .push(0x9280_0000 | (u32::from(inverted) << 5) | dst);
            return;
        }
        let mut mov = 0xd280_0000; // MOVZ, then MOVK for remaining chunks
        for i in 0..4 {
            let part = (value >> (16 * i)) as u16;
            if part != 0 || (i == 0 && value == 0) {
                self.body
                    .push(mov | (i << 21) | (u32::from(part) << 5) | dst);
                mov = 0xf280_0000;
            }
        }
    }

    fn narrow(&mut self, dst: u32, src: u32, width: u8) {
        // UXTB, UXTH or LSR Wd,Wn,#0
        let last = u32::from(width) * 8 - 1;
        self.body
            .push(0x5300_0000 | (last << 10) | (src << 5) | dst);
    }

    fn read(&mut self, value: Value, scratch: u32, width: u8) -> Option<u32> {
        match value {
            Value::Imm(value) => {
                let value = value & mask(width);
                if value == 0 {
                    return Some(31); // XZR
                }
                self.constant(scratch, value);
                Some(scratch)
            }
            Value::Reg(slot) => {
                let src = self.register(slot, scratch)?;
                if src == scratch {
                    self.body.push(0xf940_0000 | (u32::from(slot) << 10) | src);
                } else {
                    let entry = &mut self.slots[usize::from(slot)];
                    entry.load |= !entry.dirty;
                }
                if width < 4 {
                    self.narrow(scratch, src, width);
                    Some(scratch)
                } else {
                    Some(src)
                }
            }
        }
    }

    fn alu(&mut self, kind: Bin, width: u8, lhs: u32, rhs: Value) -> Option<u32> {
        // Register 31 means SP in the immediate form, XZR otherwise.
        if let (Bin::Add | Bin::Sub, Value::Imm(n)) = (kind, rhs) {
            let n = n & mask(width);
            if lhs != 31 && n < 4096 {
                let opcode = if kind == Bin::Add {
                    0x1100_0000
                } else {
                    0x5100_0000
                };
                return Some(opcode | ((n as u32) << 10) | (lhs << 5));
            }
        }
        let rhs = self.read(rhs, 4, width)?;
        let opcode = match kind {
            Bin::Add => 0x0b00_0000,
            Bin::Sub => 0x4b00_0000,
            Bin::And => 0x0a00_0000,
            Bin::Or => 0x2a00_0000,
            Bin::Xor => 0x4a00_0000,
        };
        Some(opcode | (rhs << 16) | (lhs << 5))
    }

    fn assignment(&mut self, op: Op) -> Option<()> {
        let dst = match op.expr {
            Expr::StoreByte(_) => 3, // scratch only, no destination slot
            _ => self.register(op.dst, 3)?,
        };
        match op.expr {
            Expr::Byte => {
                self.body.push(0x3840_1420 | dst); // LDRB Wd,[x1],#1
                self.can_store = true;
            }
            Expr::StoreByte(value) => {
                if !self.can_store {
                    return None;
                }
                self.can_store = false;
                let src = self.read(value, dst, 4)?;
                // STURB truncates to the low byte and leaves x1 advanced.
                self.body.push(0x381f_f020 | src); // STURB Ws,[x1,#-1]
                return Some(());
            }
            Expr::Table(_, index) => {
                // The only variable offset is the low byte scaled by eight.
                let index = self.read(index, 3, 4)?;
                self.narrow(3, index, 1); // UXTB w3,Windex
                self.body.push(0xf863_7a20 | dst); // LDR Xd,[x17,x3,LSL #3]
            }
            Expr::Shl32(value, n) | Expr::Shr32(value, n) => {
                if n >= 32 {
                    return None;
                }
                let src = self.read(value, 3, 4)?;
                let n = u32::from(n);
                // UBFM on W registers clears bits 32..63 even at shift 0.
                let (rotate, last) = if matches!(op.expr, Expr::Shl32(..)) {
                    ((32 - n) & 31, 31 - n)
                } else {
                    (n, 31)
                };
                self.body
                    .push(0x5300_0000 | (rotate << 16) | (last << 10) | (src << 5) | dst);
            }
            Expr::Copy(Value::Imm(x)) => self.constant(dst, x),
            Expr::Copy(src) => {
                let src = self.read(src, 3, 8)?;
                if src != dst {
                    self.body.push(0xaa00_03e0 | (src << 16) | dst);
                }
            }
            Expr::Binary(Bin::And, w @ (1 | 2 | 4), a, Value::Imm(n)) if n == mask(w) => {
                let a = self.read(a, 3, 4)?;
                self.narrow(dst, a, w);
            }
            Expr::Binary(kind, width, a, b) => {
                let sf = size_flag(width)?;
                // Modulo arithmetic and bitwise ops only need truncation
                // after the operation. The low bits are independent.
                let a = self.read(a, 3, width.max(4))?;
                let alu = self.alu(kind, width.max(4), a, b)?;
                self.body.push(sf | alu | dst);
                if width < 4 {
                    self.narrow(dst, dst, width);
                }
            }
            Expr::Compare(kind, width, a, b) => {
                let sf = size_flag(width)?;
                let a = self.read(a, 3, width)?;
                let sub = self.alu(Bin::Sub, width, a, b)?;
                self.body.push(sf | sub | 0x2000_001f); // CMP (SUBS to ZR)
                let cond = match kind {
                    Cmp::Eq => 0,
                    Cmp::Ne => 1,
                    Cmp::Lt => 3, // LO
                    Cmp::Ge => 2, // HS
                    Cmp::Le => 9, // LS
                    Cmp::Gt => 8, // HI
                };
                // CSET uses CSINC with the opposite condition.
                self.body.push(0x1a9f_07e0 | ((cond ^ 1) << 12) | dst);
            }
            Expr::Select(test, yes, no) => {
                let test = self.read(test, 3, 8)?;
                let yes = self.read(yes, 4, 8)?;
                let no = self.read(no, 5, 8)?;
                self.body.push(0xeb1f_001f | (test << 5)); // CMP Xt,XZR
                self.body.push(0x9a80_1000 | (no << 16) | (yes << 5) | dst); // CSEL NE
            }
        }
        if dst == 3 {
            self.body
                .push(0xf900_0000 | (u32::from(op.dst) << 10) | dst);
        } else {
            self.slots[usize::from(op.dst)].dirty = true;
        }
        Some(())
    }
}

pub(super) fn emit(ops: &[Op]) -> Option<Vec<u8>> {
    if !(1..=96).contains(&ops.len()) {
        return None;
    }
    let table = ops.iter().any(|op| matches!(op.expr, Expr::Table(..)));
    let mut emitter = Emitter {
        body: Vec::with_capacity(ops.len() * 3),
        slots: [Slot::default(); SLOTS],
        next: 6,
        cache_end: if table { 17 } else { 18 },
        can_store: false,
    };
    for (index, &op) in ops.iter().enumerate() {
        if index != 0 && op.expr == Expr::Byte {
            return None;
        }
        emitter.assignment(op)?;
    }

    let mut bytes = Vec::with_capacity((emitter.body.len() + 28) * 4);
    let mut put = |word: u32| bytes.extend_from_slice(&word.to_le_bytes());
    put(0xd503_245f); // BTI c (hint on older CPUs)
    if table {
        put(0xaa03_03f1); // MOV x17,x3 before reusing x3 for scratch
    }
    for (i, slot) in emitter.slots.iter().enumerate() {
        if slot.load {
            put(0xf940_0000 | ((i as u32) << 10) | slot.reg);
        }
    }
    for &word in &emitter.body {
        put(word);
    }
    // The caller guarantees a positive count. Even with 96 assignments,
    // the only branch is well within the signed 19-bit word displacement.
    put(0xf100_0442); // SUBS x2,x2,#1
    let back = -(emitter.body.len() as i32 + 1);
    put(0x5400_0001 | (((back as u32) & 0x7ffff) << 5)); // B.NE
    for (i, slot) in emitter.slots.iter().enumerate() {
        if slot.dirty {
            put(0xf900_0000 | ((i as u32) << 10) | slot.reg);
        }
    }
    put(0xd65f_03c0); // RET
    Some(bytes)
}

#[test]
fn table_reserves_x17_and_masks_the_index() {
    use Value::{Imm, Reg};
    let op = |dst, expr| Op { dst, expr };
    let mut ops: Vec<_> = (0..11).map(|dst| op(dst, Expr::Copy(Imm(0)))).collect();
    ops.extend([
        op(45, Expr::Shl32(Reg(0), 31)),
        op(0, Expr::Shr32(Reg(0), 31)),
        op(0, Expr::Table(Imm(u64::MAX), Reg(0))),
    ]);
    let bytes = emit(&ops).unwrap();
    assert_eq!(&bytes[4..8], &0xaa03_03f1u32.to_le_bytes()); // MOV x17,x3
    let expected = [
        0x5301_00c3u32, // LSL w3,w6,#31
        0xf900_b403,    // STR x3,[x0,#360] instead of allocating x17
        0x531f_7cc6,    // LSR w6,w6,#31
        0x5300_1cc3,    // UXTB w3,w6
        0xf863_7a26,    // LDR x6,[x17,x3,LSL #3]
    ]
    .map(u32::to_le_bytes)
    .concat();
    assert_eq!(&bytes[13 * 4..18 * 4], expected);
    assert!(emit(&[op(1, Expr::Shl32(Reg(0), 32))]).is_none());
    assert!(emit(&[op(1, Expr::Shr32(Reg(0), 255))]).is_none());
}

#[test]
fn store_only_targets_the_byte_just_read() {
    let load = Op {
        dst: 1,
        expr: Expr::Byte,
    };
    let store = Op {
        dst: 47,
        expr: Expr::StoreByte(Value::Reg(1)),
    };
    assert!(emit(&[store]).is_none());
    assert!(emit(&[load, store, store]).is_none());
    assert!(emit(&[load, store, load]).is_none());
    let words = [
        0xd503_245fu32, // BTI c
        0x3840_1426,    // LDRB w6,[x1],#1
        0x381f_f026,    // STURB w6,[x1,#-1]
        0xf100_0442,    // SUBS x2,x2,#1
        0x54ff_ffa1,    // B.NE to LDRB
        0xf900_0406,    // STR x6,[x0,#8]
        0xd65f_03c0,    // RET
    ];
    assert_eq!(
        emit(&[load, store]).unwrap(),
        words.map(u32::to_le_bytes).concat()
    );
}

#[test]
fn loop_backedge_skips_slot_initialization() {
    use Value::{Imm, Reg};
    let op = |dst, expr| Op { dst, expr };
    let bytes = emit(&[
        op(0, Expr::Byte),
        op(47, Expr::Binary(Bin::Add, 8, Reg(47), Imm(1))),
        op(32, Expr::Compare(Cmp::Eq, 4, Reg(0), Imm(10))),
        op(47, Expr::Select(Reg(32), Reg(0), Reg(47))),
    ])
    .unwrap();
    // Assembled independently. Only slot 47 needs an initial load.
    let words = [
        0xd503_245fu32, // BTI c
        0xf940_bc07,    // LDR x7,[x0,#376]
        0x3840_1426,    // LDRB w6,[x1],#1
        0x9100_04e7,    // ADD x7,x7,#1
        0x7100_28df,    // CMP w6,#10
        0x1a9f_17e8,    // CSET w8,EQ
        0xeb1f_011f,    // CMP x8,xzr
        0x9a87_10c7,    // CSEL x7,x6,x7,NE
        0xf100_0442,    // SUBS x2,x2,#1
        0x54ff_ff21,    // B.NE to LDRB
        0xf900_0006,    // STR x6,[x0]
        0xf900_8008,    // STR x8,[x0,#256]
        0xf900_bc07,    // STR x7,[x0,#376]
        0xd65f_03c0,    // RET
    ];
    assert_eq!(bytes, words.map(u32::to_le_bytes).concat());
}

#[test]
fn spills_use_fixed_slot_offsets() {
    let mut ops: Vec<_> = (0..12)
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
    // LDR x3,[x0,#376] and STR x3,[x0,#368] after the first 12 MOVs.
    assert_eq!(
        &bytes[13 * 4..15 * 4],
        [0xf940_bc03u32, 0xf900_b803].map(u32::to_le_bytes).concat()
    );
    ops[12].expr = Expr::Copy(Value::Reg(48));
    assert!(emit(&ops).is_none());
}
