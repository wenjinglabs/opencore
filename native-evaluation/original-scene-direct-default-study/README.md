# Rejected study: direct D24 default-surface rendering
**Decision: do not select this route, and do not run performance timings.** Exact
depth parity failed reproducibly on the available actual Mesa GLES pbuffer.
A separate adverse movement control also differs in RGBA. The existing private
complete-front renderer, color transfer, and application path remain unchanged.

## Hypothesis and exact comparator

The currently approved scene renders into two private RGBA8 + D24 texture FBOs,
completes the back target, publishes an exact private front receipt, transfers
only color to a current default back buffer, completes the copy and calls
EGL swap. A direct route could in principle eliminate the private attachments,
color copy, and its completion point, but would sacrifice the retained complete
private front. This isolated experiment asks only whether equal rendering is
possible before measuring any CPU sampling.

The original narrow default-color route admits depth **zero**, stencil zero,
single sample only; it cannot be used unchanged with a D24 default framebuffer.
The untouched pinned generator's actual `verify-legacy-reject.rs` confirms an
exact RGBA8/D24 pbuffer is rejected by that original gate. For a fair same-config
experiment, `prepare.py` creates a scratch copy with **only** baseline EGL/GL
admission predicates changed to require D24 and pbuffer-only config; additionally
queries the actual default depth attachment. It does not change the private
FBO textures, render body, color-only blit, `glFinish`, front token, swap or
cache admission. It joins the exact previously approved original diagnostic
read-only ray helper for identical movement workloads. Every base input is
sha-pinned by the generator chain; suffix additions are in generated scratch
files, never original source.

The direct candidate reuses the exact existing original scene, renderer,
palette, mesh, proof, cache/diagnostic selection and draw body. Its separately
constructed renderer has **zero** private target names and zero private
attachment bytes. Only FBO0 bind, caller-owned D24 route validation, the retained
render completion check and actual swap replace private back selection/front
publication/copy. It is not a production route or general EGL owner.

### Explicit contract

- Actual caller-owned same EGL context, display, draw and read surface,
  matching exact context/config ID, positive fixed viewport <=512 each axis;
  pbuffer-only config, back buffer, linear RGBA8 normalized, exact normalized
  D24 depth, zero stencil and samples; actual GL attachment and color/depth
  bit queries, both default FBOs complete, draw/read both GL_BACK. This
  deliberately refuses even valid but differently configured surfaces. Requires
  observed `GL_NV_read_depth` extension to restrict the experiment to devices
  with the readback used here. This is not a general Android EGL config policy.
- Exclusive caller render-state use; binds FBO0, leaves ordinary renderer GL
  state as rendered, not a restoration promise for arbitrary co-owners.
  Opaque next-request scope includes owner, frame, epoch, revision, sequence,
  presenter, context lifetime, route and surface. Pending or stale scene,
  stale/foreign context, foreign route, wrong actual surfaces/size/config or
  invalid routing refuse before work or actual swap; healthy preflight
  refusals cannot be converted into prior complete-front authority.
- On a partial draw or unexpected post-render failure latch sticky
  uncertainty, no swap attempt unless actual call itself fails, no fake
  acceptance, no reacquisition/reset/takeover from the object. Explicit
  healthy retirement in the exact current route; caller must use its known
  actual context destruction after uncertainty, not a numeric handle guess.
  No EGL ownership or Drop-based GL cleanup. There is no private complete
  front, rollback or old-buffer receipt. A successful receipt only states
  that EGL accepted this explicit swap call for the current scene; pbuffer
  swap is a no-op under EGL, not physical presentation.
- New request every accepted swap. No mutable payload escape, edits,
  production API integration, device telemetry, game files or assets.
- Test-only strict expected pixels are compared **before** candidate swap;
  mismatch causes `Parity` and sticky uncertainty, zero actual swap attempts.
  The ungated route-control probes below deliberately exercise standalone
  constructor, context, request, GL/EGL error and accepted-swap mechanics;
  their acceptance **does not establish parity** or support for enabling the
  route. No code from the study is wired into the current application.

## Actual parity gate (stop before timing)

Host: x86_64 Mesa llvmpipe (LLVM 19.1.7, 256 bits); EGL surfaceless, software
rendering, Mesa shader cache disabled, LP_NUM_THREADS=2. Rust 1.97. Actual
render into private RGBA8+D24 vs direct default RGBA8+D24, no approximated
screen values. Both real attachment types report D24. This host advertises
`GL_NV_read_depth`; actual `glReadPixels(GL_DEPTH_COMPONENT, GL_UNSIGNED_INT)`
used with normalized/restored pixel-pack state, no PBO. Directed actual D24
clear-code controls at 0,1,2,3, around 65536, midpoint, max distinguish
adjacent levels for each real format and match exactly between both targets
(15 levels × 3 viewports = 45 matching ordered levels). This is observed
normalized u32 readback, not a readback proof on other hardware.

