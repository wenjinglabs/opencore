# Pinned vanilla GameTest headless correctness controls

The official Java game test entrypoint supports block-based tests using a
start pulse and accept/fail observers, and can run a selector/batch with a
JUnit-like report without opening the Minecraft client. See the official
[Minecraft Java 1.21.5 release notes: Game Test Framework](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-5).
This implementation uses the actual locally supplied **1.21.8** vanilla
server distribution, SHA-1 `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`,
57,555,044 bytes, data format version 4440/pack format 81. The original
server executable, original resources, generated structures, worlds,
private XML and logs are not stored in this repository. These are original
small generated data-pack structures, not downloaded game/third-party tests.
No client, mods, game account, rendering or phone required for this subset.

## Reproduction

The caller must already have the legal, matching local server and Java
runtime and must explicitly accept the relevant Minecraft EULA to execute it.
The runner never downloads a server; it verifies size/SHA-1 before copying,
verifies the private copy, and creates a new private mode-0700 work directory.
The caller chooses the private output parent, which must already exist.
Do not point the native GameTest command at an existing universe: vanilla can
replace it. This wrapper refuses existing work paths and each planned world,
report or symlink, and keeps the private results for caller inspection. The
direct Java subprocess is time-bounded; no network isolation is claimed.
Use the trusted local official server only.

```sh
python -B -m unittest -v test_report
python -B run.py --server /private/pinned/server.jar \
  --work /private/new-gametest-run --accept-eula --suite all
```

`--suite controls` runs one adjacent positive and one disconnected negative
in separate fresh universes; `--suite circuits` runs six authored straight
circuits in one fresh universe. The aggregate runner returns success only
when the precise testcase names, classname, outcomes, exit count and
negative-control timeout reason all match the fixed expected table.
The 16 KiB report size bound and exact timeout message guard against treating
malformed, duplicate, wrong-selector, skipped/errored or wrong-reason tests
as a successful comparison. The necessary expected negative results are not
bugs in the game. The runner does not rehost or print raw XML or world data.

| Test | Expected observed outcome | Narrow evidence |
|---|---|---|
| adjacent_accept | Pass | Adjacent start/accept |
| disconnected_control | Timeout at 20 ticks | No connection |
| circuit_wire1 | Pass | One straight dust |
| circuit_wire15 | Pass | 15 consecutive dust |
| circuit_wire16 | Timeout at 40 ticks | No output after 16 consecutive dust |
| circuit_gap | Timeout at 40 ticks | Interrupted path |
| circuit_repeater_west | Pass | 18-position path with a west-facing delay-1 repeater at position 9 |
| circuit_repeater_east | Timeout at 40 ticks | Same path with opposite facing |

The initial independent actual-server runs matched every row. The vanilla
batched circuit subprocess finished with 3 required failures (the three
expected negative controls), while the individual positive/negative
subprocesses returned 0/1 respectively. Strict report parser accepted all
three actual reports. Earlier manually frozen state comparisons in
`../qa/REDSTONE-LINES.md` and `../../repeater-reference/README.md` provide separate
detailed oracle fixtures; this batch only asserts signal reaches the accept
block before the time bound. It does not establish a per-tick trace,
server TPS, rendering, vanilla mod compatibility or whole-engine speed.
Do not use wall-time of this shared-host startup/save path as a Rust-vs-Java
performance number. This is a reusable faster-to-author client-free
correctness oracle, not an optimization to Minecraft.

The final hardened runner was rerun end-to-end on fresh mode-0700 storage:
all three process exit codes 0/1/3 and all eight exact outcomes matched,
with clean server termination. See [sanitized aggregate](results/final.json)
and [source pins](results/source.sha256). The report parser unit test also
passed 12 hostile cases (including malformed XML and a symlink). The
separate reviewer decoded every generated structure and checked exact
negative-control reasons before approving the runner.
