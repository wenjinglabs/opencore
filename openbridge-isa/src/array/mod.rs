// SPDX-License-Identifier: Apache-2.0
//! A separate ABI for a single guarded loop over consecutive u64 elements.
//! Model only the body. The backend reconstructs the guard, stride, trip
//! counter and back edge, so the body cannot change them.
mod arm64;
mod x64;

use super::{Error, Isa, MAX_INPUT, MAX_OUTPUT};

// Logical register numbers mirror the canonical Arm ABI. Pointer and count
// are deliberately absent. Only the accumulator carries state between trips.
type Reg = u8;
const SEED: Reg = 2;
const ACC: Reg = 3;
const FIRST: Reg = 4;
const LAST: Reg = 17;
const LAST_X64: Reg = 8; // RCX, R8, R9, R10, R11

#[derive(Clone, Copy, PartialEq, Eq)]
enum Alu {
    Add,
    Sub,
    Xor,
    And,
    Or,
    Mul,
}

#[derive(Clone, Copy)]
enum Op {
    Load(Reg),
    Store(Reg),
    Mov(Reg, Reg),
    Binary(Alu, Reg, Reg),
    Ror(Reg, u8),
    Triple(Reg),
}

// Keep the short/long scratch arrays within 256 bytes / 8 KiB.
const _: () = assert!(std::mem::size_of::<Op>() <= 4);

struct Body<'a> {
    ops: &'a mut [Op],
    len: usize,
    initialized: u32,
    loaded: bool,
}

impl Body<'_> {
    fn push(&mut self, offset: usize, op: Op) -> Result<(), Error> {
        let read = |r: Reg| {
            if !(SEED..=LAST).contains(&r) {
                Err(Error::Unsupported { offset })
            } else if self.initialized & (1 << r) == 0 {
                Err(Error::UninitializedRegister { offset })
            } else {
                Ok(())
            }
        };
        let dst = match op {
            Op::Load(d) => {
                self.loaded = true;
                Some(d)
            }
            Op::Store(s) => {
                read(s)?;
                None
            }
            Op::Mov(d, s) => {
                read(s)?;
                Some(d)
            }
            Op::Binary(_, d, s) => {
                read(d)?;
                read(s)?;
                Some(d)
            }
            Op::Ror(d, _) | Op::Triple(d) => {
                read(d)?;
                Some(d)
            }
        };
        if let Some(r) = dst {
            if !(ACC..=LAST).contains(&r) {
                return Err(Error::Unsupported { offset });
            }
            self.initialized |= 1 << r;
        }
        *self.ops.get_mut(self.len).ok_or(Error::InputTooLarge)? = op;
        self.len += 1;
        Ok(())
    }
}

// Walk backwards from the last use of each value to its defining load or
// move. Reuse slots between disjoint live ranges, never spill to guest memory.
#[derive(Default)]
struct Allocator {
    map: [Reg; LAST as usize + 1],
    used: u16,
}

impl Allocator {
    fn acquire(&mut self, r: Reg) -> Result<Reg, Error> {
        if r < FIRST {
            return Ok(r);
        }
        let slot = &mut self.map[r as usize];
        if *slot == 0 {
            // Prefer the canonical mapping if available.
            *slot = if r <= LAST_X64 && self.used & (1 << r) == 0 {
                r
            } else {
                (FIRST..=LAST_X64)
                    .find(|p| self.used & (1 << p) == 0)
                    .ok_or(Error::RegisterPressure)?
            };
            self.used |= 1 << *slot;
        }
        Ok(*slot)
    }

    fn define(&mut self, r: Reg) -> Result<Reg, Error> {
        let physical = self.acquire(r)?;
        if r >= FIRST {
            self.used &= !(1 << physical);
            self.map[r as usize] = 0;
        }
        Ok(physical)
    }

    fn lower(&mut self, ops: &mut [Op]) -> Result<(), Error> {
        for op in ops.iter_mut().rev() {
            *op = match *op {
                Op::Load(d) => Op::Load(self.define(d)?),
                Op::Store(s) => Op::Store(self.acquire(s)?),
                Op::Mov(d, s) => Op::Mov(self.define(d)?, self.acquire(s)?),
                Op::Binary(kind, d, s) => Op::Binary(kind, self.acquire(d)?, self.acquire(s)?),
                Op::Ror(d, n) => Op::Ror(self.acquire(d)?, n),
                Op::Triple(d) => Op::Triple(self.acquire(d)?),
            };
        }
        debug_assert_eq!(self.used, 0);
        Ok(())
    }
}

fn plan(
    source: Isa,
    input: &[u8],
    capacity: usize,
    mut write: impl FnMut(usize, &[u8]),
    scratch: &mut [Op],
) -> Result<usize, Error> {
    let mut body = Body {
        ops: scratch,
        len: 0,
        initialized: (1 << SEED) | (1 << ACC),
        loaded: false,
    };
    match source {
        Isa::X64 => x64::decode(input, &mut body)?,
        Isa::Arm64 => arm64::decode(input, &mut body)?,
    }
    if !body.loaded {
        return Err(Error::Unsupported { offset: 0 });
    }
    let ops = &mut body.ops[..body.len];
    let (needed, x64_span) = match source {
        Isa::X64 => (arm64::size(ops), 0),
        Isa::Arm64 => {
            Allocator::default().lower(ops)?;
            x64::layout(ops)
        }
    };
    if needed > capacity.min(MAX_OUTPUT) {
        return Err(Error::OutputTooSmall { needed });
    }
    let mut pos = 0;
    let mut emit = |bytes: &[u8]| {
        // Keep the raw C sink bounded even if a future encoding changes size.
        assert!(pos + bytes.len() <= needed);
        write(pos, bytes);
        pos += bytes.len();
    };
    match source {
        Isa::X64 => arm64::emit(ops, &mut emit),
        Isa::Arm64 => x64::emit(ops, x64_span, &mut emit),
    }
    debug_assert_eq!(pos, needed);
    Ok(pos)
}

// At most two ops per four input bytes. The sole three-op memory update
// form must occupy the entire body. Keep the large frame off the fast path.
#[inline(never)]
fn long(
    source: Isa,
    input: &[u8],
    capacity: usize,
    write: impl FnMut(usize, &[u8]),
) -> Result<usize, Error> {
    plan(
        source,
        input,
        capacity,
        write,
        &mut [Op::Load(ACC); MAX_INPUT / 2],
    )
}

pub(super) fn translate_to(
    source: Isa,
    input: &[u8],
    capacity: usize,
    write: impl FnMut(usize, &[u8]),
) -> Result<usize, Error> {
    match input.len() {
        0..=128 => plan(source, input, capacity, write, &mut [Op::Load(ACC); 64]),
        129..=MAX_INPUT => long(source, input, capacity, write),
        _ => Err(Error::InputTooLarge),
    }
}

/// Translate a guarded u64 f(u64 *data, size_t count, u64 seed) loop.
/// This consumes and produces machine code only. If subsequently called, the
/// function requires count accessible, aligned elements (writable for stores).
/// A zero count returns the seed without touching data. Errors leave output intact.
pub fn translate_array_into(source: Isa, input: &[u8], output: &mut [u8]) -> Result<usize, Error> {
    translate_to(source, input, output.len(), |pos, bytes| {
        output[pos..pos + bytes.len()].copy_from_slice(bytes);
    })
}
