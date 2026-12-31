# Explicit phone process-boundary diagnostic proposal

Source-only, not part of signed 0.23, and not a real device result. This
is distinct from existing owner-thread work windows: a future user
opt-in phone benchmark can obtain whole-process samples at two explicit
boundaries, without adding collection or work to the normal native
render/input/tick/owner queues. No timer, background service, network,
file write, permission, device identifiers, temperature estimate, battery
power estimate or new Worker report type. This code does not schedule
or display a report; any future caller must obtain explicit user intent,
perform only these two asynchronous samples on a bounded non-owner
worker, bind them to the exact current visit/foreground scope, call
fail/revoke on rejection, pause, stop, or identity change, and display
the immutable report only on explicit preview/copy.

## Measurement definitions and limitations

- Android [Debug memory API](https://developer.android.com/reference/android/os/Debug#getMemoryInfo(android.os.Debug.MemoryInfo))
  supplies current-process memory info; [MemoryInfo](https://developer.android.com/reference/android/os/Debug.MemoryInfo)
  defines total/native proportional set sizes and private dirty sizes
  in kB. Report uses labeled KiB, with zero/unavailable memory info
  conservatively represented as unknown rather than definitive zero.
  Native heap allocated bytes from Debug are allocator metrics, not
  total process memory or GPU memory. Two samples are *boundary
  snapshots*, not peak or continuous RSS/PSS.
- [Process.getElapsedCpuTime](https://developer.android.com/reference/android/os/Process#getElapsedCpuTime())
  returns elapsed CPU milliseconds for the process. The sampled delta
  includes all app threads and other process work, not native-only,
  one-core utilization or battery energy. Monotonic wall interval
  separate; adjacent wall/CPU counter reads are serial and can have read skew, not atomic. Start boundary ends after sampling, end boundary begins
  before sampling, sample wall and CPU costs reported separately.
  Other app activity may affect both and must be controlled in A/B.
- [PowerManager.getCurrentThermalStatus](https://developer.android.com/reference/android/os/PowerManager#getCurrentThermalStatus())
  is an OS thermal status code, not temperature, and some devices may
  not expose useful throttling state (see official
  [Thermal API guidance](https://developer.android.com/games/optimize/adpf/thermal)).
  0 does not establish cold hardware or absence of throttling;
  invalid/unavailable status becomes null. No high-frequency polling,
  thermal-headroom forecast or automatic quality change.
- Android reader guards main thread before first sample. The pure
  window requires UI-issued one-use tickets, one actual off-UI capture on caller-trusted dedicated worker (the pure guard only rejects the UI thread, not every possible renderer thread)
  per ticket, exact receipt identity/scope, nondecreasing clocks, bounded
  duration and explicit lifecycle cancellation; cannot accept a receipt
  from an earlier/foreign window with the same caller scope. A failed
  capture requires exact cancellation rather than automatic retry. Revocation atomically cancels an unclaimed queued ticket before the reader runs. An already-claimed worker may finish sampling but cannot publish after revocation.
  Wall/CPU absolute counters never serialized. Requested process-level
  measurements have no name/PID/device identifier or free text.

Run `JAVAC=... ANDROID_JAR=... ./run.sh` with verified local SDK35.
Actual source compile Java8; **50** synthetic exact one-use boundary
checks, **4** strict bounded Python parser groups on actual generated
Java report (including duplicate keys, unknown nested fields,
booleans, invalid/nonfinite/out-of-range), **15** exact unwanted
process-metric envelopes denied in-process by unchanged released .22
Worker schema for .22/.23/.24 and five kind labels. No data outside
scratch, no physical measurements or Android runtime proof. The sample
report values are deliberately synthetic 1 s/400 process CPU ms;
never use them as a benchmark.

Phone readings must be collected in an explicitly consented run;
this report kind is not approved by current Worker schema, and must
not be relabeled as feedback, crash or legacy renderer replay.
