# Isolated repeater side-lock reference and exact sparse wheel

Source-only original narrow component; not general Minecraft redstone,
neighbor ordering, arbitrary lock/pending behavior, pending persistence,
Java mods, actual game or APK.

## Actual controlled vanilla 1.21.8

Prior authorized pinned dedicated server, localhost/no players/no client
renderer, fresh disposable world; [fixture](../mc-headless/repeater_lock_fixture.py).
Three isolated main repeaters delay settings 1/2/4 facing west; each side
repeater delay1 facing north, separately authored supports and direct
redstone block or air inputs. 63 sampled frozen observations including
initial, each main checked 4 complementary locked/powered states and
side checked 2; exact ordered marker, actual equal integer game-time
before/after, 56 one-tick ACKs and 18 input edit ACKs. Both temporal and
restart clean exit0; complete closed 110,592-cell audit each, final 12
nonair (six repeaters + six supports), all inputs air, all unpowered
and unlocked. Final raw independently re-read, earlier close recorded
audit retained. No original world data, logs or game JAR published.

D = 2/4/8 observed main delay in game ticks, side D=2.

| Relative phase | Exact observed behavior |
|---|---|
| Side input on0, 0..6 | side powers and main locks from2, main off |
| Main input on0, 0..10 while locked | main stays off |
| Side input off0, 0..12 | unlock at2, main powers at2+D (4/6/10) |
| Side on0, 0..6 | relock from2, main stays powered |
| Main input off0, 0..10 while locked | main stays powered |
| Side off0, 0..12 | unlock at2, main turns off at2+D |

Only these isolated already-settled lock transitions were observed.
Unverified overlap of a new side lock and pending main edge is **not**
modeled as vanilla behavior.

## Original bounded model

Two simple original delay lines per circuit, one desired main input.
Main edit while locked updates desired input only; unlocked main
uses same narrow delay/pulse behavior as prior isolated model.
Side rising locks; side falling unlocks and schedules main transition
at now+D from then-current desired input. New distinct main edit while
side rise pending, or side rise attempt while main pending, explicitly
refused as unsupported overlap. No guessed tie ordering. Near clock
overflow preflight includes possible future main falling edge before
side unlock can mutate anything. Every successful step increments
exactly one tick, no skipped/retimed events. Full scan and optional
8-phase exact side/main due bitsets over bounded1..4096 circuits.
Exact nonempty-word summary enables idle return. Side events then main;
both snapshots extracted before scheduling a delay8 main edge into
the same ring slot for its next cycle. Two fixed 512 B stack snapshots
when work exists, no event allocations; no automatic live adoption.

3 Rust groups: observed six traces; 30,000 random ticks/137 circuits,
same full-scan/wheel state, edges and atomic overlap refusals; exact
bounds/near-MAX including unlock schedule overflow no mutation.
ARM64 Android object compile-only, no device.

## Host paired study

4096 circuits, 4000 ticks/sample, 12 alternating pairs per CPU/workload.
For selected subset each 32-tick cycle: side on at0, desired main toggle
at4, side off at8, enough ticks to settle. Sparse1, rotating64,
staggered512, all-node burst every *other* cycle, all-node every cycle
(`Dense` label), idle0. Added EveryTick synthetic stress: all4096 circuits get alternate side/main edit attempts every tick, exact overlap refusal count preserved. "Dense" here is dense scheduled cohorts, NOT arbitrary network activity. Exact
final full states, change/refusal counts, side+main edges verified. Full scan
update visits 32,768,000/sample (separate preflight checks extra);
wheel update visits only side/main due records:
0/375/24000/774144/1536000/192000/5459969. CPU ns includes all edit/step/
preflight/snapshot work. No physical disk or renderer.

| Shape | CPU5 paired median | CPU8 paired median |
|---|---:|---:|
| Idle | −99.94% | −99.95% |
| Sparse | −99.91% | −99.87% |
| Rotating | −99.47% | −98.35% |
| Burst | −76.74% | −70.52% |
| Dense cohorts | −60.30% | −61.57% |
| Staggered | −93.92% | −91.49% |
| EveryTick | +3.10% | +3.99% |

Final cohort workloads 12/12 CPU wins each; EveryTick only5/12 and4/12, worst+21.53/+23.61%, exact19,112 overlap refusals per run. Earlier six-shape trial had CPU5 burst11/12 with worst+96.8%.
Retained Vec backing 229,376→237,568 B (+8,192), plus bounded
inline bucket metadata and ≤1 KiB transient stack (not process RSS).
Strong savings for sparse scheduled work in this particular isolated
model; previous plain repeater every-edit dense workload regressed,
so do not extrapolate to a general side-lock/network simulation or
set a production default. No actual phone/MC FPS/TPS/power savings
claim. Raw paired CSVs under results: initial six-shape 144 pairs host5/8.csv; final seven-shape168 pairs final5/8.csv. Current probe reproduces final. Reproduce:

```sh
rustc --edition=2024 -O --test lock.rs -o /tmp/lock-tests
/tmp/lock-tests
rustc --edition=2024 -O probe.rs -o /tmp/lock-probe
taskset -c 5 /tmp/lock-probe > host.csv
rustc --edition=2024 -O --target aarch64-linux-android --crate-type lib --emit=obj lock.rs -o /tmp/lock-arm.o
```
