# Read-only original streaming preview: manual snapshot triage

The 0.17 through 0.20 read-only scene can explicitly copy one fresh, successfully completed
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

## Candidate-local 0.21 gate

Reviewed exact 0.21 existing report schema is supported for **offline local
candidate triage only**, with identical validated prior scope/fields and
separate version grouping. 0.22/other unreviewed versions rejected. Synthetic
0.21 Java emitter fixtures explicitly encode the local candidate; they are
not actual device results or a bundled user benchmark corpus. No new owned
EGL report kind accepted by these existing parsers; no Worker allowlist,
network, signed release or server acceptance change. Actual signed-release
Worker and plan corpus transition require separate verification.

## Prospective 0.22 local-only existing schemas

Exact 0.22.0 is an additional candidate-local version for the existing
legacy report kind(s) documented here, separately grouped, with unchanged
schema/field/type/bounds/privacy. Exact 0.23.0 and unknown version labels
are rejected; new owned EGL report kinds remain outside parser. Prior
0.21 release history above unchanged. Worker ingress stays exact through
0.21; actual candidate Java fixtures stay local and are rejected there.

### 0.23 local candidate (not server approved)

The reviewed legacy report shapes may now use exactly 0.23.0 for
offline inspection by the existing parser, with a separate version key.
Actual Java snapshot/replay fixtures and sustained legacy encoder tests
exercise the 0.23 tag, maintain old dimensions and semantic checks, and
reject 0.24.0 and owned EGL kinds. The existing released Worker remains
exactly through 0.22.0; 0.23 still fails both payload and envelope ingress.
No automatic collection, endpoint, new owned-report kind or upload.

### 0.24 local candidate (not server approved)

Existing strict legacy report types accept the exact 0.24.0 local label
only with separate version key; candidate Java fixtures exercise .24,
unknown .25 and owned EGL kinds are rejected. The unchanged released
Worker schema through .23 still refuses all .24 envelopes and payloads.
No automatic collection, new telemetry kind, endpoint or upload.
