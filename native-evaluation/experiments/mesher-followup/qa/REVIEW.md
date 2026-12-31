# Independent bounded-packing allocation audit, third round

Fixed upstream Starling MIT revision 97dd36553a67cbd7af3038603464f7725b9efaa0; input hashes checked by runner. Existing license/third-party notices retained. Exact packed-record implementations are extracted from upstream and each patch with equivalent safe little-endian field-word serialization in place of applicable bytemuck operations. No engine/assets/Android runtime required; harness compiled and run using locked Rust 1.97 x86_64 host.

Three candidate snapshots:
- `old-negative.csv` uses previous `34597aa193ccddff14717e0b184e4627501792592c02583d38868b61426496cf` (both output reservations geometric).
- `exact-reserve.csv` uses intermediate `f2368dd01fb93963a39e6b0ad92db0c2287a0aa432f8af42957dc64f7ce015c3` (both exceptional output reservations exact; new staged chunks).
- `final-reserve.csv` uses frozen `451ce3d9fcf18ade639d56edf3299977be558963a847741137f307e42f5cd98a` (initial exceptional header geometric, final tail exact).

All 72 independent large-mesh strict proof threshold cases (4097/8192/8193/16384 input quads, present tint count 4095/4096/4097/n−1/n/n+1, success count need±1) match full packed output. Cold/warm single final spill comparisons independently match original packed words. Stage extends up to 256 packed records per iteration; both preconditions prove there is capacity for all observed records before extension. Rejecting after a batch rather than a single item is semantically safe because full count is monotone and does not mutate user input; maximum unnecessary packed work after crossing threshold is 255 records. The 96 KiB staging cap, short-tint threshold and original spill relative offsets remain.

## Previously failing counterexamples

| Scene | Old baseline | Previous candidate | Intermediate | Final |
|---|---:|---:|---:|---:|
|8192 one final spill, retained output+TLS bytes|426080|491520|295008|295008|
|16384 one final spill, retained output+TLS bytes|852064|884736|491616|491616|
|8192→8320 accept, 128 growing calls, reallocs|2|1|32|1|
|8192→8320 reject, 128 growing calls, reallocs|1|0|0|0|
|8192→8320 one-tail spill, reallocs|2|1|1|1|

Frozen candidate corrects both regressions. In the one-last-spill cold case new has 2 allocs + 1 realloc, original has 2 allocs and no realloc; both versions then perform zero allocation and reallocation calls across 8 repeated identical warm layouts. For pre-existing output cap one slot less than padded head, n8192 retained 622544→491472 bytes; n16384 1245136→884688. Both have one allocation and one reallocation. For n2048→2304 (256 growing calls), accepted/rejected original and final reallocs 2→2 and 1→1 respectively; single-tail spill 2→1. Replay the same sizes through already-warmed buffers: no allocations in all three growth kinds tested. Fresh per-thread scenarios, one baseline/candidate TLS state each.

## Memory-pressure caveat

Counting allocator observes alloc/realloc/dealloc call arguments and capacity of these vectors. `sum_requested` is a sum of complete allocation/reallocation request sizes, not simultaneous memory. `peak_logical_live` counts active requested bytes (including pre-existing output/TLS vectors), treating realloc as replaced layout. `possible_realloc_overlap` is a hypothetical upper accounting for these requested buffers *if realloc uses separate old+new allocations before release*; it is not an observed peak or physical RAM. Inputs, allocator metadata, virtual mappings, thread stack, OS page, GPU state and full engine are excluded.

A fresh 8192 one-spill layout's frozen candidate has logical live peak **295008 B**, but old/new header backing could briefly overlap (491616 B), whereas original logical peak is 426080 B. n16384 new logical peak 491616 B, possible overlap 884832 B, original 852064 B. Actual allocator may grow in place; these tests cannot show physical transient peak, OOM recovery, power or phone RSS. Even with these allocator regressions corrected, retain evaluation status until independent CPU and same-device pressure/resume tests pass; a real allocator failure is not handled by ordinary reserve.

Reproduce (no fetching, assets or dependencies):

    python3 check_growth.py /path/to/original/packed.rs /path/to/original/mesher.rs /path/to/candidate.patch /path/to/rustc

The harness produces one threshold verdict line, followed by CSV with units bytes/calls/iterations. The three data files capture actual old/intermediate/final patch executions; keep all negative evidence. This audit does not time frame/CPU or imply full mod compatibility.
