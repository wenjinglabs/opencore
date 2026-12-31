# Scope and invariants

Scope: bounded nearest-K selection of a stream of fully ordered, Copy tuple
keys. This checks the isolated selector, not the Rust engine or scheduler.
B = accepted-key buffer periodically partitioned at max(32, 2K), not a heap.
A = materialize all keys then partition; only the winners are sorted.

**Prefix-ring candidate**: in nonincreasing mode the last min(K,seen) entries
are prefix winners including multiplicities. When full, cursor indexes
the oldest (largest) winner and its predecessor modulo length is the newest
(smallest). On a rise, preserve every retained key, process the current key
exactly once, initialize a cutoff only from a full prefix, and compare *all*
tuple fields. The initial cutoff may be conservatively large; replacing it
with the true Kth of the retained union at partition is sound. Sorting/
reversing the exact winners establishes final ascending order. For a fully
descending ring, rotate by oldest index then reverse. Ties are interchangeable
only for complete equal keys; payloads ignored by Ord would need explicit
tie semantics. K=0 must return before indexing/subtracting; sparse input and
K=usize::MAX must not request a K-sized upfront allocation.

**Optional re-entry**: a last K accepted elements slice verified nonincreasing
and with maximum <= every earlier retained key is itself the exact winner
multiset. Previously filtered/partitioned keys cannot improve this multiset
because the maintained prefix already had K winners no worse than those keys.
Resetting cutoff after this proof is safe; a sample of adjacent values alone
would not be safe. Early disagreements followed by a long descending suffix
can defeat irreversible fallback; regular inversions can defeat re-entry. No
algorithm here proves that the path chosen is the fastest for a given input.

**Alternate two-lane candidate**: once full, kept is the winner multiset for
previously flushed blocks with valid min/max, and pending contains only
potentially better new keys. Rejecting x>=max is safe for an exact multiset.
If a whole block of K new keys has max <= min(kept), the block replaces the
old winners, ties included; otherwise partition the entire concatenated
multiset, including any partial tail at finish. After flush recompute bounds.
For the one-Vec variant, swapped lane identity affects indices: a partial
last block after an odd number of lane rotations must copy K retained keys
from the second half to follow the partial pending lane before partition.
Public finish sorts the active subslice; do not read stale keys from the other
lane or treat backing Vec.len() as winner count.

**Capacity**: new growth can be input-independent at fixed K. Vec capacity
rounding, retained high-water, tuple width, stack/in-struct copied cutoffs and
allocator transient or retained allocation are distinct. Two-Vec version
must count BOTH buffers; mixed flush can yield more than 2K slots and both
buffers may grow after swaps. One-Vec profiles must not claim lowering an
already allocated old engine buffer. Room varies each scheduler tick; preserve
existing scratch by moving it through with_scratch/finish (ring) or design a
reuse API accepting new K (fixed-K lanes API cannot do so). Light/mesh are
independent scratch owners; a columns snapshot and mesh jobs are not counted.

**Phone evidence**: v0.1.0 baseline and candidate were deterministic, same
N=8192,K=64 fixture, 24 selections per sample, 12 AB/BA pairs, thread CPU.
The physical report has no FPS, total RAM/PSS, watts, long-session temperature,
or world output. Its mask is u32 in a 24-byte Key; prior engine-shaped probes
also exercise the four-u64 section mask and three-field light tuple.
For A/B/C use each of the six permutations equally often, identical input
and completed work, compare within each block. Warmup digest and in-sample
exact equality; input construction outside timing, selector detection, helper
allocations and output ordering inside timing. A single seed and many repeats
only measures that fixture. Include first-pair inversion, late break, ties,
ordered blocks, and multiple seeds/room values as limitations or controls.
No claim of selecting an optimal execution path from these synthetic runs.

Independent fresh x86 host checks compiled release-like with integer overflow
checks and the locked Rust 1.97.0. Each of four implementations passed 88,503
exact multi-set/capacity cases. Oracle uses histogram expansion via BTreeMap
instead of any of the candidate partition algorithms. Physical phone
performance is not predicted by the following separate integer-comparison counts:

| N=8192, K=64 | B | ring | ring + proven re-entry | one-Vec lanes |
|--|--:|--:|--:|--:|
| fully descending | 47460 | 8191 | 8191 | 16509 |
| swap 0/1 only | 47460 | 47461 | 8192 | 16510 |
| swap every 64 | 47548 | 47549 | 47676 | 16960 |
| shuffled | 11060 | 11061 | 11070 | 11831 |

Measured 48-B full-width ring scratch capacity for 16384 descending inputs,
K=64: fresh=3072 B, inherited 32768-slot scratch=1572864 B; persisted
high-water is not released. First-pair inversion raised fresh scratch
capacity to 6144 B, even when a later re-entry restored ring execution.
SHA256 source identifiers:
ring 16005dfeeb7564f976850b1ab838452603a38835cb0e6028d34dde35d0d46006;
ring-reentry 6dcd0ba5a63afe8f07c5a0328de58742b5359b7fcd0a253bf6b7f53d2c17a59d;
two-Vec c8ab154e7f9728d17b640a9ee5aa6121daaad92f98cd96aa00ac874f789ce6ca;
lanes 35b92d5161c4150f3d9b9b547db68b37b585f876e483f60b95adf216006159c8.
