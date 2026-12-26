// SPDX-License-Identifier: Apache-2.0
//! Two separate translation contracts: scalar u64(u64, u64) leaf functions
//! and counted u64(u64*, size_t, u64) array loops. Only the latter admit
//! memory operations or a backward edge.
//! The library neither maps executable pages nor runs the input or output.
mod array;
mod branch;
mod entry;
mod ffi;

pub use array::translate_array_into;
use branch::Branch;

pub const MAX_INPUT: usize = 4096;
/// Worst expansion is CBZ/CBNZ to TEST + a near conditional jump (9 bytes).
pub const MAX_OUTPUT: usize = MAX_INPUT / 4 * 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Isa {
    X64 = 62,
    Arm64 = 183,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InputTooLarge,
    /// Byte offset of a malformed or unsupported instruction.
    Unsupported {
        offset: usize,
    },
    /// The branch at this byte offset does not target a later op boundary.
    InvalidTarget {
        offset: usize,
    },
    MissingReturn,
    /// More simultaneous scratch values than the target register pool.
    RegisterPressure,
    UninitializedRegister {
        offset: usize,
    },
    OutputTooSmall {
        needed: usize,
    },
}

const X64_ENTRY: &[u8] = &[0x48, 0x89, 0xf8]; // mov rax, rdi
const ARM_RET: u32 = 0xd65f_03c0; // ret x30
const ARM_ROR: u32 = 0x93c0_0000; // extr x0, x0, x0, #imm6

// Each op updates the first argument using the second or an immediate.
// Never retain a per-function instruction list.
#[derive(Clone, Copy)]
enum Op {
    MovY,
    Add,
    Sub,
    Xor,
    Mul,
    And,
    Or,
    Ror(u8),
}

impl Op {
    fn arm_word(self) -> u32 {
        match self {
            Self::MovY => 0xaa01_03e0,
            Self::Add => 0x8b01_0000,
            Self::Sub => 0xcb01_0000,
            Self::Xor => 0xca01_0000,
            Self::Mul => 0x9b01_7c00,
            Self::And => 0x8a01_0000,
            Self::Or => 0xaa01_0000,
            Self::Ror(n) => ARM_ROR | (u32::from(n) << 10),
        }
    }

    fn emit_x64(self, emit: &mut impl FnMut(&[u8])) {
        match self {
            Self::MovY => emit(&[0x48, 0x89, 0xf0]),
            Self::Add => emit(&[0x48, 0x01, 0xf0]),
            Self::Sub => emit(&[0x48, 0x29, 0xf0]),
            Self::Xor => emit(&[0x48, 0x31, 0xf0]),
            Self::Mul => emit(&[0x48, 0x0f, 0xaf, 0xc6]),
            Self::And => emit(&[0x48, 0x21, 0xf0]),
            Self::Or => emit(&[0x48, 0x09, 0xf0]),
            Self::Ror(1) => emit(&[0x48, 0xd1, 0xc8]),
            Self::Ror(n) => emit(&[0x48, 0xc1, 0xc8, n]),
        }
    }
}

#[derive(Clone, Copy)]
enum Instruction {
    Alu(Op),
    Jump(Branch, usize),
    Ret,
}

impl Instruction {
    #[inline(always)]
    fn emit(self, source: Isa, gap: usize, mut emit: impl FnMut(&[u8])) {
        match (self, source) {
            (Self::Alu(op), Isa::X64) => emit(&op.arm_word().to_le_bytes()),
            (Self::Alu(op), Isa::Arm64) => op.emit_x64(&mut emit),
            (Self::Jump(kind, _), _) => kind.emit(source, gap, emit),
            (Self::Ret, Isa::X64) => emit(&ARM_RET.to_le_bytes()),
            (Self::Ret, Isa::Arm64) => emit(&[0xc3]),
        }
    }

    fn size(self, source: Isa, gap: usize) -> usize {
        let mut len = 0;
        self.emit(source, gap, |bytes| len += bytes.len());
        len
    }
}

