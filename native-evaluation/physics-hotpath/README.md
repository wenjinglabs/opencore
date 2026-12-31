# Exact contact-bisection optimization (actual playable Rust engine)

**Recommendation:** integrate only the isolated, reviewed contact-only patch
after normal Android build/device testing. It retains every original
position, collision outcome, physics substep and edit in the tested routes.
Do not extrapolate the verified host hot-path gain into whole-game FPS or
phone power results.

## Why this branch

Baseline is the actual current playable OpenCore game.rs, SHA256
`7547174fadbe44c99efb8c9cdcd618db2a2efac76e1b7a81d984f9dca4a8a2db`
(from c45a351ad495cb8c7b1bc23f3d0ae4f40ce5354e).
Baseline source and candidate include **only additional test accessors** at
the bottom to compare private vertical speed and direct ray/collision calls.
The apply-ready `contact-bisect.patch` removes those accessors, changes only
`native-evaluation/voxel-opt/native/game.rs`, and leaves world.rs unchanged.
The production candidate SHA256 is
`8edbd84dca8ff690a2790938774095e25a8a31fb2bd3f413f1c82c53650f554b`.

Instrumented count-only profiles over deterministic 100,000-step routes
separately identify collision bisection, not touch ray or trig, as the
dominant hot path under contact. In the wall+jump fixture baseline
3,375,431 collides calls include 2,679,856 eight-iteration bisection probes;
in mixed terrain, 2,733,537 includes 2,034,528 bisection probes. These counts
are not instrumented CPU timing. Idle/free walking and repeated touch
place/remove/miss exercise controls with zero bisections, providing
important negative controls.

The original move_axis computes target once, tests collides, and on
collision performs eight bisection steps. Within that binary search the
world is immutable and two coordinates never change. The candidate retains
exactly the same eight floating arithmetic probes, target formula and final
position calculation, but:

1. On the already-collided contact-only branch, compute two invariant
   voxel intervals once, using exactly the original floor arithmetic.
2. On every bisection probe retain the original continuous wall/bottom/sky
   bounds check (those conditions are **not** cached).
3. For a probe inside those bounds compute the moving-axis integer min/max
   with the original formula. For this fixed world and fixed other
   intervals, the pair uniquely determines occupancy query result. Memoize
   the last blocked and free exact keys, seed the blocked key from the
   original collision if it was occupancy and not a wall.
4. On any key miss, execute the same original iteration/order/solid
   predicate over the full integer AABB.

Initial free-movement collision test, dt substeps, gravity, jumping, raycast,
edit/world mutation, view-projection and save format are unchanged.
Small local scalar stack cache only, no heap allocation, no unsafe access,
no quantized coordinates, no skipped physics probes, no global/stale cache.
A noinline helper keeps additional contact-only code off the successful
free-movement fast path. Do not make the companion continuous-bounds
predicate drift from the original collision bounds; direct oracle covers
floor/sky/wall and voxel-edge probes.

Count-only candidate instrumented profile verifies bisection arithmetic
count unchanged:
- wall+jump: 2,679,856 probes: 2,678,952 blocked-key hits, 701 free-key hits,
  203 occupancy cache-miss queries (435 cell probes).
- mixed terrain: 2,034,528 probes: 401,458 continuous wall-boundary hits,
  1,624,403 blocked-key hits, 6,317 free-key hits, 2,350 occupancy queries
  (6,724 cells).
The original initial contact query is still executed. Count difference is
not a promise that CPU cycles drop proportionally.

## Correctness / reproduce

Official Rust 1.97.0 LLVM22.1.6, Linux Xeon Platinum 8573C x86_64 shared
cloud, -Copt-level=3 -Ccodegen-units=1; same binary for both versions.
The six deterministic routes respectively idle terrain, walk a flat
square, hit enclosing walls/jump, mixed terrain movement/touch,
place/remove alternating on real ray targets, and skyward ray miss.
The place/remove fixture accepts exactly 100,000 edits in 100,000 steps.
Mixed fixture accepts 235 edits. Baseline and candidate get the same
world/save bytes, pose and control sequence.

