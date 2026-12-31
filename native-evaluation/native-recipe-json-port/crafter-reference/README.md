# Actual vanilla 1.21.8 Crafter pulse vs original native exact recipe registry

**Narrow observed gameplay reference, passed.** No client, GUI, player,
external network, Java mod or general Crafter compatibility claim. This adds
actual machine crafting evidence to the previous authored recipe-loader-only
and native exact transaction tests. No changes to Android APK, engine default,
game files, or user saves.

## Fixed authored cases

Original user project-owned fixtures are exactly
[`bridge_shaped.json`](../fixtures/bridge_shaped.json) and
[`bridge_shapeless.json`](../fixtures/bridge_shapeless.json), pinned by SHA256.
The shaped paper/stick pattern is 2×2 with a hole:

```text
P S
. P
```

Four new east-facing 3×3 vanilla Crafter blocks at x8,y201,z2/5/8/11; each
has an empty single north-facing chest directly east and an independently
placed/removed redstone block directly west. Every occupied input slot is
filled with a stack of exactly **two** ordinary items by a frozen command,
so a second copy of the same recipe remains available after a successful
craft. No disabled slots, side input, filters, hoppers, recipe remainders,
components, tags, UI, output-full or item entities are tested. All outside
fixture positions in a 48³ high-air margin are audited exactly on closed save.

Slot positions use zero-based row-major order in the 3×3 grid.

| Case | Input before pulse (slot: item, count2 each) | Custom observed output |
| --- | --- | --- |
| Normal | 0 paper, 1 stick, 4 paper | flint ×2 |
| Horizontally mirrored, shifted +1/+1 | 4 stick, 5 paper, 7 paper | flint ×2 |
| Missing-slot control | 0 paper, 1 stick | none |
| Shapeless authored fixture | 0 string, 4 copper ingot, 8 string | redstone ×1 |

Each positive row consumes exactly one from each occupied source slot, leaves
one in each same slot, inserts exactly the observed stack in chest slot0, and
does not produce another output while held powered. Missing row stays exactly
unchanged. Native comparison maps explicit item identities using the existing
[`map.json`](../fixtures/map.json), not arbitrary vanilla IDs.

## Actual local dedicated server evidence

Pinned existing local Mojang 1.21.8 server jar (SHA1
`6bce4ef400e4efaa63a13d5e6f6b500be969ef81`, size57,555,044; actual SHA256
also in sanitized aggregate), Java21, 1024 MiB heap, fixed seed. Explicit
EULA acceptance required for execution. No downloader. Each boot starts
Java inside a checked distinct user/network namespace, loopback interface
only and no nonloopback routes. Server binds 127.0.0.1:0, online-mode=true,
no client connection, RCON, query or status. One actual server at a time.
No-world-reuse across no-pack and custom worlds; custom restart uses its
own clean saved world only.

- Custom world enables vanilla + exactly the project fixture data pack;
  loaded 1409 recipes on both boots. Private copied recipe files and
  metadata independently rechecked against exact authored hashes.
- Independent no-pack world enables only vanilla and has empty external
  datapack directory, loaded 1407 recipes. **All four** same-layout machines
  remain inert through exactly the same frozen redstone pulse and hold.
  This disambiguates observed flint/redstone from coincidental vanilla recipes.
- Frozen insertion, same-game-time source edits, exact complementary
  Crafter orientation/triggered/crafting predicates and twice-read typed
  ordinary slot lists, bracketed by exact unchanged gametime and absence
  of dropped item entities nearby. Authoritative steps use `tick step 1t`
  acknowledgement and actual next frozen gametime, not elapsed wall clock.

### Observed narrow timing

The pulse is added while frozen. Offset0: all four triggered and no craft,
inputs unchanged. Offsets1–3: unchanged. **Offset4**: both shaped positives
and shapeless simultaneously show the exact completed inventory transaction,
`crafting=true`. Indicator stays true at offsets4–8, false9–14. Missing
control never crafts. Held signal remains triggered, but no second craft
occurs despite each valid input now containing another complete recipe.
At frozen signal removal after offset14 the source is absent, then ordinary
settle20 ticks and final freeze verify idle state and exact unchanged output.
No-pack world has triggered state but never a craft, output or input change
at any offset. This is observed post-tick state, not proof of internal Java
ordering, timer representation or arbitrary Crafter/redstone simulation.

