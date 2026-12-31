# Isolated 0.25 F256 native integration preparation (selected separate archives)

Source-only experiment and actual native integration proof. The existing
0.24 release remains unchanged. This is not an APK, Android Activity,
signed update, account/telemetry or general Minecraft Java/modpack
compatibility. Only original authored native content and synthetic
private worlds were used. All actual builds and tests were on Dot cloud
x86_64; ARM64 was cross-linked with the pinned toolchain, not measured on
a phone.

## Exact restored inputs, source closure and modes

The cloud scratch reset removed previous unpublished artifacts. The
authorized released 0.24 Core ZIP was recovered exactly:
SHA256 `7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834`.
Its 272 native source leaves match the original frozen manifest and
shipped old100 ARM64 DSO SHA `8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1`.

`prepare.py` verifies the exact old source set and bytes, the complete
frozen D224 manifest (including 18 omitted immutable proof/support
leaves), and three F256 manifests (41 leaves). It stages **331** source
leaves, changes only the old native builder and JNI map, and adds exactly
26 finite exports to the previous100. Separate and common variants differ
only in the staged builder; their 126-name JNI map is identical. Both
generated actual common source comparisons pass 22 explicit and 18
nested engine modules after scratch #[path] rebasing only. The read-only
RO3D archive remains separate; the earlier RO3D+D224 common attempt was
not adopted. No frozen source pins were relaxed.

Source permissions are independently checked: exact ZIP metadata gives
32 executable/240 regular old native leaves; 59 newly added tracked
frozen leaves give 12 executable/47 regular. The pinned
`results/source-331.modes` is applied only to new staging directories:
44 executable, 287 regular. Byte manifest unchanged. The original
extraction/build had lost executable bits on 31 old scripts (all tools
were invoked through explicit interpreters); fresh mode-correct staging
fixes packaging source permissions without touching any active build
or changing bytes. Mode audit is distinct from ELF/source byte proof.
No private worlds, raw logs, binaries or test helpers packaged here.

## Actual native integration

Rust 1.97.0 / official locked NDK r27c (27.2.12479018, clang18.0.3),
Android API29, actual AArch64 DSO. Old five rebuilt static archives
match the previous canonical 0.24 archive pins byte-for-byte and actual
old100 relink compares exactly to the released DSO.

| Actual ARM DSO | Bytes | SHA256 prefix | JNI |
|---|---:|---|---:|
| Rebuilt released 0.24 | 1,456,488 | 8fc74158 | 100 |
| Separate A/B | **1,873,544** | **8e4e1144** | **126** |
| Common52 A/B | 1,696,480 | 0db66a49 | 126 |

Both separate and common A/B independently rebuilt link outputs are
byte-identical within variant. Four PT_LOAD aligned 16KiB, GNU_STACK RW
non-executable, no TEXTREL, same six dynamic dependencies
(GLESv3/EGL/log/dl/m/c), exact expected scoped JNI exports, host-only
helpers excluded. Full artifact hashes and expected exports retained.

Separate retains the **exact old five archive bytes** and adds the
isolated F256 static archive, linked into **one** actual DSO. Common
shares D224/F256 engine modules in one crate, retains exact other four
archives, and separately stores per-route state. No additional active
owner/lease is granted in either case. The independent Common B full
build rebuilds all four retained old archives from the exact equivalent
staged source. Separate B independently rebuilds the two D224/F256
archives from its own fresh stage, checks all six archive bytes, then
actual C relink compares exact to Separate A. Reusing the independently
rebuilt Common B old four here avoids a third identical compilation;
each of the six final input archives is independently source-rebuilt.
The first B finish checker erroneously expected common and separate
export-map bytes to differ; it correctly stopped before link. Both
maps intentionally match; the corrected strict checker requires
exactly one different builder leaf, identical file set and all hashes,
then freshly regenerates only C wrappers and relinks from the retained
independently compiled B archives. Their exact bytes were not replaced
or re-created by copying A. This corrected actual finish passed.

## Full actual host regression and exact Java controller

The rebuilt old100 host is path-specific, not the shipped ARM binary.
The NDK JNI header, old host export map, both legacy EGL test helpers,
and all29 pinned previous Java class-file bytes match the old archived
pins. Old100 host exact121 exports = 100 actual JNI +21 host-only
helpers. Each combined126 host exact153 =126 actual JNI +27
explicitly host-only helpers. No helper in Android export map.