```sh
export RUSTC=/verified/rustc
./build.sh host /tmp/physics-exp
/tmp/physics-exp/core-tests --test-threads=1
/tmp/physics-exp/profile
/tmp/physics-exp/profile-candidate
taskset -c 4 /tmp/physics-exp/paired 12 100000 > paired-final-core4.csv
taskset -c 2 /tmp/physics-exp/paired 12 100000 > paired-final-core2.csv
python3 summarize.py paired-final-core4.csv
NDK=/verified/android-ndk-r27c ./build.sh android /tmp/physics-arm
```

The paired executable first runs direct oracle (120,000 exact collision/axis
moves, 40,000 direct ray tests, nonfinite control sanitization), and compares
all six 100,000-step route state floats by bit pattern including private
vertical speed, world/chunk revisions on every step, all dense world bytes
on edits, save bytes and projection matrices at checkpoints and end.
Each timed pair also asserts identical final state, full save and revisions.
16 unit tests pass (baseline, candidate, original world).
Independent reviewer verified 700,000 axis/ULP boundary probes and
350,000 full steps with bit-exact player/vertical/view matrix, 19,462 save-byte
comparisons, seven worlds including invalid/sanitized controls. No mismatch.
`--oracle-only` performs the direct/route oracles without timing.

Final standalone probe also **cross-linked** for ARM64 Android API29
with verified NDK r27c, all four PT_LOAD 16KiB; no Android-device execution.

## Host CPU evidence

Each timed arm runs the full 100,000-step route from a reset state, warmed
function paths off-clock. 12 balanced alternating AB/BA pairs per route per
affinity. CPU clock is CLOCK_THREAD_CPUTIME_ID, timing windows are 100 steps
to amortize timer cost. **P95 below is of 100-step window mean CPU time,
not individual-step latency, frame P99, or render performance.**
Median paired change is median B/A CPU-sum ratio for each pair.
Two final runs total 14.4 million steps per arm. The inline pilot is retained
separately in summary-core4.json/summary-core2.json; the final noinline helper
and its data are summary-final-core4.json/summary-final-core2.json. All raw
CSV large files retained locally by hash, no filtering. Negative %=less CPU.

| Route | Final paired CPU sum median % (core4 / core2) | Final P95 CPU window % (core4 / core2) |
|---|---:|---:|
| idle | -19.82 / -1.39 | -7.28 / -12.39 |
| flat walk | +0.39 / -9.20 | -1.53 / -23.68 |
| wall+jump | **-37.71 / -37.64** | **-37.55 / -48.58** |
| mixed terrain | **-33.77 / -38.59** | **-46.39 / -41.60** |
| touch edit | -4.23 / -5.72 | -1.23 / +0.12 |
| touch miss | -5.84 / +0.95 | -23.46 / -2.81 |

For contacts, wall route pooled window-median CPU per step ~984→582 ns
(core4) / ~985→582 ns (core2); mixed ~642→402 / ~667→436 ns. Absolute
savings are sub-microsecond per controller step in this small finite world.
No GPU or frame timing measured. Idle, free walk, edit and miss never enter
the modified branch; their varied timing shifts only indicate measurement/
code-layout uncertainty (do not advertise idle/ray speedups). Small observed
control regressions are preserved in the tables. Inline pilot had flat-walk
P95 regression +26.89% in one run despite virtually same median, motivating
the final noinline helper; final two repeats did not show that robust
regression. The observed contact wins are large, repeated and directly
supported by eliminated occupancy queries. Keep real ARM64/device regression
as a release gate.

No music, game assets, network access or external runtime tasks; original
Apache-licensed project code only.

The patch was integrated into the **private 0.7.0 original voxel preview**
after exact host tests and real ARM64 linkage/signature validation. Physical
phone regression/throughput is still an open gate; this is not a general
Minecraft performance claim. Independent source oracle `independent_oracle.rs`
reproduces 700,000 directed probes and 350,000 full simulation steps.