#[inline(always)]
fn x64_alu(code: &[u8]) -> Option<(Op, usize)> {
    use Op::*;
    // All supported x64 ALU ops begin with REX.W, opcode and ModRM.
    let [0x48, opcode, modrm, tail @ ..] = code else {
        return None;
    };
    Some(match (*opcode, *modrm) {
        (0x01, 0xf0) => (Add, 3),
        (0x29, 0xf0) => (Sub, 3),
        (0x31, 0xf0) => (Xor, 3),
        (0x0f, 0xaf) if tail.first() == Some(&0xc6) => (Mul, 4),
        (0x21, 0xf0) => (And, 3),
        (0x09, 0xf0) => (Or, 3),
        (0x89, 0xf0) => (MovY, 3),
        (0xd1, 0xc8) => (Ror(1), 3),
        (0xc1, 0xc8) => (Ror(tail.first().copied().filter(|&n| n < 64)?), 4),
        _ => return None,
    })
}

#[inline(always)]
fn arm_alu(word: u32) -> Option<Op> {
    use Op::*;
    Some(match word {
        0xaa01_03e0 => MovY,
        0x8b01_0000 => Add,
        0xcb01_0000 => Sub,
        0xca01_0000 => Xor,
        0x9b01_7c00 => Mul,
        0x8a01_0000 => And,
        0xaa01_0000 => Or,
        w if w & !(63 << 10) == ARM_ROR => Ror(((w >> 10) & 63) as u8),
        _ => return None,
    })
}

/// Fast path for the original straight-line ABI. Stop at the first control
/// instruction or unknown encoding and let the full decoder handle it.
#[inline(always)]
fn linear(source: Isa, input: &[u8], mut emit: impl FnMut(&[u8])) -> Option<()> {
    match source {
        Isa::X64 => {
            let mut code = input.strip_prefix(X64_ENTRY)?;
            while code != [0xc3] {
                let (op, len) = x64_alu(code)?;
                emit(&op.arm_word().to_le_bytes());
                code = &code[len..];
            }
            emit(&ARM_RET.to_le_bytes());
        }
        Isa::Arm64 => {
            let body = input.strip_suffix(&ARM_RET.to_le_bytes())?;
            let (words, tail) = body.as_chunks::<4>();
            if !tail.is_empty() {
                return None;
            }
            emit(X64_ENTRY);
            for word in words {
                arm_alu(u32::from_le_bytes(*word))?.emit_x64(&mut emit);
            }
            emit(&[0xc3]);
        }
    }
    Some(())
}

/// Decode exactly one op. CMP/Jcc and TEST/Jcc are indivisible.
#[inline(always)]
fn decode(source: Isa, input: &[u8], offset: usize) -> Result<(Instruction, usize), Error> {
    let code = &input[offset..];
    match source {
        Isa::X64 => {
            if code == [0xc3] {
                return Ok((Instruction::Ret, 1));
            }
            if let Some((op, width)) = x64_alu(code) {
                return Ok((Instruction::Alu(op), width));
            }
        }
        Isa::Arm64 => {
            let (word, tail) = code
                .split_first_chunk()
                .ok_or(Error::Unsupported { offset })?;
            let word = u32::from_le_bytes(*word);
            if word == ARM_RET && tail.is_empty() {
                return Ok((Instruction::Ret, 4));
            }
            if let Some(op) = arm_alu(word) {
                return Ok((Instruction::Alu(op), 4));
            }
        }
    }
    let (kind, width, target) = Branch::decode(source, input, offset)?;
    Ok((Instruction::Jump(kind, target), width))
}

