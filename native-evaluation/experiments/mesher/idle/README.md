# Physical-worker idle scratch release (separate experiment)

Pinned upstream 97dd36553a67cbd7af3038603464f7725b9efaa0; MIT license included.
Patch SHA256 77812db143ffd3564062ee13eafaa978d8cb0c70d1e4fb3c53304110dc320670.
Do not apply alongside compact-staging: that alternative removes the same
packing TLS and the two patches conflict. No default engine changes.

Quiet-source retirement can invoke idle(logical worker) for other workers from
an active physical thread. The added default source hook runs only for the
actual timed-out physical worker, outside the pool lock. The registered renderer
source clears the sort and pack scratch before allocator trimming.

Host harness uses original scheduler with std-thread/no-op allocator tagging
and actual extracted sort, pack and release helpers. Synthetic 4096-quad
retained vector capacity per thread measured 593,920 B -> zero; 8192 quads
1,187,840 B -> zero. Two physical workers, two cycles each, released
593,920 B per worker with identical geometry, metadata and packed output on
resume. Quiet-source release during another job retained the buffers until
true timeout. Independent QA held 237,568 B until true timeout, then cleared
and resumed. Independent 4+4 scheduler rounds verified physical identity.
AArch64 Android relocatable object generation passed, not phone execution.

**Limits:** requested capacity is not RSS/PSS. If the last renderer source
unregisters before timeout, no hook receiver remains, and TLS stays allocated.
Far meshing uses separate threads and is unchanged. Reallocation after idle
can cost frame time; profile real idle/resume distributions before integration.

Flatten the five pinned source paths named in run.py by replacing slash with
double underscore; supply this directory, no assets.

```sh
python3 run.py /path/to/flattened-pinned-source --rustc /path/to/rustc
python3 check_idle.py /path/to/jobs.rs idle-scratch.patch /path/to/rustc
```