Three identical authored scene workloads (static, mixed look/step/jump and
read-only rays, contact movement/rays), two real renderer modes (diagnostic
and float cache), 160×120, 257×193, 512×512. Fresh EGL context/scene scope at
each strict attempt after mismatch. Each original private color output is also
confirmed equal to the actual baseline pre-swap color. Both scene poses
(local and global bits), matrices, epoch/revision, exact requested/actual
mode, 18-section/draw work, upload bytes, owner and renderer named backing
match between arms. Each row is one independently completed original frame
and attempted candidate render, **not a timing sample**.

| Surface | Cases | Compared pixels | Different RGBA pixels | Different depth pixels |
| --- | ---: | ---: | ---: | ---: |
| 160×120 | 6 | 115,200 | 0 | 27,790 |
| 257×193 | 6 | 297,606 | 0 | 71,384 |
| 512×512 | 6 | 1,572,864 | 0 | 356,106 |
| Total per affinity | 18 | 1,985,670 | 0 | 455,280 (22.93%) |

**All 18 requests fail exact depth and refuse before candidate EGL swap**.
43,182 differing depth pixels have absolute raw u32 delta >256; maximum
768. These raw normalized-u32 deltas are about one to three D24 units,
observed on this driver, not a proven cause. The 18 regular cases have these small deltas; the adversarial edge below also has a larger discrepancy. Modes match each corresponding
scene case's result. Two independent affinity5/affinity8 executions are
byte-identical aggregate CSV, not CPU comparisons. Do not waive depth
difference merely because color matches on these frames.

Additional route-only probe independently exercises 27 paired rendered
frames/54 actual accepted pbuffer swaps, 72 diagnostic rays, nine signed
all-axis commits/reversals/far teleports, 103 refusal/fault checks, five actual
incompatible EGL configurations (no-depth, D16, D24S8, D24 MSAA, RGB565).
As intended, this probe does **not** enable the test expected-image gate,
so its accepted calls attest route mechanics only. It reads 2,978,505
corresponding pixels; 600,167 depth values and **one RGBA pixel** differ,
including the 257×193 shifted/reversed mixed-motion frame. Separate
invalid context/surface/size/read/draw/lease/scene tokens, pending, closed,
actual pre-entry GL/EGL faults, renderer fault, after-render GL fault,
actual invalid-surface EGL swap return, and context destruction/new scoped
lifetime are checked; failed requests don't emit a completed receipt.
The exact route-control stdout and logs repeat byte-for-byte on affinity8.
A separate fresh strict gate reproduces the shifted/reversed 257×193 mixed
edge with no earlier direct swaps: 49,601 compared pixels, **one RGBA
mismatch and 11,012 depth mismatches**, maximum raw u32 delta **763,136**.
Both affinities repeat this result; the strict comparator rejects before
candidate swap. Combined strict evidence is 19 cases per affinity,
2,035,271 pixels, 1 color and 466,292 depth mismatches, zero accepted
candidate swaps; this edge is archived separately from the 18-case table.
Even color parity therefore cannot be claimed generally.

### Named resource opportunity only, not an improvement result

For a 512×512 logical viewport, both equal D24 default surfaces notionally
charge color4 + depth4 B/pixel = 2 MiB. Baseline private RGBA8+D24 pair
additionally charges 16 B/pixel = 4 MiB. Candidate has no allocated private
FBO/color/depth names and logical 0 private attachment bytes. Avoided baseline
color-copy read/write accounting is 8 B/pixel = 2 MiB per attempted completed
copy. This is a named representation/work distinction, **not** measured
physical driver storage, VRAM, bandwidth, RSS, CPU savings, power, temperature,
P95/P99 frame time or FPS. Private complete-front behavior is deliberately
lost. No CPU/wall phases or timing benchmark were run because the correctness
gate failed. No new default or optional production path is recommended.

Normal (no fault/readback helpers) isolated source also cross-linked to ARM64
Android API29 with existing GLES3/EGL calls and four 16 KiB-aligned LOAD
segments. That validates linkability only, not actual ARM/GPU behavior. No
binary is delivered or installed, no MC or Android activity integration.

## Reproduce bounded experiment

From this directory on a matching host (affinities 5,8 were available);
strict summary asserts the archived Mesa result rather than hiding differences
on another driver:

```sh
export RUSTC=/path/to/verified/rustc
./run.sh /new/scratch/direct-default
```

`prepare.py NEW_OUTDIR` uses the pinned source generators; no production source
mutation. `results/{parity5,parity8}.csv`, per-run logs and `summary.json`
archive the 18-case regular gate data. `edge{5,8}.txt` archives the additional strict adverse edge. Both include exact mismatch counts; regular CSV includes logical resource
accounting. `route-controls.txt` and its repeated logs explicitly separate control
acceptance from image parity. `legacy-reject.txt` is the untouched route's
actual rejection. `android-elf.txt` is evidence from the normal source
cross-link (source build in scratch only). `source-inputs.sha256` pins this
study's sources. No timing data exists.
