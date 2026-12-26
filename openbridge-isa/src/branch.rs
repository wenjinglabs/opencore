// SPDX-License-Identifier: Apache-2.0
//! Compare and consume flags together. A jump can never enter a fused pair.
use super::{Error, Isa};

pub(crate) const CMP: u32 = 0xeb01_001f; // cmp x0, x1

/// Carry after subtraction has opposite polarity on these ISAs. Keep the
/// explicit mappings in one place for both conditional branches and selects.
#[derive(Clone, Copy)]
pub(crate) struct Condition(u8, u8);

impl Condition {
    const CODES: [Self; 10] = [
        Self(4, 0),
        Self(5, 1), // equal, not equal
        Self(2, 3),
        Self(3, 2), // below, above or equal
        Self(6, 9),
        Self(7, 8), // below or equal, above
        Self(12, 11),
        Self(13, 10), // less, greater or equal
        Self(14, 13),
        Self(15, 12), // less or equal, greater
    ];

    pub(crate) fn from_x64(code: u8) -> Option<Self> {
        Self::CODES.into_iter().find(|row| row.0 == code)
    }

    pub(crate) fn from_arm(code: u8) -> Option<Self> {
        Self::CODES.into_iter().find(|row| row.1 == code)
    }

    pub(crate) fn x64(self) -> u8 {
        self.0
    }
    pub(crate) fn arm(self) -> u32 {
        u32::from(self.1)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Branch {
    Always,
    IsZero(bool),
    Compare(Condition),
}

impl Branch {
    // Return (kind, encoded length, distance from end of the jump).
    fn x64(code: &[u8]) -> Option<(Self, usize, i64)> {
        fn rel32(tail: &[u8]) -> Option<i64> {
            Some(i32::from_le_bytes(*tail.first_chunk()?) as i64)
        }
        let (test, rest) = match code {
            [0xeb, n, ..] => return Some((Self::Always, 2, *n as i8 as i64)),
            [0xe9, tail @ ..] => return Some((Self::Always, 5, rel32(tail)?)),
            [0x48, 0x39, 0xf0, tail @ ..] => (false, tail),
            [0x48, 0x85, 0xc0, tail @ ..] => (true, tail),
            _ => return None,
        };
        let (cc, width, gap) = match rest {
            [c @ 0x70..=0x7f, n, ..] => (*c & 15, 5, *n as i8 as i64),
            [0x0f, c @ 0x80..=0x8f, tail @ ..] => (*c & 15, 9, rel32(tail)?),
            _ => return None,
        };
        let kind = match (test, cc) {
            (true, 4 | 5) => Self::IsZero(cc == 4),
            (false, _) => Self::Compare(Condition::from_x64(cc)?),
            _ => return None,
        };
        Some((kind, width, gap))
    }

    fn arm(word: u32, tail: &[u8]) -> Option<(Self, usize, i64)> {
        // Arm displacements count words from the branch itself. Convert to
        // a byte distance from the following instruction, just like x64.
        let (kind, width, words) = match word {
            CMP => {
                let b = u32::from_le_bytes(*tail.first_chunk()?);
                if b & 0xff00_0010 != 0x5400_0000 {
                    return None;
                }
                let cc = Condition::from_arm((b & 15) as u8)?;
                (Self::Compare(cc), 8, ((b << 8) as i32) >> 13)
            }
            w if w & 0xfe00_001f == 0xb400_0000 => {
                (Self::IsZero(w & (1 << 24) == 0), 4, ((w << 8) as i32) >> 13)
            }
            w if w & 0xfc00_0000 == 0x1400_0000 => (Self::Always, 4, ((w << 6) as i32) >> 6),
            _ => return None,
        };
        Some((kind, width, (i64::from(words) - 1) * 4))
    }

    pub(crate) fn decode(
        source: Isa,
        input: &[u8],
        offset: usize,
    ) -> Result<(Self, usize, usize), Error> {
        let code = &input[offset..];
        let (kind, width, gap) = match source {
            Isa::X64 => Self::x64(code),
            Isa::Arm64 => code
                .split_first_chunk()
                .and_then(|(word, tail)| Self::arm(u32::from_le_bytes(*word), tail)),
        }
        .ok_or(Error::Unsupported { offset })?;
        let target = (offset + width) as i64 + gap;
        if gap < 0 || target >= input.len() as i64 {
            return Err(Error::InvalidTarget { offset });
        }
        Ok((kind, width, target as usize))
    }

    pub(crate) fn emit(self, source: Isa, gap: usize, mut emit: impl FnMut(&[u8])) {
        if source == Isa::X64 {
            let words = (gap / 4 + 1) as u32;
            let b = match self {
                Self::Always => 0x1400_0000 | words,
                Self::IsZero(z) => (if z { 0xb400_0000 } else { 0xb500_0000 }) | (words << 5),
                Self::Compare(cc) => {
                    emit(&CMP.to_le_bytes());
                    0x5400_0000 | (words << 5) | cc.arm()
                }
            };
            emit(&b.to_le_bytes());
        } else {
            let cc = match self {
                Self::Always => None,
                Self::IsZero(z) => {
                    emit(&[0x48, 0x85, 0xc0]);
                    Some(if z { 4 } else { 5 })
                }
                Self::Compare(cc) => {
                    emit(&[0x48, 0x39, 0xf0]);
                    Some(cc.x64())
                }
            };
            if gap <= 127 {
                emit(&[cc.map_or(0xeb, |c| 0x70 | c), gap as u8]);
            } else {
                match cc {
                    Some(c) => emit(&[0x0f, 0x80 | c]),
                    None => emit(&[0xe9]),
                }
                emit(&(gap as u32).to_le_bytes());
            }
        }
    }
}
