# F256 explicit camera-only look route Q, no movement branch

Separate final control-math follow-up on exact frozen original A
of `finite-control-math-study` (A/Z/N source/results SHA06595184…).
Z/N global unused math guards safe exact but broad CPU/tails
regressed. Q specializes only already-explicit
OriginalSession::look (old dt=0,s=f=0,action0), no new
branch or changes in Game::step_shared, legacy step or
generic movement API. No pose cache, generator/schema,
world/owner/collision/ray/edit/stock changes, no production
or default. Goal evaluate one exact camera-only call route,
not another engine or approximation.

Generator adds Game camera helper using the **exact pinned
two existing angle assignments** from original step_shared
and asserts whole original step_shared remains byte-identical.
No change to those expressions, nonfinite input sanitation,
clamp/rem_euclid, raw external invalid state behavior.
Same WindowSession pending gate as old step; no axis/ground/
jump/action call in original dt0/action0 path (old h=0,
action&4 false, apply_action(0) returns Ok(false) without
world access). OriginalSession::look separately retains
original pending refusal, checked fresh revision, window
result mapping, revision commit, saturating steps and look
request counters (jump false, no jump count), same Ok/Err.
Outer finite ready/stale/pending/generation and NWP2 policy
checks unchanged. Existing movement advance untouched.

Test-only cfg(camera_oracle) fault setter compiled only in
A/Q independent oracle (invalid raw pose/angles, revision
overflow, saturation). No new production mutable escape.
Same actual normal full12-route finite/legacy oracle and
boundary checks pinned, plus explicit pending/revision/
ground/velocity/pose/horizon/stock/pair checks. Compare
fresh paired A/Q current host; not prior batch. No Android,
physical FPS, full-game performance or default claim.
Pending measurement at checkpoint.