Custom clean save/stop, cold restart, recheck and clean save/stop; no-pack
clean save/stop. All three exit0, exact 19 frozen temporal observations per
world plus one custom restart = **39** observations, 28 individually verified
one-tick steps. All three closed snapshots 4,096 exact target cells each,
8 typed input/output BEs each; total **12,288 target cells / 331,776 full
control-margin block cells / 24 block entities**. Custom final/restart
snapshot SHA256 identical `2e2406731cd09b53fe0d442c3eff9beb8ab8e94fb6b819adc610f18f5d70a2c9`.
No-pack SHA256 `c86823a4c565e9d33d1bebd198ee69cf20efec6f9ce78c18fc652bdff1dac62a`.
Independent verifier additionally rereads latest closed raw Anvil world in
each case (221,184 control cells, 16 BEs): all eight final Crafter
`disabled_slots` empty int arrays, `triggered` and
`crafting_ticks_remaining` typed integers0, block components empty.
This is a final-idle storage observation, not mid-craft timer persistence.

The first calibration custom run showed the same transfer trace and stopped
cleanly, but its audit rejected the unexpected actual recipe-load logger
prefix `ServerMain` (not an incorrect recipe number). It remains a failed
private report, not used for proof. A fresh custom2 world with the observed
anchored prefix was used for every successful custom assertion and restart.
Late source hardening pins copied authored bytes and retains understood
mismatching samples on failure; independent verifier rechecks the actual
copied fixture files. Native and source tests never import or extract game
code/assets.

## Actual original native registry comparison

`verify_report.py` independently validates the actual frozen/closed report
and latest raw final inventories, then projects the **observed** source and
final input/output lists into a bounded TSV. The small local Rust crate
loads the existing immutable authored NMOD and previously generated exact
NRECIPE1 registry, verifies both authority fingerprints, and uses the
actual existing Scan and Indexed match and aggregate Inventory transaction
paths. For each occupied cell it forms a normalized one-item token, not the
whole two-item source stack. Actual 3×3 geometry is retained (including
hole and shifted mirror); actual shapeless match uses the registry's grid
query plus its existing bag path.

Each real native aggregate stock starts with actual observed two-item
stacks' totals. Both paths:
- match normal, shifted mirrored and shapeless one-craft outputs with exact
  count/consumption; one atomic Inventory revision change and exact total
  counts for six commits;
- refuse missing input with NoRecipe, no inventory/revision mutation;
  two rollback cases.

The observed exact per-slot decrement is independently checked as a fixture
oracle. Native aggregate Inventory does **not** implement Crafter positional
slot extraction or scheduling; no assertion that its stock slot layout
equals Minecraft's 3×3 container. No-pack baseline validates vanilla's
absence of the authored recipes, not a native empty-registry comparison.

## Boundaries and reproduce

The same native checker cross-linked ELF64 AArch64 with Android API29; not run on Android. No physical phone, rendering, FPS, memory or performance comparison.
No disabled-slot behavior, multiple pulses, partial/blocked output,
ingredient remainders, all vanilla recipes, recipe tags, Java mods,
arbitrary redstone graphs or player crafting. Exact closed storage and
frozen timing here motivate a future original narrow machine implementation,
not general parity.

Original official references used for the concept:
- [Minecraft Java Edition 1.21, Crafter](https://feedback.minecraft.net/hc/en-us/articles/27547857163917-Minecraft-Java-Edition-1-21-Tricky-Trials)
- [Minecraft Java Edition 1.20.3, tick controls](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-20-3)

Run only with an already authorized, pinned **local** server jar and fresh
private output directory outside the source tree:

```sh
RUSTC=/path/to/rustc CARGO=/path/to/cargo ./run.sh --accept-eula /local/server.jar /new/private-output
```

Runner rejects noncanonical or in-repository output, nonempty work dirs,
and work dirs not owned by the caller with exact mode700 before any server
start. The verifier opens only bounded regular report/fixture files with
no-follow/nonblocking flags, reads at most cap+1 and checks open-file
identity/size/timestamps. Eight malformed-input/private-dir tests pass;
revalidation of the already closed actual worlds produces byte-identical
sanitized evidence (no server rerun). Generated private logs, raw world
files, raw reference reports and private Anvil JSON remain local. Only the authored geometry, exact observed typed
slot/flag traces, aggregate proof counts, snapshot SHA256 values, source
and native result are retained in this source folder. No game files or
binaries are committed. `results/actual.json` is the sanitized fixture
trace, `results/parser-tests.txt` bounded malformed SNBT/NBT/schema tests;
`results/source.sha256` pins the runner/verifier, authored input and
actual native source dependencies.
