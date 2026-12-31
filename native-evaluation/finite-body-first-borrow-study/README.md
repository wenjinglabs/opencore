# F256 collision E: borrow first exact committed section once

Final narrow isolated source-only follow-up on frozen A/B/C
and D studies. D actual idle lower but direct first-hit/seam
and broad-route tails regress, and its initial scalar lookup
followed by borrow duplicated section resolution. E asks whether
**reusing the first immutable committed slice after exact direct
first-cell check** avoids this overhead. No production edits or
default, no new engine, no state cache, no terrain, save/schema,
owner/channel/revision, ray/material behavior changes. Same
original finite F256 Rust controller, not Minecraft Java or
whole JNI/Android renderer.

Empty box returns false before reads. Dispatch based only on
signed inclusive box extents: any horizontal seam or >2 Y
sections calls original entire scalar ordered loop immediately
(no additional world lookup/raw work); eligible same X/Z and
one/two adjacent Y sections checks local bounds, nonempty
outside Barrier. Signed valid anchor and low4 index are same
original exact Euclidean mapping. Resolve actual first committed
slice once, no staged or cached pointer; absent means Barrier,
raw not equal policy.air (incl unsupported/raw0) means solid.
First raw solid returns immediately, known-air single-cell false.
Reuse first slice for rest of row, remainder of first x's
y rows, remaining x's rows. Original x/y/z order within
slab, no repeated first raw read, range low4 ≤15 means +1
safe and empty range works. Adjacent Y slab borrowed only
if no hit in first; disjoint exact coverage, reorders pure
boolean OR across two Y groups only, ray unchanged. Borrowed
immutable current data, no mutation can occur while read.

Official LLVM [LICM](https://llvm.org/docs/Passes.html#licm-loop-invariant-code-motion)
principle motivates hoisting invariant lookup; this is our
explicit immutable owner experiment, not proof other compiler/
hardware cannot optimize or physical ARM claim. All prior
actual source and result hashes pinned from complete studies.
Actual original A reused in current fresh A/E matched timing;
fresh reproduction compiles both. No cross-batch direct
percentage vs old B/C/D. Pending measurements at checkpoint.
