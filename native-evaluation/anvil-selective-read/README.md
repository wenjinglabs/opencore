# Selective seek-based Anvil chunk reader

Isolated bounded read-only alternative to loading a whole region into
a Vec before invoking the borrowed container parser. Accept an already
authorized regular closed file FD; validate exact aligned file length
8 KiB..512 MiB, every occupied location, extent overlap/duplicate order,
and every occupied five-byte prefix (length, codec; external/unsupported
fails even when unselected). Only selected compressed payload allocated,
bounded by record sectors (max1,044,475 B). Same FD dev/inode/length/
mtime/ctime checked before/after index and payload read; selected prefix
rechecked. Missing remains missing, negative region coordinate Euclidean
mapping exact. No input writes, decompression, NBT, game runtime, raw
record exports or Android app integration. No guarantee against an
adversarial mutable source; caller must supply an authorized stable
closed or immutable file. A non-regular/non-seekable document provider
must be handled by a separate explicit bounded import strategy, not
silently reading unbounded data. Host probe opens only named authorized
files; path discovery/SAF/permission remains caller responsibility.

Memory: fixed boxed 1024-entry record metadata (12,288 B on measured
host), 8 KiB header + fixed 1024 extents during index on stack, five-byte
prefix, one owned requested payload per caller read. Not RSS or disk
memory mapping; caller-retained multiple chunks and OS cache uncounted.
4 actual authorized closed region files total4,071,424 bytes; all841
occupied record locations and compressed payload bytes matched existing
borrowed strict container parser independently (no raw payloads or file
names included in source). This selective reader can avoid allocating
the entire region (max512 MiB), especially for one chunk. When caller
already has a validated immutable complete buffer, borrowed parser is
still appropriate.

Authored sparse 512 MiB max region (sparse logical file, not full
buffer), full1024 slots and max255-sector extent, changed FD rejection,
265 synthetic malformed/fuzz framing cases exact original Error variant.
AArch64 Android object cross-compiled, no actual device execution.

## Host benchmark

Two pinned x86_64 CPUs, twelve alternating AB/BA pairs each. Each
sample 12 repetitions over four actual closed region files: A opens/
reads full file, validates entire framing, returns one occupied chunk;
B opens/seeks, validates all prefixes + extent index then reads only
one corresponding occupied chunk with same identity/prefix guards.
Full payload rolling digest equal, all841 payloads checked separately.
The selected record per file is a deterministic first occupied key
(not public world coordinates); no decoded/NBT/rendered content. Warm
host page cache/command I/O, not physical Android disk latency.

| Host CPU | Paired median wall B/A | Thread CPU B/A | CPU wins |
|---|---:|---:|---:|
| CPU8 | -44.99% | -44.99% | 12/12 |
| CPU5 | -43.54% | -45.88% | 12/12 |

No general IO throughput/worst-case win claim: full prefix scan means
up to1024 seeks/syscalls, Android storage latency and reading most chunks
can favor full-buffer path. This is a bounded selective option, not a
replacement for existing parser or an all-Minecraft import speedup.
Raw [CPU8](results/host-checked8.csv) / [CPU5](results/host-checked5.csv)
contains aggregate timing and byte counts only. Reproduce with exact
authorized locally available stable region files:
`RUSTC=... CPU=... OUT=... bash run.sh <region files>`.
Authored tests need an output filesystem allowing sparse files; temporary
synthetic files removed by successful test, actual inputs never modified.
