# Independent review: layout dispatch and Android ARM64 CLI

Fixed Starling source revision 97dd36553a67cbd7af3038603464f7725b9efaa0. Exact source sides.rs Git blob 42e0954715625405fcb201252fd9b0f1c1a3a147. Carry the pinned MIT license/copyright and other separately scoped notices; no game assets or binaries are included by these review scripts.

## Adaptive draw paths: correctness is not sufficient for adoption

D1 frozen 0b99d33ce2d12fc75c3811125fc2acb7b72eb504be6874162680cc9d2c714566 routes ungrouped meshes with Part::All or unsplit material to the earlier fixed-bucket B; otherwise to bitset C in a separate non-inlined helper. D3 alternate 6229d148b7efa46188c9481985bc04ae07f668bfd67e099d40c9a60d2f971ede instead inline-marks the helper and sends every() directly to bitset. Stateless dispatch is driven only by mesh layout/material request; no hardware inference, timers, persistent policies or background-learning costs. Both paths use pure visibility predicates at actual public callers. Occupied/selected are at most 14 bits, first ≤13, stop ≤14 and strictly greater than first. No mesh encoding or thresholds change.

`review_raw_ends.py` reproduced exact ordered draw callbacks against original for each patch's runs(), **26,214,400 comparisons per patch** including all 2×2 grouped/split flags, all parts, 128 visibility masks, nonmonotone/repeated raw endpoints and u32 extrema (release wrapping). This is supplemental to legal-input QA and does not authorize accepting malformed cache data. D3 every() changes routing but still uses the same all-true bitset predicate; ordinary QA and source reasoning cover that public path, not a separate raw-every probe.

Combining two good paths can still hurt: new branch placement, call overhead, inlining and code footprint are costs. D1 has measured regressions relative to the previously best path (including sparse, empty, material-filtered). D3 is another trial, not proven production optimization. Retain separate B/C candidates until representative on-device data chooses policy.

Evidence from pinned renderer source:
- crates/horizon-client-render/src/gfx.rs Git blob 44fd07903050220730a8476fb9cefe9409e78507, lines 343–352: Android defaults direct rather than indirect per-section draws; flat path differs. Metal or Adreno Vulkan selects separate solid passes; lines 5028–5030 group parts accordingly. Thus Snapdragon/Adreno may primarily use grouped bitset branch; no single-pass assumption for every Android device. Real device/adapter settings and draw-call topology matter.
- same gfx.rs ~9011–9032: GPU frame is allowed only with enabled GPU culling, not title, pack terrain, shadow, water mirror or displacement. ~13343–13363 CPU facing_runs_from calls visible_from or every according to eye; camera origin/mirror handling preserved. Actual shader/GPU drawing can bypass these CPU costs. No measured real scene distribution.
- gfx/gpu_culling.rs Git blob 4572ccf3f76a933ce5b9b19c33bcb6961620f7a6 lines 137–148 uses Sides::thresholds instead, clipping ends and returning unchanged for grouped.
- gfx/flat.rs Git blob 65368c2d859bd26c1c28f21c41b178e493a4d57a; pinned gfx.rs:337–339 notes flat frames Adreno Vulkan from 512 sections and PowerVR always; not per-section direct draws in those conditions.
These are source observations, not a current user phone render trace.

## ARM CLI and validator

Actual linked padding CLI SHA-256 a0659f998f2fa440b8f65305d2513d871db873457228f95bade6e8491db050f4. Independently readelf/file inspected ELF64 little-endian AArch64 ET_DYN, entry 0x1a110 inside R+X PT_LOAD, interpreter /system/bin/linker64, Android note API29 NDK r27c build12479018, DF_1_PIE/NOW, DT_NEEDED libc.so/libdl.so only, nonexecutable GNU_STACK RW, GNU_RELRO. Four PT_LOAD alignments 0x4000 and p_vaddr/p_offset congruent; rounded 16KiB virtual page-index ranges [0,6),[6,23),[23,25),[25,26) do not overlap. Debug info remains; stripping changes artifact hash, requires separate verification. This is an actual Android link and structural validation, not execution, real 16KiB loader test, Android APK alignment, device performance, or security attestation.

Independent `check_cli_artifacts.py` against final checker/validator:
- Actual linked artifact accepted, 19 deliberately malformed program-header/ABI/entry/alignment/interpreter/dynamic cases rejected without success line, optimized Python ELF checker fails closed.
- Final report validator 7e93b7017a56ff963310546381c767a7555e132c390fa8be92b3b69fe4995d6f uses explicit runtime conditions (no optimization bypass), <=65536-byte read, unique keys, exact field sets, nonfinite constants rejected, positive u64s, expected provenance/digests/counts/order. Genuine host quick report accepted. Host not accepted as Android. 21 crafted invalid report forms rejected; all field mutations also rejected under -O, no partial metrics. CPU serial measured sum bounded by (elapsed floor(ms)+1)*1e6 tested on both sides of boundary. Tests synthesize bad reports locally only; none are phone data.
- This prevents malformed, structurally impossible inputs, not forged plausible timings. A report can state Android tags and correct digests without executing on a phone; no cryptographic hardware attestation. The u64 range is a storage bound, not a recommended max realistic duration; use actual user-reported conditions, sanity-check elapsed duration, thermal/setup and repeated controls before any performance claim.

Reproduce with verified source and paths, not running the ARM executable:

    python3 check_cli_artifacts.py check_elf.py validate.py /path/to/linked-cli /path/to/host-quick.json
    python3 review_raw_ends.py /path/to/sides.rs /path/to/adaptive.patch /path/to/rustc

## Other candidate (static inspection only)

New bounded successful-prefix bitmap 33d502787de69ada74ae4b01bdb60c54f206ec7bb04b8d13a720ee916b6cf86f uses <=32768 flag cells, 192 bits per six-word slot, <=171 slots, word=(i/32)%6 and bit=i%32. Flags and immutable cached success records separate via split_at; first successful words within bounding prefix are consumed in matching order, later cache exhaustion or beyond flag bound recomputes. Failed prefix known flag false requires no recomputation. Original strict profitability/short-tint and final exact reserve preserved by inspection. New flag init/scan cost is not universally beneficial. I did not execute new allocation/bitmap oracle; development/test agents cover runtime results. No claim of RSS, OOM recovery or adoption by static review alone.
