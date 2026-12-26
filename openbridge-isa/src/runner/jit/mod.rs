// SPDX-License-Identifier: Apache-2.0
//! Guarded counted loops, including in-place byte transforms. The interpreter owns all faults,
//! syscalls, control flow outside the loop and the final flags.
pub(super) mod aot;
mod emit_arm64;
mod emit_x64;
pub(super) mod ir;
#[allow(unsafe_code)]
mod native;

use super::{Cpu, Instruction, Isa, Memory, Stats};
use ir::{Input, Value};

const WARMUP: u8 = 16;
const MAX_KERNELS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Mode {
    #[default]
    Off,
    Jit,
    Aot,
    Auto,
}

pub(super) fn has_aot() -> bool {
    native::available()
}

fn host() -> Option<Isa> {
    if !cfg!(all(target_endian = "little", target_pointer_width = "64")) {
        return None;
    }
    match std::env::consts::ARCH {
        "aarch64" => Some(Isa::Arm64),
        "x86_64" => Some(Isa::X64),
        _ => None,
    }
}

fn emit(isa: Isa, ops: &[ir::Op]) -> Option<Vec<u8>> {
    let bytes = match isa {
        Isa::Arm64 => emit_arm64::emit(ops)?,
        Isa::X64 => emit_x64::emit(ops)?,
    };
    (1..=4096).contains(&bytes.len()).then_some(bytes)
}

struct Compiled {
    kernel: native::Kernel,
    input: Option<Input>,
    writes: bool,
    table: Option<Value>,
    counter: u8,
    bound: Value,
    down: bool,
}

impl Compiled {
    // Run only complete taken iterations. Keeping one iteration in the
    // interpreter reconstructs all architectural flags at loop exit.
    fn batch(&self, cpu: &mut Cpu, mem: &mut Memory, budget: u64) -> u64 {
        let current = cpu.regs[self.counter as usize];
        let end = self.bound.get(&cpu.regs);
        let distance = if self.down {
            current.checked_sub(end)
        } else {
            end.checked_sub(current)
        };
        let n = distance
            .unwrap_or(0)
            .saturating_sub(1)
            .min(budget)
            .min(65536) as usize;
        if n == 0 {
            return 0;
        }
        let (data, table) = if let Some(src) = self.input {
            let addr = src
                .base
                .get(&cpu.regs)
                .wrapping_add(src.index.get(&cpu.regs))
                .wrapping_add(src.disp);
            // Nothing has committed yet. On a boundary the interpreter will
            // reproduce the exact access and fault PC, if any.
            let base = self.table.map(|v| v.get(&cpu.regs));
            let Some(bytes) = mem.loop_bytes(addr, n, self.writes, base) else {
                return 0;
            };
            bytes
        } else {
            (&mut [][..], &[][..])
        };
        let mut slots = [0; ir::SLOTS];
        slots[..32].copy_from_slice(&cpu.regs);
        if self.writes {
            cpu.exclusive = None;
        }
        self.kernel.run(&mut slots, data, n, table);
        cpu.regs.copy_from_slice(&slots[..32]);
        n as u64
    }
}

#[derive(Default)]
pub(super) struct Site {
    visits: u8,
    compiled: Option<Compiled>,
}

impl Site {
    pub(super) fn run<I: Instruction>(
        &mut self,
        steps: &[(I, u64)],
        cpu: &mut Cpu,
        mem: &mut Memory,
        limit: u64,
        stats: &mut Stats,
    ) {
        if self.visits < WARMUP {
            self.visits += 1;
            if self.visits != WARMUP && stats.mode != Mode::Aot {
                return;
            }
            self.visits = WARMUP;
            if stats.jit_loops + stats.aot_loops + stats.declined >= MAX_KERNELS {
                return;
            }
            let Some(plan) = I::lift(cpu.pc, steps) else {
                return;
            };
            let Some((kernel, linked)) = native::Kernel::compile(&plan, stats.mode) else {
                stats.declined += 1;
                return;
            };
            if linked {
                stats.aot_loops += 1;
            } else {
                stats.jit_loops += 1;
            }
            self.compiled = Some(Compiled {
                kernel,
                counter: plan.counter,
                bound: plan.bound,
                down: plan.down,
                input: plan.input,
                writes: plan.writes(),
                table: plan.table(),
            });
        }
        if let Some(compiled) = &self.compiled {
            let width = steps.len() as u64;
            // Reserve at least one interpreted instruction to keep the budget
            // fault and next-PC accounting identical at every possible cut.
            let n = compiled.batch(cpu, mem, (limit - stats.steps - 1) / width);
            stats.steps += n * width;
            stats.native_steps += n * width;
            stats.hits += n;
        }
    }
}
