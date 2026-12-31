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
exact plan SHA-256 and step/count verification; 0.22 is refused. Host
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
