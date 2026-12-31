# Ready-to-import original 0.18 replay corpus

Three data-only JSON documents for the released signed 0.18.0 original
streaming preview. In the launcher, manually choose the JSON file,
review its steps, then explicitly start. Same native contract 1;
no code, URL, executable update, user world, existing save, network
or automatic start. These files are tied to **0.18.0** and should not
be silently accepted by any newer package; revalidate exact version
and native contract after any future release.

| Plan | Simulation ticks | Scope |
|---|---:|---|
| 01-steady-walk | 120 | idle, walking, turning, diagonal movement |
| 02-signed-window | 60 | one valid nearby shift, one expected refused shift, opposite far signed teleports |
| 03-teleport-stress | 39 | eight separate explicit validated teleports |

A fixed simulation step is 20 ms; these are not wall-clock durations or
presented frame rates. Use fresh sessions and identical chosen callback
pacing, device temperature/conditions and viewport. A failed/refused
action has explicit report semantics; no retry hidden by the corpus.
Manually copy feedback from the app if the user wishes.

Run against the exact host JNI classes of the released candidate:
```sh
HOST_JNI_DIR=/path/to/verified/host ./run.sh
```
The production Java BenchmarkPlan and BenchmarkSession are compiled and
drive actual canonical Rust/JNI/Mesa GLES3. Each plan runs in two fresh
sessions and the ordered pixel digest trace after every step is exact;
73 host checks pass. No actual Android/ARM runtime, FPS, performance,
power or phone compatibility result follows from this host test.

## 0.19.0 separately revalidated corpus

The same authored routes were explicitly regenerated with version0.19.0
in plans-019/; the version-specific parser receives the exact trusted
runtime target. Do not edit a plan's version ad hoc. Against the actual
combined 0.19 host JNI library (new editable scene not used), all three
read-only plans produce the same exact step pixel traces in two fresh
runs each; 74 checks including explicit version selection pass.

```sh
HOST_JNI_DIR=/path/to/verified-0.19-host ./run.sh 0.19.0
```

Use only the directory matching the installed version. The earlier
0.18 plans and results remain available, and 0.19 is not an OTA update.

## 0.20.0 separately revalidated corpus

The same three authored routes are explicitly versioned in plans-020/,
validated with the actual combined 0.20 host JNI library. Two fresh
runs per route match every prior step pixel digest exactly, 74 host
checks; no displayed FPS claim. Use exact installed version, e.g.

```sh
HOST_JNI_DIR=/path/to/verified-0.20-host ./run.sh 0.20.0
```

## 0.21.0 separately revalidated corpus

The same authored three routes are explicitly versioned in plans-021/.
Each file differs from its 0.20 counterpart **only** in the app_version
field. The native read-only streaming variant and contract remain unchanged;
these plans do not exercise the new distinct multi-height manual scene.
Use plans-021 only when the installed package version is exactly 0.21.0.

```sh
HOST_JNI_DIR=/path/to/verified-0.21-host ./run.sh 0.21.0
```

Actual combined 0.21 host JDK/JNI/Mesa validation: two fresh sessions for
each route, 23 exact ordered step digests per pass, identical to the
prior 0.20 host traces under the same host graphics environment. 86 actual
session checks include exact earlier/future-version refusal. Six actual
production-format terminal JSON reports pass strict offline parsing,
exact plan SHA-256 and step/count verification; at that historical gate 0.22 was refused. Host
reports are generated in an ephemeral test directory and deleted;
only step-digest/counter evidence is retained in results/host021.txt.

For **pre-release** verification only, set CANDIDATE_WORKER_SCHEMA to the
local reviewed released Worker schema file to assert all six 0.21 payloads
and envelopes are rejected. This in-process check makes no network request
and is not part of post-release corpus execution. The Worker release
allowlist is maintained separately.

These are explicit imported data-only test scenarios, not executable OTA
updates, Minecraft modpacks or physical-device measurements. No phone
FPS, power, temperature, compatibility or displayed-frame claim follows.

## 0.22.0 separately revalidated corpus (post-release)

The same original authored read-only routes in plans-022/ differ from
plans-021/ **only** in the single exact app_version field. The independently
verified signed 0.22 APK/Core's actual host JNI library and unchanged original
streaming native contract 1 are used here. These routes do not exercise its
newer interactive multi-height editable/manual scene, new diagnostics kinds,
or settings. Choose only the exact installed version.

```sh
HOST_JNI_DIR=/path/to/verified-0.22-host ./run.sh 0.22.0
```

Actual 0.22 JDK/JNI/Mesa: 89 checks, three plans with 23 ordered verified-step
pixel digests per pass, two fresh sessions per plan. Exact step traces match
the prior 0.21 host in the same host graphics environment. Six genuine
terminal reports pass strict local schema, exact plan SHA-256, action/count
proof. Explicit 0.23 runtime and report substitutions are refused; runner
selection of 0.23 exits 2. With CANDIDATE_WORKER_SCHEMA pointing to the
unchanged pre-0.22-release local Worker schema, all six actual 0.22 replay
payloads and envelopes are rejected. That is historical pre-release denial
proof; the post-release Worker allowlist is a separate review and never
selected automatically. No real request/deployment/read of a user report;
temporary reports removed. Retain only synthetic host counters and pixel
digests in results/host022.txt. No Android runtime, physical FPS, power or
compatibility claim.

### 0.23 local candidate

Three version-only copies of 0.22 reviewed corpus plans; exact target
label 0.23.0. Strict local verifier compares plan byte changes, exact
steps, counts, digests and equal independent host pixel traces; 0.24.0
remains unsupported. The optional candidate gate requires the released
0.22 Worker to reject all six actual .23 replay report payloads and
envelopes. No network or performance-on-phone claim.

### 0.24 local candidate

Three version-only copies of exact prior .23 corpus plans, same old
read-only route and strict action/count/digest plus equal host traces.
Candidate .24 accepted locally, .25 rejected; existing released .23
Worker must deny all six actual candidate report payloads and envelopes.
No network or device performance claim.