All three actual host native suites (old100, separate126, common126)
completed with exit0. Original Rust core36/36 and streaming31/31.
Each legacy group includes typed inspection72 states, typed viewer and
VXL, palette/typed slots, NMOD1, streaming14,696, durable SWD1 1,830 +
second JVM281, independent88, original finite NWP1 actual two-JVM,
read-only3D 74,158 +184, default pbuffer2,709, and exact same-JVM
old-path isolation. Prior D224 actual37,912 checks/24 exact
RGBA+D24 frames/20 accepted swaps, independent profile41,946 checks
(57,600 exact pixels), and parked SWD1/RO3D/VXL unchanged. In each
combined variant F256 actual1,941 JNI checks, 12 exact RGBA8+D24
frames (230,400 pixels), 12 accepted explicit pbuffer swaps,
4 crafts/3 paid placements/1 no-drop removal, signed seams and
actual pair faults/reopen. Sequential D224→F256 in the same single
DSO preserves 12 old complete SWD2 primary files byte-for-byte; the
inherited test message says "shared-module DSO" for both experimental
variants, referring to one DSO, not the common52 Rust archive layout.
F256 independent1,126 predicates, nine exact frames/swaps across
three profiles, identical paired saves/final color/depth and tiny
far-shift unchanged refusal. No native JNI warning/assertion/exception
line. No Android display or device claim.

An additional run regenerates the exact committed F256 typed Java
controller, verifies its pinned bytes, compiles SDK Java8, passes
32,249 semantic and 40 fake authority checks. Each actual combined
host runs283 session assertions /70 JNI /4+4 EGL creates/destroys /
10 draws /10 accepted pbuffer swaps /6 deliberate crafts /1 paid
placement /1 no-drop removal. Still no Activity/manifest or real
Android execution proof.

## Measured choice: separate, not common default

Common saves 177,064 bytes (9.45%) of native code-file size versus
separate, not process RSS, heap, phone power or frame rate. 128
actual paired JDK route runs (64 balanced AB/BA pairs, two CPU
affinities) compare one active synthetic route at a time. Hot = 512
authoritative look/move + exact Info requests. Cold = eight full
signed disjoint teleports, each exactly18 staged sections and commit.
Actual Mesa pbuffer initialization, fixed seed/pose, bounded warmup
outside timer, no draw in timer, no world/inventory mutation or save.
All paired state/counter digests exact. Thread CPU includes JNI
and caller Info cost, not pure native function latency. Wall includes
scheduling. JDK checks and concurrent shared-cloud compilation/tests
induce strong noise; eight samples/group mean nearest-rank p95 is
only the observed maximum, not a stable tail estimate.

Paired median thread CPU change common vs separate:

| Route | CPU0 | CPU1 |
|---|---:|---:|
| D224 hot | +20.4% | −8.9% |
| D224 cold | −0.1% | −18.7% |
| F256 hot | −31.0% | −16.5% |
| F256 cold | −38.8% | −38.2% |

D224 has mixed direction and strongly adverse noisy individual pairs
(including +142% and +1363% hot paired CPU extremes), not robust
nonregression. F256 gains in this scoped host test do not establish
all-path or on-device improvement. Preserve **separate archives** as
the candidate selection: maintain exact previous D224 layout instead
of changing it for file-size savings. Common remains an experimental
comparison, not selected production default. Raw128 and summary16
timing rows included; no performance comparison with Minecraft Java,
FCL, real-game GPU, physical RAM, heat or battery.

## Reproduce in isolated scratch

Use the exact authorized 0.24 Core ZIP and its extracted source/native
DSO (bounded regular member extraction; no user save), pinned Rust /
NDK / JDK / SDK. All output directories must be external new scratch.

```sh
python3 -B prepare.py EXACT_024_CORE_EXTRACT/source MODE_CORRECT separate
python3 -B tests/verify-mode-closure.py EXACT_024_CORE_ZIP MODE_CORRECT
python3 -B tests/closure-negative.py EXACT_024_CORE_EXTRACT/source OTHER_SCRATCH

RUSTC=... NDK=... bash build-arm.sh EXACT_024_CORE_EXTRACT ARM_PROOF
RUSTC=... NDK=... bash build-separate-B.sh EXACT_024_CORE_EXTRACT ARM_PROOF SEPARATE_B_PROOF

RUSTC=... NDK=... JAVAC=... bash build-host.sh EXACT_024_CORE_EXTRACT HOST_PROOF
JAVAC=... ANDROID_JAR=... bash run-f256-session-host.sh HOST_PROOF SESSION_PROOF
JAVAC=... python3 -B run-cpu-pairs.py HOST_PROOF 0,1 CPU_PROOF
```

Select allowed distinct affinity IDs available on the test host. The
finish-only recovery helper verifies bytes but does not itself establish
independent Rust compilation; invoke `build-separate-B.sh` from empty
scratch for that provenance. Actual package/sign/install/update and
the separate finite Activity's strict shared-entry gate still require
their own review. No production source edits made by this study.
