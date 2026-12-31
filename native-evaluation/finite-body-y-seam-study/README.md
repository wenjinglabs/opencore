# F256 original finite gameplay: early-solid + narrow Y seam

Follow-up separate isolated **D**, against exact frozen A from
`finite-body-slice-study` (source/results manifest e4b6d35f…).
No production changes, no second algorithm/engine, no new
storage/occupancy cache, no generated-world or NWP2/SWD2 hash
change. Actual original F256 finite Rust controller/owner, not
Minecraft Java simulation, JNI, Android or FPS.

Prior C grouped arbitrary bounded seams and used one borrow for
same-section. Its actual idle CPU −36% on both host affinities;
committed lookup140000→20000 (−85.7%) per10k controls; but
solid-first and mixed-axis direct raw seam probes regressed,
C seam raw P95+143/+172%. Those previously paired A/B/C
results motivate a sharper decision, not a concurrent A/D
performance baseline. LLVM [LICM](https://llvm.org/docs/Passes.html#licm-loop-invariant-code-motion)
motivates hoisting an invariant exact section resolve; our immutable
pure query proof, not a compiler or physical CPU guarantee.

D first performs exactly original first scalar collision on a
nonempty box, immediately returns if solid including unknown/
outside/missing barrier. If first known air, one-cell false.
Then exact outside bound rejection. For a same-X/Z section and
same or adjacent Y sections, borrow only one/two actual immutable
committed slices, directly test the exact remaining cells. Skip
the already-tested first known-air cell or whole one-cell first
slab. Reordered pure boolean OR across two Y groups only. For
all horizontal seam or ≥3-layer Y shapes, continue original
scalar x,y,z order without repeating first query. Skip first
by shifting z range by1 for only original first x/y row,
after checked finite local bounds (no overflow).
Every further raw cell is compared to actual policy.air, same
boolean as original; ray material/ordering unchanged. Exact
owner current view, never pending or cached pointer. No caller
can modify cells while borrowed.

Underlying generator, actual finite world, owner, controller,
full-state verifier, additional independent all32 shapes
oracle, motion/raw benchmark and allocation/count/ARM probes
are pinned from previous study. D generated via exact B's
trait and immutable helper addition, only replaces one collision
method, optional separate count instrumentation. Same source
inputs validated on every generation. All results pending,
no performance default or phone claim.
