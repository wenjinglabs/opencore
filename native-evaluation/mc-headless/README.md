# Real Minecraft Java headless reference (not a replacement engine)

This is an independent reference harness for the user's Rust launcher/engine.
It must not be mistaken for the Android game runtime or a second production
engine. Its purpose is to obtain real game behavior and real server-side
world data from a licensed, isolated test instance without a UI, then check
our own implementation against defined small fixtures.

## Three separate testing layers

1. **Real dedicated Java server with `nogui`**: authoritative block state,
   chunk loading, tick/scheduled logic, entities/data, saving and reload.
   Server execution is the actual official Java server, not a synthetic
   world. It has no graphics UI by design and does not exercise client
   meshes, OpenGL/Vulkan, textures, frame pacing or client-only mods.
2. **Official GameTest**: Minecraft 1.21.5 documents a test-server entrypoint:
   `java -DbundlerMainClass=net.minecraft.gametest.Main -jar server.jar --packs mytestpacks`.
   It starts a test server, runs declared tests and exits. Exact 1.21.8
   behavior and test packages still require an approved run. A future
   Fabric server-only test pack should use independently authored test
   datapacks or test-only mods; a client-only integration pack is not a
   dedicated server workload. Do not silently delete client-only mods and
   call the remainder equivalent to the whole pack.
3. **Recorded real world/block fixture → Rust headless**: use selected
   Anvil/NBT data from the authorized local disposable MC world, map only
   explicitly supported native blocks (air/stone/grass/dirt etc.); preserve
   unsupported states as unknown rather than silently mapping them to air.
   Compare known block values, neighbor exposure, edits, save/reload;
   build our own mesh without a window. This tests the Rust method's inputs
   and outputs, not the real Minecraft client renderer or a fully
   compatible engine. A real client usually still needs a graphics context
   to run its ordinary rendering loop; Xvfb or software EGL is hidden/virtual
   rendering, not literally no render, and software timings are not
   Android GPU performance. True client-side render suppression would
   require a carefully scoped authorized test-only hook and validation of
   lifecycle, mixins, tick, network and input paths.

## Authorization gate and source pin

Official download page: https://www.minecraft.net/zh-hans/download/server .
Downloading official server software involves agreement to the
https://www.minecraft.net/zh-hans/eula and privacy policy. The preparatory
version manifest/metadata was read, but the server software is not downloaded
or executed before the owner's explicit approval. Metadata pin
`server-pin.json`: version 1.21.8, Java major 21, SHA-1 and size fixed.
The server program always requires a locally supplied official JAR and an
explicit acceptance flag; never distribute or commit the JAR, downloaded
libraries/assets, full worlds or reports containing user private data.
No Minecraft client/audio/assets fetched by this harness.

Run only in the user's Dot cloud, disposable work directory, loopback
binding and no public service. Do not connect players, use credentials,
open RCON/query, disable online authentication, or substitute a modded
server binary. Owner can provide an authorized local JAR instead of fetch.
For this pilot, fixed seed, view/simulation distance, bounded force-loaded
fixture chunk area and no player count; external load absent. Server-only
tick measurements are a controlled reference, not Minecraft client/FCL
FPS or Rust-vs-Java direct speed comparison. Correctness and exit
conditions must pass before reporting a performance observation. Preserve
the process errors/timeouts rather than fabricating pass results.

## Proposed initial reference workflow
- Launch empty disposable instance, wait until ready and confirm version.
- Seed/force load a tiny region; create deterministic small block pattern.
- Query exact expected blocks after edits and across a save/stop/restart.
- Capture server tick/sprint and process measurements only where supported.
- Optionally inspect the corresponding saved block states using read-only
  Anvil probe; export a tiny coordinate/state fixture only.
- Run the Rust test harness against a supported subset, and add new failing
  rules incrementally (e.g. block state properties, piston, redstone, fluid,
  scheduled tick, entity behavior). A small MC server fixture does not
  establish modpack compatibility or prove matching chunk generation.

## Reproduce the prepared harness
After explicit owner acceptance and locally obtaining the *exact* pinned
official server JAR, use the path to that file:

```sh
mkdir -p /tmp/opencore-mc-run
python3 mc_server.py --jar /path/to/verified-server.jar \
  --work-dir /tmp/opencore-mc-run --accept-eula --heap-mib 1024 \
  --sprint-ticks 200 > /tmp/opencore-mc-report.json
python3 anvil_probe.py /tmp/opencore-mc-run/smoke-world/region \
  --block 1 100 1 --block 2 100 2 --count minecraft:stone
```

The work directory must be new/empty. Production runner rejects anything
other than the pinned official digest/size and requires Java 21; verifies
copied bytes before writing the EULA marker. The server is bound to localhost
only, online-mode true, disabled query/RCON, no players; this does not prove
the server makes no outbound Java/OS requests. No graphical-client execution.
The marker-verified edit and save/stop/restart must succeed for the report to
pass. The read-only probe supports modern packed block ID palettes and
uniform sections, excludes states' properties from counts, bounds
decompression and refuses external chunks or unsupported compression.
Counts are only for saved sections of successfully requested chunks.

Tests without official software:
```sh
python3 -B qa/test_fake_runner.py
python3 -B qa/test_anvil_probe.py -q
```
Five runner test groups including 20 distinct adverse console/start/stop/
persistence/timeout cases passed with explicitly synthetic subprocess
fixtures. Ten synthetic Anvil test groups passed, including gzip/zlib/raw,
negative coordinates, 5/9 bit palettes and corrupted sectors, chunks or
decompression over limit. No actual official server start, EULA acceptance,
MC timing measurement or real world extraction has occurred in this
preparation phase. Synthetic fixture TPS values are not Minecraft data.

## Executed reference
See [actual official run](REAL-RUN.md). After explicit owner EULA acceptance,
the runner now completed an actual official no-UI 1.21.8 server smoke, edited
and saved blocks, ran 200 ticks, restarted and verified persisted IDs, and
the saved .mca was decoded independently. This supersedes the preparation-
only status above; the explicit EULA gate still applies to any future run.

### Selected real section → Rust adapter
The probe's explicit section mode reads one saved 16×16×16 block-state
section, preserving the full palette properties and 4,096 state indices
in x-fastest order. This private output stays local:

```sh
python3 -B anvil_probe.py /path/to/generated/world/region --section 2 100 2 > /tmp/private-section.json
rustc --edition=2024 -Copt-level=2 rust-adapter/main.rs -o /tmp/native-id-adapter
python3 -B rust-adapter/adapter.py --section /tmp/private-section.json --rust-bin /tmp/native-id-adapter
```

The finite Rust engine has only a small original registry. Unknown IDs and
unsupported properties are explicitly rejected; opt-in ID-only projection
for known material names is lossy, not equivalent MC gameplay state.
Independent synthetic tests compare all 4,096 imported and 24,576 finite
world cells and deterministic native 12,304-byte save/load. Actual test
section with emerald block is rejected because this ID is unsupported;
its separate occupancy-only counts do not assert material/shape/collision
equivalence. The section at y=80 was all air and accepted by the adapter;
this is a real but trivial fixture. Do not commit private section files,
raw NBT, original world files, or server JAR.