fn layout(source: Isa, input: &[u8], start: usize, suffix: &mut [u16]) -> Result<usize, Error> {
    // Zero entries are forbidden targets (including the second half of a
    // comparison). Store ordinary sizes first. Only branches need revisiting.
    const JUMP: u16 = u16::MAX;
    let mut offset = start;
    loop {
        if offset == input.len() {
            return Err(Error::MissingReturn);
        }
        let (op, width) = decode(source, input, offset)?;
        suffix[offset] = match op {
            Instruction::Jump(..) => JUMP,
            _ => op.size(source, 0) as u16,
        };
        offset += width;
        if matches!(op, Instruction::Ret) {
            break;
        }
    }
    // Forward targets already have their final layout when walking backwards.
    // Each suffix includes its own instruction, so the gap excludes this jump.
    let mut bytes = 0;
    for at in (start..input.len()).rev() {
        let size = match suffix[at] {
            0 => continue,
            JUMP => {
                let (kind, _, target) = Branch::decode(source, input, at)?;
                if suffix[target] == 0 {
                    return Err(Error::InvalidTarget { offset: at });
                }
                let gap = bytes - suffix[target] as usize;
                Instruction::Jump(kind, target).size(source, gap)
            }
            n => n as usize,
        };
        bytes += size;
        suffix[at] = bytes as u16;
    }
    Ok(bytes)
}

#[inline(never)]
fn translate_control(
    source: Isa,
    input: &[u8],
    capacity: usize,
    mut write: impl FnMut(usize, &[u8]),
    suffix: &mut [u16],
) -> Result<usize, Error> {
    let (entry, start) = entry::Entry::decode(source, input)?;
    let mut needed = layout(source, input, start, suffix)?;
    entry.emit(source, |bytes| needed += bytes.len());
    if needed > capacity {
        return Err(Error::OutputTooSmall { needed });
    }
    let mut pos = 0;
    let mut emit = |bytes: &[u8]| {
        write(pos, bytes);
        pos += bytes.len();
    };
    entry.emit(source, &mut emit);
    let mut offset = start;
    while offset < input.len() {
        let (op, width) = decode(source, input, offset)?;
        offset += width;
        let gap = match op {
            Instruction::Jump(_, target) => (suffix[offset] - suffix[target]) as usize,
            _ => 0,
        };
        op.emit(source, gap, &mut emit);
    }
    debug_assert_eq!(pos, needed);
    Ok(pos)
}

// Only allocate the full table for long functions with control flow.
#[inline(never)]
fn translate_long(
    source: Isa,
    input: &[u8],
    capacity: usize,
    write: impl FnMut(usize, &[u8]),
) -> Result<usize, Error> {
    translate_control(source, input, capacity, write, &mut [0; MAX_INPUT])
}

fn translate_to(
    source: Isa,
    input: &[u8],
    capacity: usize,
    mut write: impl FnMut(usize, &[u8]),
) -> Result<usize, Error> {
    if input.len() > MAX_INPUT {
        return Err(Error::InputTooLarge);
    }
    let mut needed = 0;
    if linear(source, input, |bytes| needed += bytes.len()).is_none() {
        return if input.len() <= 128 {
            translate_control(source, input, capacity, write, &mut [0; 128])
        } else {
            translate_long(source, input, capacity, write)
        };
    }
    if needed > capacity {
        return Err(Error::OutputTooSmall { needed });
    }
    // Both passes see the same immutable input. No writes before validation.
    let mut pos = 0;
    let complete = linear(source, input, |bytes| {
        write(pos, bytes);
        pos += bytes.len();
    });
    debug_assert!(complete.is_some());
    debug_assert_eq!(pos, needed);
    Ok(pos)
}

/// Convert x86-64 SysV to AAPCS64 or the reverse using caller-owned storage.
/// Returns the length of the translated prefix. On error, output is unchanged.
/// No heap allocations. See the README for the accepted encodings and ABI.
pub fn translate_into(source: Isa, input: &[u8], output: &mut [u8]) -> Result<usize, Error> {
    translate_to(source, input, output.len(), |pos, bytes| {
        output[pos..pos + bytes.len()].copy_from_slice(bytes);
    })
}
