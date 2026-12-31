# Executed official Java 1.21.8 headless smoke

After the owner explicitly agreed to the official server EULA, the Dot cloud
downloaded only the pinned dedicated Java server, verified its manifest
SHA-1 and exact length (57,555,044 B), and inspected server archive
metadata: no audio entries in the outer bundle or version server JAR.
No Minecraft client or audio assets were fetched. No game JAR, raw logs,
raw level files, or original world are distributed here.

Execution used Java 21.0.13.1, heap cap 1024 MiB, fixed seed 31415926,
view/simulation distance 3, loopback address/ephemeral port, online-mode
true, no players, no query/RCON/status. Server attempted an official
authentication public-key fetch, which failed; no player login was
attempted, and no fully network-isolated egress claim is made.

First run was **not** marked successful: verified startup and block edit,
observed real sprint log (180 TPS, 5.53 ms/tick) but parser expected older
wording and timed out, so no restart proof. Fixed parser to accept the exact
observed 1.21.8 wording as well as legacy wording; three format tests pass.
Reran in a new empty world/run directory, not the failed world's files.

| Second run stage | Actual result |
|---|---|
| Official version/ready | 1.21.8, internal Ready 19.391 s; subprocess wall 40.459 s |
| Force-load + fill & setblock | pass: 9 blocks filled; target block replaced |
| 200 tick sprint | server reported 166 TPS, 6.01 ms/tick; elapsed 1223.258 ms |
| Save flush & stop | pass; exit 0 |
| Restart same world | internal Ready 5.570 s; subprocess wall 24.212 s |
| Check unchanged expected block data after restart | pass; exit 0 |
| Final runner status | pass |

Peak Linux child resource-reported RSS 644,336 KiB (not Android PSS, not
whole-system memory, includes JVM/process lifecycle). This is a tiny
unoccupied server sprint, not sustained multiplayer throughput or client
frame rendering. No claims comparing Rust/FCL/mobile performance.

Independent local read-only Anvil probe after confirmed clean stop:
coordinates (1,100,1) stone, (2,100,2) emerald_block, (3,100,3) stone.
One decoded requested chunk, 24 block-state sections, 98,304 cells,
stone 8,604 and emerald_block 1. Count covers this chunk only; block-state
properties were ignored in this query. This proves an actual data path
from Minecraft simulation and its persisted world into our test tools,
not full world generation or mod compatibility. Only aggregate results
and deliberately authored small probe coordinates are documented, no
original MC level bytes or assets are committed.

## Nontrivial real section → Rust block ID comparison

The exact section at origin [0,96,0] was privately decoded from the
successful reference world: 4,096 cells, 4,087 air, 8 stone, 1 emerald_block,
three palette entries with empty properties. No raw private section is
committed. The strict Rust projection correctly rejected this section
without attempting native import: emerald_block is not registered.
Its known-ID air/non-air counts are a separate classification, not gameplay,
material, shape, collision or mesh equivalence.

A third, new isolated official test used the supported-marker fixture
(9 stone positions with center changed to dirt) under the same accepted local
testing scope. The actual server completed both boots, edited/verified,
ran 200 ticks (197 TPS, 5.07 ms/tick in that run; not a speed comparison),
saved and restarted, both exit codes 0. The independently read exact
saved section origin [0,96,0] contained 4,087 air, 8 stone, 1 dirt, all
empty block-state properties. **Strict native ID projection passed**:
4,096 imported cells verified, 24,576 total finite world cells checked
including outside-region air, native save/load 12,304 bytes exact.
No physical Android run. These are small intentionally controlled
real-server block-ID fixtures, not general MC simulation/worldgen,
property/state parity or Java mod support. The adapter also rejects
unrecognized IDs, malformed state indexes and strict-mode unsupported
properties; synthetic supported fixtures test all supported IDs.

Source commands for a separate fresh approved test:
```sh
python3 mc_server.py --jar /path/to/verified-server.jar --work-dir /tmp/new-supported --accept-eula --fixture supported-marker
python3 anvil_probe.py /tmp/new-supported/smoke-world/region --section 2 100 2 > /tmp/private-supported-section.json
rustc --edition=2024 -Copt-level=2 rust-adapter/main.rs -o /tmp/native-adapter
python3 rust-adapter/adapter.py --section /tmp/private-supported-section.json --rust-bin /tmp/native-adapter
```
