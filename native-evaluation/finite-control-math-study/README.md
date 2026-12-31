# F256 actual control math attribution and unused horizontal work

New independent source-only study on actual original A finite
controller (not any B–E collision candidate, all those rejected
default). No production, cache/pose/format/schema changes,
no approximation of sin/cos, no renderer/durable validation
overlap. Goal: skip horizontal motion arithmetic when its
result cannot be observed; same original jump, action,
physics, input sanitation and pose processing.

Actual compiled A host bench OriginalSession::advance has a
sincosf call at its admitted movement flow before the dt gate;
actual A source step_shared computes normalized magnitude,
yaw sin_cos and velocities even zero sanitized dt (look or
zero-dt jump, then skips axis loop) and s=f=0 finite-yaw
idle (both move_axis calls immediately reject amount==0).
A ARM diagnostic imports sincosf; compile only, no run.
Separate P instrumentation counts original source work and
boundary clocks with instrumentation cost (not uninstrumented
speed or compiled call-count proof). Every exact actual route
end state digest must match.

Z candidate: preserve exact original angle update and dt
sanitization. If dt==0 (including negative zero), preserve
original jump standing check/set and apply_action, skip only
unused horizontal vector/substep math. Positive dt with both
sanitized input axes zero AND finite yaw sets velocities zero,
original move_axis rejects either sign of zero before state
or world access. Public legacy yaw can be externally changed
including NaN; retain entire old path for nonfinite yaw.
No use of mutable cache, no alternative trigonometry,
preserve used calculation order and existing action behavior.

N additionally uses exact squared sum >1 precondition for
sqrt, retains original sqrt>1 test afterwards (sum just
above1 can round sqrt back to1). Sanitized axes are finite,
sum in [0,2]; correctly rounded sqrt≤1 for sum≤1, so old
normalization would not divide. Rust official primary
[f32 sqrt contract](https://doc.rust-lang.org/std/primitive.f32.html#method.sqrt)
defines correctly rounded result; [sin_cos](https://doc.rust-lang.org/std/primitive.f32.html#method.sin_cos)
has unspecified precision; no guarantee of identical bits
across different platforms/toolchains, no substitution/cache
for any **used** trig. Actual same-toolchain state bitwise
test required including nonfinite and signed zero, boundary
rounding, dt-zero jump/actions and public legacy invalid
yaw. Pending measurement/verification at checkpoint, no default.

## Actual original-source attribution, before candidate timing

Pinned A previously compiled host binary SHA in results;
normalized `A-advance-disassembly.txt` shows accepted
OriginalSession::advance direct sincosf at 0x3305b before
its later sanitized dt flow. No architecture-specific
handwritten code, no claim about physical ARM instruction
latency. Actual original source math work counted by
separate P instrumented on 12 routes×10,000 controls,
logical CPU5 and CPU7. All 24 exact counts/digests match
between affinities, and all seven original replay routes
also match prior original A. Clock/TLS probes themselves
add large overhead, are not a measured speed estimate or
actual physical libm dispatch count. Scope: sanitized
vector math block, excludes angle updates and movement.

|actual route|Z eligible skip both sqrt/trig|N sqrt skip|sum>1 but sqrt rounded exactly1|
|---|---:|---:|---:|
|idle|10,000|10,000|0|
|square|0|10,000|0|
|wall+jump|0|10,000|0|
|mixed|2,046|6,591|0|
|seam|10,000|10,000|0|
|edited|2,046|6,591|0|
|look-only|10,000|10,000|0|
|zero-dt jump|10,000|10,000|0|
|diagonal|0|0|0|
|fractional|178|7,855|178|
|nonfinite|6,064|8,838|12|
|alternating|6,000|8,000|0|

N still honors actual rounded threshold. In fractional
and nonfinite workloads there really are 178/12 inputs
per 10k where sum>1 but sqrt==1.0; a direct squared threshold
division without original mag>1 check is not an exact
substitution. All observed actual yaw finite after original
sanitation, but legacy public mutable yaw can be invalid,
covered separately and Z keeps old nonfinite movement path.
Extra workload ranges and exact control dispatch in
`math_routes.rs`. These are work opportunity counts, not
a percentage performance prediction.
