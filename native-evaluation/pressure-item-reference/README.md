# Original narrow item-only pressure plate scheduling

The actual closed 1.21.8 headless item fixture in results/vanilla-item-plate.json
observed 24 rows including initial, activation0..9 and removal0..12.
Stone remained false; oak turned on one logical tick after item presence
and turned off at tick21 (12 ticks after removal at9). This motivates
an original explicit item-presence input and 20-tick recheck deadline.
No living entity category, arbitrary collisions, weighted plates,
redstone network or generalized Minecraft scheduler inferred. The
earlier armor/pig attempts failed expected activation and are not in
this model.

Scan updates each plate with the explicit absolute due; the alternative
uses the actual pinned original indexed heap TickQueue. At most one
event per plate, 1..4096 plates, fixed absolute horizon1,000,000 ticks,
one explicit queue constructed with capacity equal to population (not
caller-supplied arbitrary queue), bounded serial cannot exhaust under
these constraints. Item presence changes explicitly; activation checks
next tick, powered oak rechecks20 ticks later, stone ignores this
item-only input. Duplicate presence edits preserve the existing due.
No generic callback batching or automatic world mutation. Output
state and pending deadline exact, invalid/outside input rejects.

`RUSTC=/path/to/rustc ./run.sh` compares both paths against the actual
narrow trace, plus synthetic repeated random explicit item edits and
exact full state at each tick. No performance or mobile claim yet.

## Specialized deadline wheel and host benchmark

A separate bounded 21-slot bitset ring is specific to this narrow one-/
twenty-tick deadline model. Each plate has exactly one absolute due or
none; one bit for its slot, no serial-order/priority/callback claim.
At most 64 words per due bucket, deterministic set-bit iteration,
fixed memory, resets due exactly on processed tick. Retains the same
full state and explicit horizon. It is not a general TickQueue
substitute. User can deliberately choose a representation later.

Two-affinity host A/B scan vs general indexed heap over 1,024 logical
steps, then A/B/C balanced comparisons including bitset wheel. Cold
construction outside the timed interval; Scan and Indexed exact state
compared at every untimed benchmark tick, each timed path including Wheel
checks the full final state and digest. Separate verify.rs compares all
three paths at every randomized tick. 288 initial
AB raw rows and 432 three-way raw rows. CPU clock_thread_cpu and
monotonic wall; named state backing, heap vector and peak map logical
bytes (not total BTreeMap heap) separately recorded.

- General heap sparse/dense workload often substantially slower despite
  idle avoiding full scan; no generic queue default.
- Fixed bitset wheel CPU paired medians vs full scan, 4096 idle
  −97.88%/−98.05%, sparse −93.86%/−96.19%, dense repeated restate
  −32.72%/−41.54% on two host affinities; 256 sparse −93.61%/−86.41%,
  dense −74.27%/−67.95% with one affinity showing adverse worst tails.
  Wheel extra fixed backing 672B/10752B for 256/4096, no BTreeMap;
  scan has no extra bitset. These are synthetic fixed input counts,
  not Minecraft entity/tick throughput or mobile performance.
- Keep original default; use only behind reviewed exact behavior and
  a measured workload that warrants the extra named storage.

Independent first model oracle 44,284,428 exact plate checks,
1,268,928 edits,280,032 malformed refusals and absolute horizon.
Specialized wheel independent hostile/raw review pending.

Final independent wheel oracle also matches all three paths across
44,284,428 exact plate checks, 1,268,928 edits,280,032 invalid index/count
refusals, absolute cap and pending future due. Raw 720 total rows
(288 AB+432 balanced ABC), full exact digests and edits, 72 paired
timing statistics independently recomputed. ARM64 relocatable object
compile-only succeeds. No default or general queue claim.
