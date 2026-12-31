# Isolated observer pending-tick snapshot study

Source-only original observer model storage. Not a general Minecraft
scheduled-tick import/export, actual disk store, game save integration,
or Android production change.

## Real controlled vanilla reference

Prior authorized local pinned Java 1.21.8 dedicated server with no UI
or players; [pending fixture](../mc-headless/pending_block_tick_fixture.py).
Freeze an isolated already-settled observer facing east. Change its
watched air→stone at offset0, verify unpowered, step exactly one
game tick and verify still unpowered; save-all flush while game time
remains frozen, then clean stop. Preserve the authored disposable
closed region privately before restart.

Exact closed selected block state was observer unpowered and watch
stone, with one root `block_ticks` record at observer position:
identifier minecraft:observer, priority0, relative delay1.
The separate bounded selected NBT visitor validates root x/z, exact
list record types/fields, bounded count, duplicate identity and
coordinate consistency; it does not retain unrelated root tags.
2 authored synthetic parser groups passed (valid positive/negative
coords/empty and 16 malformed cases).

Restart clean. First frozen observation game time advanced from84
(frozen save) to85, observer still unpowered; after a controlled
settle the exact final closed state is unpowered, source stone,
no target pending record. This establishes **pending block tick saved
in the closed world and absent after restart/settle**. It does not
show the full resumed pulse timeline, infer that the exact event
executed at game time85, or generalize to all chunks/priority/lock
ordering. No raw closed region/log or game JAR published.

## Original snapshot OPS1

`prepare.py` checks exact approved observer Bank source SHA256
c0244ffa5bdca8da4a9d6cce362f79829657e3d36f8fffdb5bf092ed5314da5f
and existing guarded IEEE CRC source SHA256
a8fc41c4abd0a070a0b1042935b07a4c41791e0210ee5be7c86d446e3315acf9,
then appends a narrow extension in temporary source and copies
the exact CRC backend. Existing original source unchanged.

Canonical little-endian header36 B: magic OPS1, version1 + zero
reserved bytes, exact nonzero local world16 (not user/device ID),
absolute clock u64, count u32 (1..4096). One byte per node:
bit0 watched, bit1 powered, bits2..3 pending remaining game
ticks (0/1/2), high bits zero. Powered requires nonzero due.
Pending rising must also have room for its future off edge;
checked absolute reconstruction, never wrap or skip a game tick.
Trailing IEEE CRC32. This is an original narrow fixed-delay
observer with no generic priority, topology or event-key semantics.
World ID is accidental compatibility binding, not authentication.

Decode validates every flag, future tick and identity before
fallible bounded backing allocation; reconstruct exact original
Bank states and optional active/adaptive bitset using private fields
in the pinned module. Same absolute clock/time regardless of wall
downtime, no event is silently advanced or discarded; representation
can be explicitly selected on reopen. No actual persistence or file
writes here. Near-MAX, hostile CRC/flags/identity/count, full4096,
authored actual-relative delay1 trace, random 40k ticks/reopen
same three modes, inherited source+CRC: 7 Rust groups pass.
ARM64 Android object compile-only.

## Host paired memory-codec comparison

Four authored 4096-node shapes (idle, sparse pending, mixed
pending/powered, dense pending); exact same state/absolute clock
verified. A is synthetic checked 16-byte/node uncompressed
reference wire (watched/powered/due flag, absolute due, reserved),
B OPS1. Both same bounded world/clock, exact deterministic
IEEE CRC backend and full field validation, decoder two passes before
publication. A is a study format, NOT actual Minecraft or an existing
App format. 64 operations/sample, balanced 12 AB/BA pairs per case
on two host CPU affinities, no disk. Exact bytes and logical
reconstructed state checks outside time; no actual phone.

Wire 65,576→4,136 B (**−93.69%**), logical payload not OS memory.
Paired thread CPU median B/A:

| Shape | Encode CPU5/8 | Decode CPU5/8 |
|---|---:|---:|
| Idle | −88.31 / −90.06% | −84.77 / −89.15% |
| Sparse | −88.05 / −83.20% | −87.02 / −85.90% |
| Mixed | −87.20 / −80.95% | −88.76 / −83.10% |
| Dense | −86.53 / −83.88% | −85.02 / −87.73% |

Smaller wire and these synthetic CPU savings are not proof of real
disk latency, process RSS, game tick, FPS/power or all scheduled
events. Preserve other event semantics; no default production
adoption. Raw [CPU5](results/host5.csv), [CPU8](results/host8.csv),
192 pairs. Reproduce in unused private scratch:

```sh
python3 -B prepare.py /tmp/unique/observer.rs
rustc --edition=2024 -O --test /tmp/unique/observer.rs -o /tmp/unique/tests
/tmp/unique/tests
cat /tmp/unique/observer.rs probe.rs > /tmp/unique/probe.rs
rustc --edition=2024 -O /tmp/unique/probe.rs -o /tmp/unique/probe
taskset -c 5 /tmp/unique/probe > /tmp/unique/host.csv
rustc --edition=2024 -O --target aarch64-linux-android --crate-type lib --emit=obj /tmp/unique/observer.rs -o /tmp/unique/observer-arm.o
```
