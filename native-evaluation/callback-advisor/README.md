# Optional callback pacing advisory (source-only hypothesis)

The shipped Android preview has an explicit 30/60 callback request setting
and independent sustained diagnostics; this isolated model does not change
either. It offers a recommendation only, never writes preferences, changes
quality, changes the simulation, contacts the network or alters a test run.
It is NOT an FPS, power, GPU or thermal predictor.

At 60 requests/s, two consecutive 10–20 s disjoint windows of sustained
severe-or-worse thermal status, or two windows where callback work P95 upper
bound is ≥90% of a nominal period **and** start interval P95 upper bound is
>125% of a period, suggest 30 after an initial 30 s hold. Recovery to 60
requires user ceiling 60, three consecutive cool windows, wall P95 upper
bound ≤70% of the proposed 60 Hz period, current interval upper bound
≤110% of current period and callback count evidence. Unknown thermal never
counts as cool; erroneous, stale, duplicate, overlapping and foreign-scope
evidence does not trigger a change. A >2 s gap clears accumulated evidence.
This is a conservative experiment and not an optimal device controller.

The Android [ADPF overview](https://developer.android.com/games/optimize/adpf)
describes dynamic thermal and CPU management; the
[Thermal API](https://developer.android.com/games/optimize/adpf/thermal)
explains workload adjustment as thermal state changes. Android's
[frame-pacing library](https://developer.android.com/games/sdk/frame-pacing)
distinguishes scheduling/presentation synchronization and queue stuffing.
These primary sources motivate studying stable work under a user-selected
callback cap; they do not establish these thresholds or physical gains.
Existing GL callback start intervals are not displayed-frame measurements.

`./run.sh` compiles standalone Java (no Android context) and passes 78
synthetic guard checks. Before production, use identical scene route,
resolution, renderer and thermal context, same-device alternating trials,
actual presented frame timing, power and sustained thermal data; never
silently degrade quality or override the user's explicit maximum.

Independent Java review passed 12,477 hostile checks: object-identity scope,
stale overlap, near-Long.MAX and malformed time endpoints, invalid configure,
explicit ceiling 30, reset and gap, unknown thermal, and 10,000 malformed
counter/range cases. The model deliberately trusts the caller to supply
authentic completed positive monotonic windows. A malformed future same-scope
window can consume its watermark and fail closed until reconfigure; it
cannot change the setting.
