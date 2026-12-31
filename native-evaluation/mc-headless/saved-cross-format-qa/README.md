# Saved-section cross-format correctness oracle (source-only)

This independently tests **existing read-only storage adapters**, not a new world import/renderer/gameplay feature. No native engine source or ABI, APK, original Minecraft world, or user saves changed. No Java client, official assets, or additional Minecraft run/download. The selected actual fixture is the already authorized/recovered 1.21.8 dedicated server **supported-marker** world, closed after successful first/flush and restart/clean exit (see [recovery note](../RECOVERY-2027-01-01.md)). Its saved bounded `level.dat` fields independently prove noise/overworld generator, not superflat. This is *not* the separate normal-world workload recovery attempt (that one timed out and remains failed), and no world-generation parity or fully egress-isolated server claim. The actual closed fixture is private. Existing pinned local official dedicated JAR SHA-1 and report provenance checked without launching Java or extracting assets.

## New oracle boundary

Fixed nine chunks across the signed zero boundary (four physical region files), two independently implemented prior NBT parsers, complete section records (absent block payload stays absent), and actual Rust ATIS importer/codec. For each section compare **every original canonical name+typed property identity at each cell**, not only occupancy, digest, or integer IDs. Both lean and claims encoded data decode exactly and new Python independent canonical re-encode agrees byte-for-byte with the Rust output. Unknown namespace, name or property combination remains its own exact framed identity, never air or default. Registry v2's exact 115 known numeric IDs are only **storage** classification, not supported gameplay.

Separately, an independent declaration enumerates legacy v1's 72 supported states: air/cave_air/void_air, stone, dirt, sand, emerald_block; grass_block(snowy), oak_log(axis), oak_leaves(distance/persistent/waterlogged), lever(face/facing/powered), snow(layers). Registry v1 is a different immutable one-byte storage registry; never interpret these codes as native game IDs. Exact supported v1 subset has complete canonical echo, signed origin and MCSR save/load of the existing native CLI. For any unsupported used v1 state, entire section must refuse: the new checker compares **every expected rejection index and reason** against raw actual native response, not merely count or selected sample. Supported cells in that refused section are not projected. It distinctly refuses incompatible legacy text grammar *before* serialization (e.g. printable property delimiters valid in framed ATIS but unsafe/noncanonical in TSV), and caps expanded requests before canonical rows. No lossy translation, no unsupported mod execution or gameplay claim. Unused unknown identities are retained in ATIS even where legacy v1 ignores unused cell palette values, consistent with existing contracts.

Memory bounds: existing strict region and inflatable input caps, one selected chunk processed at a time, fixed ≤128 section records/4096 cells per section and two native profile frames at a time in the trusted bounded private codec QA CLI, legacy ≤2MiB request and bounded trusted response. Private Python test structures are deliberately materialized; no whole-process RSS/performance claim. Closed region file hashes/metadata checked before and after, no raw cell arrays or state names/actual coordinates/paths/hashes in result. Only aggregate counts. Inputs must be the approved private closed generated fixture or authored synthetic NBT, not arbitrary user files. The trusted binaries are built from existing local repository exact code; no command executes official Minecraft or touches a running server. Host tests pinned CPUs2/3 solely to avoid interfering with other measurements; these are untimed correctness tests.

## Actual closed fixture result

- 9/9 selected chunks, 4 regions, 216 complete block sections, **884,736 cells** exact in both ATIS profiles. Negative-coordinate coverage from both horizontal axes and 36 negative-Y sections. 135,939 cells had nonempty typed properties.
- 702,587 cells exactly map to the fixed v2 builtin storage table; 182,149 remain explicit unsupported identities. The latter are retained losslessly by ATIS, not made playable/renderable. Lean 225,144 bytes, claims 227,494 bytes, deterministic overhead 2×1,175 local palette entries; these are exchange bytes only, not memory/RSS claims.
- Legacy v1: 135 sections/552,960 cells roundtrip exactly. 81 full sections rejected as required: 185,293 exact rejection indices (184,719 unknown_id, 574 property_keys); the remaining 146,483 supported cells in those rejected sections were **not** projected. Complete 884,736-cell coverage without implicit fallback. Region/level metadata bytes unchanged.

Synthetic tests: six all-72-state actual NBT sections with signed region edge/extreme origins, reordered typed properties, duplicate exact palette and unused unknown, distinct absent payload; a mixed v2-known/v1-unsupported and malformed-property section, exact per-index reason; two distinct delimiter identities preserved in ATIS but legacy text preflight refuses; eight malformed coordinate/origin/index/duplicate/truncated/trailing native inputs rejected with zero partial stdout; four forged legacy responses refused. All synthetic inputs authored source-only, no proprietary content.

## Run

Build existing trusted Rust CLI offline with local verified toolchain, target outside repo:

```sh
CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=<private-build-dir> cargo build \
 --manifest-path ../../anvil-typed-import/Cargo.toml --release --offline --locked \
 --bin anvil-import-codec-probe
rustc --edition=2024 -C opt-level=2 -C overflow-checks=yes \
 ../rust-adapter/state_main.rs -o <private-legacy-bin>
python3 -B test_cross.py --atis <private-ATIS-bin> --legacy <private-legacy-bin>
python3 -B cross.py --atis <private-ATIS-bin> --legacy <private-legacy-bin> \
 --closed-world <approved-closed-supported-marker-world> \
 --report <actual-private-first-restart-report.json> --jar <existing-pinned-local-server.jar>
```

Outputs only sanitized aggregate JSON. `results/actual.json` and `results/synthetic.json` are actual host test evidence, not Android execution or full modpack support. Do not commit private JAR/NBT/region/section/report/log files.
