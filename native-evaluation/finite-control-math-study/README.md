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
