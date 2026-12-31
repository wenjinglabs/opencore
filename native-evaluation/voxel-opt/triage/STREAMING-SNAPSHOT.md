# Read-only original streaming preview: manual snapshot triage

The 0.17, 0.18 and 0.19 read-only scene can explicitly copy one fresh, successfully completed
native draw diagnostic snapshot for testing. Schema1, kind
`streaming_preview_snapshot`, scope `original_generated_read_only`,
renderer `streaming_section_cache_gles3`, exact radius1/layer0 and nine
resident sections. It is NOT an actual Java Minecraft world import, nor
a sustained renderer timer or presentation report. No position, seed,
device/handle/session ID, clocks or personal identifiers are emitted;
revision and completed-draw counters are not retained in triage.

This local CLI strictly validates the actual Java encoder shape and
native ABI numerical consistency: nine rebuilt+hit sections, known/
deferred/unsupported bounds, draw-call and actual float-vertex upload
units, exact resident backing, conservative owner and GPU/scratch
limits. Extra fields, wrong version/scope/units, invalid frame and
duplicate/bad file fail closed. Files are bounded, regular, stable
identity and read-only using the existing triage loader. Distinct inode
guard avoids reusing the same file alias, but is not a proof of
independent sessions.

```sh
python3 -B streaming_snapshot.py snapshot-a.json snapshot-b.json snapshot-c.json
```

Groups by app version, requested callback target and all-hit/all-rebuild/
mixed last draw. At least three valid reports per group; output only
descriptive componentwise min/max ranges and counts, no raw payloads
or filenames/counters. Logical component bytes overlap or describe
different ownership/peak scopes: do not sum as process/GPU memory.
No proof same route/scene/device, no causal performance comparison,
no FPS/timing/power/crash-rate claim. Offline and manual only, no upload.

Actual Java-generated synthetic contract fixture and hostile field/type/
value, duplicate inode, and suppression tests verify three groups.
No actual device report or network deployment.
