# Strict state registry / actual saved-section reference

This is a separate, source-only experiment. The original Android block IDs,
World save format, game loop and renderer are unchanged. These typed state IDs
store the exact supported block identity and property values, but do not
implement the associated game behavior or rendering.

## Stable version 1 registry

One byte per state identifier, 72 distinct codes. Code identity and meaning
are versioned, never silently reused. The underlying enums preserve the
separate air variants and exact typed values:

| Stable code range | Minecraft ID / properties |
|---|---|
| 0–6 | air, cave_air, void_air, stone, dirt, sand, emerald_block (in that order; no properties) |
| 7–8 | grass_block: snowy false/true |
| 9–11 | oak_log: axis x/y/z |
| 12–39 | oak_leaves: distance 1–7, persistent false/true, waterlogged false/true (last index fastest) |
| 40–63 | lever: face floor/wall/ceiling, facing north/east/south/west, powered false/true (last index fastest) |
| 64–71 | snow: layers 1–8 |

An unknown used ID, missing/extra/duplicate property or invalid typed value
rejects the import before any section save. Unknown unused palette entries
cannot affect cells; the private source palette remains unchanged.
No default fill or fallback substitution. Leading zeros, unknown enum
strings and noncanonical booleans are rejected. This is not the APK's
block-ID palette. Do not feed these IDs into its mesh or collision paths.

## MCSR section save format

20-byte header (MCSR magic, format 1, registry 1, two zero reserved bytes,
signed x/y/z origin as little-endian i32); 4,096 one-byte typed IDs in exact
x-fastest, z-next, y-last order; four-byte CRC32/ISO-HDLC of header+payload.
Exact total 4,120 bytes. Fixed bounded length; reject bad version/reserved
bytes, unaligned/out-of-bounds origin, corrupt checksum, unknown state
codes, truncated or trailing bytes. CRC is not security authentication.
Serialization/load is checked byte-for-byte in memory; no raw copied section
or generated binary is saved to this repository.

## Reproduce on the Dot cloud or a local authorized checkout

From mc-headless, compile with the already installed Rust compiler:

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes rust-adapter/state_main.rs -o /tmp/mc-state-tests
    /tmp/mc-state-tests
    rustc --edition=2024 -C opt-level=3 rust-adapter/state_main.rs -o /tmp/mc-typed-section-adapter
    python3 rust-adapter/test_typed_adapter.py /tmp/mc-typed-section-adapter
    python3 rust-adapter/typed_adapter.py --section /path/to/private-section.json --typed-bin /tmp/mc-typed-section-adapter

The wrapper validates the existing exact Anvil JSON schema; bounds the expanded
request before constructing canonical rows; sends bounded
canonical TSV to the original Rust registry, receives every reconstructed
state and independently compares each against its original canonical ID
and sorted properties. Its stdout is aggregate only. Captured native output is length-checked after reading; use only the trusted compiled local adapter binary, not untrusted executables. The Rust executable's
raw protocol stdout contains private cell rows: do not publish or commit it.
Unsupported cells are reported by ID/reason with counts; no state save occurs.

Five Rust tests passed (all 72 state codes, strict properties, checked
serialization, complete section/CLI protocol). Six Python tests passed
(independent all-72-state enumeration via actual Rust executable, exact
unsupported counts, corrupted echo rejection, pre-allocation expanded-request bound, exact JSON metadata types/key uniqueness, and unused unknown palette).

## Actual official saved section

A separately authorized real Minecraft Java 1.21.8 dedicated server created
and verified controlled blocks, saved, restarted, and verified the block
states again. The private Anvil section was exported independently and this
wrapper then matched all 4,096 state entries, with 13 distinct actual states.
The 4,096-byte state payload and 4,120-byte checked sidecar roundtripped
exactly; no properties or section origin lost. Only aggregate evidence is
shared. The Java server did not test player interaction or client rendering.
Typed state storage alone does not demonstrate that snow/grass/leaves/lever
behavior, scheduling, collision, visuals, redstone, or mods match Minecraft.
