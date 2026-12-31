# Mixin startup: cache Field metadata, not coprocessor decisions

Production baseline: f1f2e50. In the pinned Fabric/Mixin deferred-read path,
`MixinReuse.need()` checks the known coprocessors' current maps/sets via
reflection. Previously each lookup created a reflected Field and called
`setAccessible`. The candidate caches **successful Field metadata only** per
actual Class identity using ClassValue. It always reads the current instance's
field and checks its current contents. Failed lookup/access is not cached;
unknown coprocessors, wrong metadata and unsupported cases fall back to
materialization. If a legacy SecurityManager is installed, every lookup takes
the original permission-checked path. No class-file digest, pinned bytecode,
cache key, cache format, class-loader scope or transformation is changed.

## Synthetic real Core transaction, not game startup

The benchmark calls the actual baseline/candidate `MixinReuse.read`,
`need` (three coprocessor-only probes), and `identity` for 7,998 generated
unchanged class files totaling 8,056,050 bytes. The number matches the
historical [Fabric cache diagnosis](fabric-cache-x64.json), but the
class bytes and inert field-layout fixture are synthetic. No real loader or
game code is executed. It checks every node remains deferred, every pass
reports all 7,998 unchanged and zero materialized/compiled, and the published
index can be reopened with all entries. A separate regression exercises
membership change, class-loader isolation, and fallback.

Temurin 21.0.13.1+2 x86-64 Linux (Intel Xeon Platinum 8573C), optimizer and
driver compiled with `javac --release 17`, ASM 9.8. Same driver and
dependencies for both; 12 independent alternating process pairs,
affinity CPU 0/1, ActiveProcessorCount=2, Xms=Xmx=256 MiB. Each process
measured its first invocation of the transaction path and seven subsequent
invocations; cache setup/reopen excluded. Warm summary takes each process's
median of the last three runs, not individual invocations as independent
observations. Time is wall and current-thread CPU; requested thread
allocation bytes from HotSpot's management counter are not RSS, peak heap
or retained memory. Late repetitions overlapped an NDK download pinned to
CPU 7; wall results vary. Accompanying thread-CPU and allocation measurements
help distinguish the effect from scheduling. All rows are retained in the
[raw report](mixin-field-lookup-host.json).

| Metric, first invocation | Baseline median | Candidate median | Change | Candidate lower |
|---|---:|---:|---:|---:|
| Wall | 536.486 ms | 413.545 ms | −22.9% | 10/12 pairs |
| Current-thread CPU | 489.449 ms | 380.345 ms | −22.3% | 10/12 pairs |
| Allocated by thread | 16,045,896 B | 7,438,400 B | −53.6% | 12/12 pairs |

Median paired wall difference −98.541 ms; thread CPU −101.813 ms; allocation
−8,607,496 B. First-round wall P90 821.263→639.245 ms. Warm tail median
wall 116.975→92.635 ms and CPU 116.658→92.626 ms, but only 7/12 pairs
were lower and wall P90 increased 143.391→157.752 ms; allocated bytes
6,224,832 on both. **Do not claim a stable warm or game-wide speedup.**
The first invocation's CPU and allocations support keeping this small,
startup-specific candidate; real ARM JVM and actual game startup must still
be compared. No FPS, Android PSS, entire Mixin second count or FCL gain is
inferred.

## Reproduce

Compile the original and candidate optimizer sources independently with a
full JDK (the repository targets Java 17) and the same pinned ASM jars.
The script uses that same optimizer classpath for each variant; it compiles
only the shared fixture/driver and never downloads or runs real mod classes.

```sh
python3 -B scripts/benchmark_mixin_fields.py --jdk /path/to/jdk21 \
  --baseline-classes /path/to/stock/classes \
  --candidate-classes /path/to/new/classes \
  --deps /path/to/pinned/asm/jars --cpus 0,1 --groups 12 --rounds 8 \
  --report /tmp/mixin-field-ab.json
```

The full optimizer unit suite passed 14/14 (including three new test cases);
the same new behavior tests also passed on the original implementation.
A host SecurityManager exercise primed the positive cache, installed a policy
denying access suppression, observed denied access, then restored the policy
and observed successful access again. No Android SecurityManager behavior was
inferred. This is a source-level Java17 compiler/test and desktop JVM check.

The ten original pinned class digests in StartupHooks were also independently
checked against the publisher's Fabric Loader 0.16.14
(`SHA-256 9ed7b7f4197153ad97d71b4b9cd9148989e8f0c600934b035ce45f3ef003efc0`)
and Sponge Mixin 0.15.5+mixin.0.8.7
(`SHA-256 01dd2b778ed5283bce6b6b07d9690d86d956b17a7103efafad47073db1599584`)
JARs, using the official Fabric Maven repository and its SHA-1 sidecars.
All ten matched; this checks the bytes only and does not actually load
the real mod loader or run a game.
