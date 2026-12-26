// SPDX-License-Identifier: Apache-2.0
//! Fused leaf prologues. The incoming x is still in RDI on x64, and in X0
//! on Arm. After the prefix the accumulator is always in RAX or X0.
use super::branch::{Condition, CMP};
use super::{Error, Isa, X64_ENTRY};

const CMP_ZERO: u32 = 0xf100_001f; // cmp x0, #0

#[derive(Clone, Copy)]
pub(super) enum Entry {
    X,
    /// x CC y ? x : y
    Select(Condition),
    /// x CC y ? x : 0
    Filter(Condition),
    /// x != 0 ? x : y
    Coalesce,
    /// Unsigned magnitude, including 1 << 63 for the most negative value.
    Abs,
}

impl Entry {
    pub(super) fn decode(source: Isa, code: &[u8]) -> Result<(Self, usize), Error> {
        match source {
            Isa::X64 => Self::x64(code).ok_or(Error::Unsupported { offset: 0 }),
            Isa::Arm64 => Ok(Self::arm(code).map_or((Self::X, 0), |e| (e, 8))),
        }
    }

    fn x64(code: &[u8]) -> Option<(Self, usize)> {
        match code {
            // mov rax,rsi or xor eax,eax / cmp rdi,rsi / cmovcc rax,rdi
            [0x48, 0x89, 0xf0, 0x48, 0x39, 0xf7, 0x48, 0x0f, c @ 0x40..=0x4f, 0xc7, ..] => {
                Some((Self::Select(Condition::from_x64(*c & 15)?), 10))
            }
            [0x31, 0xc0, 0x48, 0x39, 0xf7, 0x48, 0x0f, c @ 0x40..=0x4f, 0xc7, ..] => {
                Some((Self::Filter(Condition::from_x64(*c & 15)?), 9))
            }
            // mov rax,rsi / test rdi,rdi / cmovne rax,rdi
            [0x48, 0x89, 0xf0, 0x48, 0x85, 0xff, 0x48, 0x0f, 0x45, 0xc7, ..] => {
                Some((Self::Coalesce, 10))
            }
            // mov rax,rdi / neg rax / cmovs rax,rdi
            [0x48, 0x89, 0xf8, 0x48, 0xf7, 0xd8, 0x48, 0x0f, 0x48, 0xc7, ..] => {
                Some((Self::Abs, 10))
            }
            _ if code.starts_with(X64_ENTRY) => Some((Self::X, X64_ENTRY.len())),
            _ => None,
        }
    }

    fn arm(code: &[u8]) -> Option<Self> {
        let (a, tail) = code.split_first_chunk()?;
        let first = u32::from_le_bytes(*a);
        if !matches!(first, CMP | CMP_ZERO) {
            return None;
        }
        let select = u32::from_le_bytes(*tail.first_chunk()?);
        let cc = ((select >> 12) & 15) as u8;
        match (first, select & !0xf000) {
            // csel x0, x0, x1/xzr, CC. Swapping the inputs inverts CC.
            (CMP, 0x9a81_0000) => Some(Self::Select(Condition::from_arm(cc)?)),
            (CMP, 0x9a80_0020) => Some(Self::Select(Condition::from_arm(cc ^ 1)?)),
            (CMP, 0x9a9f_0000) => Some(Self::Filter(Condition::from_arm(cc)?)),
            (CMP, 0x9a80_03e0) => Some(Self::Filter(Condition::from_arm(cc ^ 1)?)),
            (CMP_ZERO, 0x9a80_0020) if cc == 0 => Some(Self::Coalesce),
            (CMP_ZERO, 0xda80_0400) if cc == 5 => Some(Self::Abs), // cneg x0,x0,mi
            _ => None,
        }
    }

    pub(super) fn emit(self, source: Isa, mut emit: impl FnMut(&[u8])) {
        if source == Isa::X64 {
            let (first, select) = match self {
                Self::X => return,
                Self::Select(cc) => (CMP, 0x9a81_0000 | (cc.arm() << 12)),
                // Prefer the compiler's EQ form with swapped inputs for NE.
                Self::Filter(cc) if cc.arm() == 1 => (CMP, 0x9a80_03e0),
                Self::Filter(cc) => (CMP, 0x9a9f_0000 | (cc.arm() << 12)),
                Self::Coalesce => (CMP_ZERO, 0x9a80_0020),
                Self::Abs => (CMP_ZERO, 0xda80_5400),
            };
            emit(&first.to_le_bytes());
            emit(&select.to_le_bytes());
        } else {
            match self {
                Self::X => emit(X64_ENTRY),
                Self::Select(cc) | Self::Filter(cc) => {
                    if matches!(self, Self::Select(_)) {
                        emit(&[0x48, 0x89, 0xf0]);
                    } else {
                        emit(&[0x31, 0xc0]);
                    }
                    emit(&[0x48, 0x39, 0xf7, 0x48, 0x0f, 0x40 | cc.x64(), 0xc7]);
                }
                Self::Coalesce => {
                    emit(&[0x48, 0x89, 0xf0, 0x48, 0x85, 0xff, 0x48, 0x0f, 0x45, 0xc7])
                }
                Self::Abs => emit(&[0x48, 0x89, 0xf8, 0x48, 0xf7, 0xd8, 0x48, 0x0f, 0x48, 0xc7]),
            }
        }
    }
}
