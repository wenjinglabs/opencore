# Isolated flat redstone line: settled-value reference

This original Rust prototype does not execute Minecraft or modify the APK.
It models one tightly bounded topology: source (redstone block or air) at
the west end of a single flat +X straight line of 2–64 dust cells, with a
single lamp at the east end and stone supports below. All dust has east/west
side connection and north/south none. No isolated dust dot, turns, branches,
crossings, slopes, multiple sources, other signal consumers, adjacent
conducting structures, or arbitrary world import are supported.

Setting source on calculates wire strengths starting at 15 and saturating
down by one along the path. Source off gives zero strengths. The lamp's
settled target is lit iff the last wire has positive strength. The model
recomputes from scratch, not a real tick/update scheduler. In particular it
makes no claims about signal propagation timing, update-order effects,
transient states, lamp switch-off delay, world persistence or general redstone.

## Source and verification

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes main.rs -o /tmp/redstone-tests
    /tmp/redstone-tests
    rustc --edition=2024 -C opt-level=3 main.rs -o /tmp/redstone-model
    python3 test_reference.py /tmp/redstone-model

Five Rust tests passed, including independent path worklist vs direct
settled model for every length 2–64 through eight toggles. Four Python
tests independently construct synthetic section states and check all eight
phase/section fixtures, rejecting wrong power, lamp/source states, branch,
cross-side/elevation, missing support, stray geometry and missing/duplicate
or wrong-origin sections. These synthetic tests are not real game evidence.

The real-reference adapter accepts eight private complete Anvil section
exports from the separately authorized official server fixture:

    python3 verify_reference.py --model-bin /tmp/redstone-model --snapshots /path/to/private-run

Expected names redstone-private-{powered,off,repowered,restart}-x{0,16}-y96-z0.json,
using the existing exact section JSON schema with property maps preserved.
Source and lamp rows use x=1, y=101 and z=1,4,7,10,13 for lengths 2,5,15,16,17.
Each dust x=2..N+1; lamp x=N+2; stone supports x=1..N+2,y=100.
The wrapper uses the compiled Rust output, compares all source, support,
wire connection/power, and lamp block states; any other cell in the complete
two sections must be recognized air with no properties. Unexpected actual
geometry is a failure, not silently mapped or discarded. It checks all
32,768 cells across the four phases, including the chunk seam at x=16.
It reports only aggregate mismatch counts and, on exact success, verified
wire endpoint strengths and lamp states; no raw grid is published.

The native restart phase is a fresh computation with source on; the real
server restart must be established by separate actual-server evidence.
The wrapper itself cannot prove where supplied JSON came from and must not
be used to label synthetic fixtures as actual official measurements. It
does not benchmark server TPS, client FPS, delay or power consumption.
Use only the trusted locally compiled model binary.

## Actual official 1.21.8 saved-state comparison

The separate authorized server fixture ([official test protocol and aggregate evidence](../mc-headless/qa/REDSTONE-LINES.md)) completed four clean boot/stop phases.
The first attempt to decode an active server's flushed region file failed
strict sector-length validation; it was not reused or treated as a pass.
The clean-stop rerun produced all eight independently decoded section
snapshots. Rust comparison accepted every saved cell:

| phase | cells checked | mismatches |
|---|---:|---:|
| powered | 8,192 | 0 |
| off | 8,192 | 0 |
| repowered | 8,192 | 0 |
| restart | 8,192 | 0 |
| total | 32,768 | 0 |

Each phase checked 130 controlled cells (including supports) and 8,062
outside-line air cells. With source on, N=2/5/15 had endpoint strengths
14/11/1 and lit lamps; N=16/17 had strength 0 and unlit lamps. With source
removed all five endpoint strengths were 0 and all lamps were unlit.
Repowering and the separate server restart matched the original steady
states. This is actual server-backed settled-state parity for the exact five
isolated lines, not timing or redstone update-order equivalence.

A second independent source oracle is provided:
`python3 independent_oracle.py /tmp/redstone-model [PRIVATE_SNAPSHOT_DIR]`.
It verifies all 63 supported wire lengths and 8,316 phase wires, 17
malformed/topology/phase negatives, and (when supplied) the complete actual
private snapshot grid independently.
