# Immediate-fit gate for GPU terrain page growth (experimental)

This is a source patch to the historical Starling arena allocator, **not a live engine integration**. After first-fit cannot place a request in existing pages, the newest eligible page can only satisfy it by appending capacity to the contiguous free suffix. Check the actual rounded/clamped growth target first. If the extension already suffices, do not query the tree; otherwise inspect only the last free range and require that it ends at the old capacity. If it cannot fit, proceed straight to the existing new-page path. The original grow failure, fallback allocation, closing-page check, and return contract remain in place. Actual placements, future compaction and copying, optional metadata, and subsequent allocation success are not guaranteed identical between policies.

The only two changes are the gate in `alloc` and moving identical target normalization from the private `grow` to its sole caller; the pin-verified file is the authority. Almost all branches and the rare extra B-tree lookup above are in the path where existing pages have failed to satisfy an allocation, not the normal draw loop. A fillable growth still copies an entire live page. No physical GPU performance or memory bounds follow from the predicate.

## Inputs and rights

Use only [starling-client/starling at 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0) for this experiment. The [root LICENSE](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/LICENSE) is MIT, copyright (c) 2026 Ludovic Marie and the Horizon contributors. The pinned [THIRD_PARTY_NOTICES.md, Horizon Android performance work](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/THIRD_PARTY_NOTICES.md#horizon-android-performance-work) explicitly lists the terrain arena's Android cap, spare, and prewarm as MIT adaptations from Vasysik/horizon-android. The [file](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/gfx/arena.rs) itself documents this attribution. The matching upstream license and notice text should travel with any distribution of the covered source. This patch ships the MIT notice; the probe requires the hash-checked complete notices as an input. This scoped check is not a license conclusion for new releases, wgpu, game content, dependencies, or the entire application. No renderer/game assets or upstream replacement module accompany the patch.

| Input | SHA-256 |
| --- | --- |
| Historical `arena.rs` | `347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47` |
| MIT LICENSE | `b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df` |
| THIRD_PARTY_NOTICES.md | `7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a` |
| `growth.patch` | `e345d23e3eb89a4c393082b63f86feac3c268189888f4bb21f2bf18eca0edd70` |
| Patched `arena.rs` | `a4e83f80aedfa959de9973e6770a7b62813288f14eb8cc53f2bf1914d908ade0` |

## Reproduce offline after acquiring the three pinned inputs

With a Rust toolchain supporting the pinned source (verified 1.97.0), Python 3 and GNU patch:

```sh
python3 source_probe.py /path/to/arena.rs --license /path/to/LICENSE \
  --notices /path/to/THIRD_PARTY_NOTICES.md --output fresh-results
diff -u expected/baseline.csv fresh-results/baseline.csv
diff -u expected/candidate.csv fresh-results/candidate.csv
```

Use `--rustc /path/to/rustc` to specify a compiler. Append `--android-object` with the matching `aarch64-linux-android` standard library installed to generate and verify the ELF machine/type for each mock, not to execute on Android. Source, patch, result and notices hashes are checked before compile. Patched copies and binaries stay in a temporary directory. Output must be new or empty.

## Evidence

All 19 scenarios run against **the full pinned module** compiled as ordinary Rust with its production cfg, including the real allocator selection, grow, release, copy sizes, spare reuse, geometry/sidecar creation logic, spill fallback, and driver error scope calls. The additional probe adds markers to sparse mock buffers at both ends of each allocation, then checks these markers, any surviving sidecar markers, disjoint live allocations, sorted coalesced free ranges, capacity conservation and copy bounds. It imposes the ARM64 Android 32 MiB regular-page policy in the host fixture. The marker model applies copies immediately, in recorded order; it does not exercise asynchronous submission, full rendering or driver synchronization. A fresh mock is used for each scenario. The pinned file's original `cfg(test)` GPU suite is **not** executed. The only required code from the upstream repository is the hash-checked source input. Rust objects for both mock variants were produced for Android AArch64; no GPU, phone, real pack or physical residency measurement is represented.

Examples from the raw CSVs (MiB=2^20 bytes; values baseline → candidate):

| Scenario | Recorded geometry copy | Final logical bytes of pages | Observation |
| --- | ---: | ---: | --- |
| 24 MiB old, 0.5 MiB tail, 10 MiB request, 32 MiB ceiling | 24 → 0 | 42 → 34 | Geometry buffer requests by size (successful byte volume) 42 → 10 MiB |
| Same, shader metadata enabled | 24 → 0 | 63 → 51 | Another 12 → 0 MiB in sidecar copies |
| Same, but 2 MiB tail | 24 → 24 | 32 → 32 | Exact fit retained, including an unrounded request |
| Follow the 0.5 MiB-tail case with another 1 MiB | 24 → 10 | 42 → 44 | Lower copying, but larger final allocation |
| Full 16 MiB → request 24 MiB → request 8 MiB | **16 → 24** | 56 → 48 | The old early growth would have accommodated the last request |
| Old geometry 24 MiB with sidecar, futile grow's 16 MiB sidecar denied | 24 → 0 | 47 → 51 | More metadata is preserved: the old sidecar survives in the candidate; it disappears in the baseline |

CSV `alloc_attempts`/creation volumes are changes after fixture setup and include the source and geometry buffer create calls (source volume separately reported). Failed driver calls count injected mock rejections. Final `live_page_bytes` is the pinned `Arena::bytes()`: **only live page geometry plus their current sidecars**. It is neither total issued bytes nor an overlap maximum; it excludes spares, old buffers still in encoders, and retired/driver allocations. Mock buffers only store marker values, not their nominal size. Timing a mock here would not test drivers or render frames, and no FPS or speedup is inferred.

This mechanism is appropriate to trial behind a policy choice; a proof of immediate infeasibility alone cannot establish best whole-trace behavior. Evaluate actual equal-output Android traces for per-request/whole-session copy volume, logical peak by ownership, spare/retired usage, spill, geometry/sidecar allocation failures and frame tails before making it the production default.
