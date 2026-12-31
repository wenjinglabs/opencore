# Persistent leaf distance, frozen vanilla 1.21.8

Author-created isolated line: one oak log and seven persistent, dry oak
leaves span a signed section boundary along X (including a chunk seam).
With `randomTickSpeed=0`, no random decay, no players, no rendering.
Only pinned official server already present locally; explicit EULA
approval required through existing prepare guard. No binaries or worlds
are included.

A baseline of distance 7 throughout, then exact frozen input
insertion and removal. One tick at a time, complementary exact block
predicates for every distance 1..7 and persistent/waterlogged state.
Each observation has the same confirmed integer game time at start and
end. Insertion spreads one adjacency per tick (distance 1 through 6);
removal increases alternating values until all 7 after six ticks. The
narrow line trace is not a general vanilla scheduling, random-decay,
tree-shape, mod or biome oracle.

Actual authorized local run: 10 insertion and 20 removal samples,
31 including initial. Observed frozen game time 83→111, both phases
clean exit 0. Closed region audit of all 110,592 cells after each
stop/restart: exactly seven persistent leaves at distance 7, all
other controlled margin air. Random tick command confirmation
was observed in the original console and is explicitly gated in
this reproducible source. Only a relative authored aggregate is
committed in ../../leaf-distance-reference/results/vanilla-line.json
(no raw world, NBT, console report, device or player data).

Reproduce with an existing empty private working directory:

```sh
python3 -B leaves_distance_fixture.py --jar /path/to/pinned-server.jar \
  --work-dir /path/to/empty-private-directory --accept-eula
```

No client or launcher benchmark.
