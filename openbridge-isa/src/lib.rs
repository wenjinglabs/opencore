// SPDX-License-Identifier: Apache-2.0
//! Translate one complete little-endian u64(u64, u64) leaf function.
//! Only the return value is observable. No flags, loads, stores, or branches.
//! The library neither maps executable pages nor runs the input or output.

mod ffi;

pub const MAX_INPUT: usize = 4096;
/// Sufficient for any accepted function, including x64 to Arm64 expansion.
pub const MAX_OUTPUT: usize = 8192;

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
    MissingReturn,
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

fn transcode(source: Isa, input: &[u8], mut emit: impl FnMut(&[u8])) -> Result<(), Error> {
    use Op::*;
    match source {
        Isa::X64 => {
            let mut code = input
                .strip_prefix(X64_ENTRY)
                .ok_or(Error::Unsupported { offset: 0 })?;
            loop {
                let (op, rest) = match code {
                    [0xc3] => {
                        emit(&ARM_RET.to_le_bytes());
                        return Ok(());
                    }
                    [] => return Err(Error::MissingReturn),
                    [0x48, 0x01, 0xf0, tail @ ..] => (Add, tail),
                    [0x48, 0x29, 0xf0, tail @ ..] => (Sub, tail),
                    [0x48, 0x31, 0xf0, tail @ ..] => (Xor, tail),
                    [0x48, 0x0f, 0xaf, 0xc6, tail @ ..] => (Mul, tail),
                    [0x48, 0x21, 0xf0, tail @ ..] => (And, tail),
                    [0x48, 0x09, 0xf0, tail @ ..] => (Or, tail),
                    [0x48, 0xd1, 0xc8, tail @ ..] => (Ror(1), tail),
                    [0x48, 0xc1, 0xc8, n, tail @ ..] if *n < 64 => (Ror(*n), tail),
                    _ => {
                        return Err(Error::Unsupported {
                            offset: input.len() - code.len(),
                        })
                    }
                };
                emit(&op.arm_word().to_le_bytes());
                code = rest;
            }
        }
        Isa::Arm64 => {
            emit(X64_ENTRY);
            let mut offset = 0;
            while offset < input.len() {
                let Some((word, tail)) = input[offset..].split_first_chunk::<4>() else {
                    return Err(Error::Unsupported { offset });
                };
                let op = match u32::from_le_bytes(*word) {
                    ARM_RET if tail.is_empty() => {
                        emit(&[0xc3]);
                        return Ok(());
                    }
                    0x8b01_0000 => Add,
                    0xcb01_0000 => Sub,
                    0xca01_0000 => Xor,
                    0x9b01_7c00 => Mul,
                    0x8a01_0000 => And,
                    0xaa01_0000 => Or,
                    w if w & !(63 << 10) == ARM_ROR => Ror(((w >> 10) & 63) as u8),
                    _ => return Err(Error::Unsupported { offset }),
                };
                op.emit_x64(&mut emit);
                offset += 4;
            }
            Err(Error::MissingReturn)
        }
    }
}

// Validate and size before writing. The same immutable input drives both
// passes, so even a malformed final instruction cannot publish partial code.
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
    transcode(source, input, |bytes| needed += bytes.len())?;
    if needed > capacity {
        return Err(Error::OutputTooSmall { needed });
    }
    let mut pos = 0;
    transcode(source, input, |bytes| {
        write(pos, bytes);
        pos += bytes.len();
    })?;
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
