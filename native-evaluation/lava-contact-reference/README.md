# Narrow sealed horizontal contact reference

Original Rust kernel matching only two explicitly authored vanilla 1.21.8
observations: a sealed horizontal two-cell basin with exact source water
east of a stone target and ten exact stone wall/floor/roof contacts.
Replacing the stone target with source lava produces obsidian, or with
explicit level-1 lava produces cobblestone, and retains the water source.
Both vanilla outcomes already appeared during frozen offset 0. All other
water/lava levels, orientations, vertical contacts, missing/unsupported
neighbor states and general flow/timing are outside this reference.

The synthetic grid uses a one-byte typed enum, bounded dimensions3..64
(262,144 cells maximum), X-fastest, explicit sorted unique operations
(maximum4096). It evaluates all preconditions including geometry,
neighbor identity and conflicts before any mutation, no queued tick,
heap allocation, automatic updates or partially applied batch. On an
invalid operation the entire grid remains exact. These are original
synthetic states, not Minecraft registry IDs or actual save imports.

Run `RUSTC=/path/to/rustc ./run.sh`; 35 authored batch checks covering
5,005 explicit accepted sealed placements plus the actual two-product
fixture, whole-array exact equality and atomic refusal of damaged walls,
raw unknown state, repeated order and prior applied target. Actual
vanilla evidence is in results/vanilla-sealed-contact.json, from the
separately pinned headless fixture. No client, game engine, general
fluid physics, timing, power or performance claim.

Independent review exercised 5,000 randomized valid sealed cells and a
64³ 4,096-operation batch: 9,096 exact products and 2,995,643 full-cell
comparisons, plus 70,001 atomic refusals (unknown each shell contact,
missing water, duplicate order, outside/cross-target shell and cap4,097).
All pass. Narrow source only.
