# Bounded typed-u16 section payload owner (isolated integration)

Original source-only integration of the existing
[section residency metadata planner](../section-residency/README.md),
[registry v2](../state-registry-v2/README.md), checked MCS2 and
[immutable MCC1 cold codec](../cold-section-codec/README.md).
This is a one-layer moving square working set, not another engine,
terrain generator, file storage system, full MC world, game/APK
integration or actual async worker. No game assets, raw sections or
real player world included.

## Typed hot owner and explicit transaction

Immutable caller Registry reference binds **all** hot payloads to the
same exact fingerprint; private fixed 4096×u16 cells (8192 bytes each).
Public read-only view has origin, fingerprint and exact current planner
stamp. Point reads return registry-checked StateId; missing section
`None` is distinct from loaded known-air state. No mutable slice/raw
numeric edit API. Canonical line edit validates stamp/index/registry
before mark_dirty and exact cell replacement. No-op edit preserves
revision and pending request. Actual changed edit, pin or save
ack that changes metadata epoch cancels pending staging after success.
All operations single-owner mutable borrow, no lock-free or concurrency
claims. Caller can copy immutable data externally, outside owner's
budget.

`Owner::<STRIPS>::new(&registry,radius,layer,Limits)` holds the existing
metadata Window and same Euclidean-modulo ring for payloads. One y layer,
signed section indexes within MCS2/MCC1 domain, radius0..31. Window
side² slots allocated once for metadata, payload only present when
loaded. Explicit staged move:
1. `begin_move(center,Format::Mcs2|Mcc1)`: validate target bounds,
   compute exact incoming count from rectangle overlap, refuse if old
   resident + complete incoming set + one temporary codec representation
   exceeds selected count/byte caps. Planner refuses dirty/pinned
   leaving sections; failed prepare preserves previous pending request
   and staged data. Success supersedes request and drops old pending
   data, without dropping resident payloads.
2. `incoming(request)` supplies exact ordered keys. Caller explicitly
   supplies borrowed bytes per key via `stage(request,key,bytes)`.
   Stale/wrong request/window/key or duplicate stage rejected before
   parsing. MCS2 path uses actual registry Section::load (format,
   length, origin, registry fingerprint, CRC and every state code)
   then copies validated raw u16 into hot box. MCC1 path uses
   ColdSection::parse (strict canonical checked codec) and decodes
   into the same hot array (codec's adaptive cold decode). Exact
   expected origin checked; wrong registry/invalid states/CRC or
   origin leave retained staging unchanged. Neither format is a
   hot compressed representation.
3. `commit(request)` refuses incomplete stages without losing pending
   (can retry). Verify every leaving resident backing and dirty/pin
   policy, incoming key/slot occupancy, exact ordered
   load acknowledgments and planner epoch/request. Allocate bounded
   leave-index/ack metadata scratch before planner commit. Only after
   successful planner commit, drop leaving clean payloads, move in
   already-validated owned hot arrays. Overlap payloads and stamps
   retained. No post-commit I/O, parsing, allocation, or fallible
   transaction operation. Unexpected planner rejection discards pending
   but preserves old resident metadata/payloads. Stale request after
   supersession, metadata change or cancel cannot commit/stage.
4. `snapshot(stamp)` explicitly encodes current validated hot cells
   as existing canonical MCC1 (returned bytes owned externally).
   Does NOT mark clean. `acknowledge_saved(stamp,read_back)` requires
   exact current key/window/generation/revision and canonical current
   bytes byte-identical to caller-supplied readback. Old stamp, wrong
   bytes or bad budget rejected; no bare mark-clean API. Caller is
   responsible for **actual durable write and verified readback**.
   This module verifies exact bytes, cannot prove physical disk
   durability, that readback came from a file, or survive process loss.
   Dirty/pinned leaving entries refuse movement until explicit
   verified acknowledgement/unpin. No silent overwrite/discard.

Example (real caller must obtain bytes from validated storage):

    let req = owner.begin_move(center, Format::Mcc1)?;
    let keys = owner.incoming(req)?.to_vec();
    for key in keys {
        owner.stage(req, key, supplied_checked_bytes(key))?;
    }
    owner.commit(req)?;

This only illustrates metadata and payload ownership. Actual loader,
filesystem, cancellation/work budgets, dirty journal and renderer
generation invalidation remain outside; no promise of atomic durable
file operation, implicit loading/generation or automatic migration.

## Explicit bounded memory

`Limits.max_owned_payloads` and `max_owned_payload_bytes` cap owned
resident + staged hot payloads plus one temporary parser/encoder
representation. Maximum count 2×area+1, minimum area+1; bytes
between area×8192+max(8192,MCC1 max8252) and
2×area×8192+max scratch. MCS2 stage charges one temporary validated
Section8192 and one new hot array8192; MCC1 charges up to8252
encoded temporary copy and one hot8192. Begin preflights all planned
incoming hot arrays and one format-specific temp, stage checks again
before allocating. Save/readback charges maximum encoded8252 before
construction. If budget cannot maintain old and all new until atomic
commit (notably teleport), refuse; no lowering view radius or early
discard. Failure atomicity applies to logical state; reservation
high-water can increase on failed validation because reservation was
checked. Peak reserved is conservative capacity bound, not actual
RSS and not measured CPU stack/allocator usage.

Metadata bounded separately by fixed ring, one internal pending Plan
and stage array, max entering/leaving area, and bounded temporary
leave-index/ack vectors. `memory()` reports resident/staged backing,
retained and conservative reserved peaks, metadata backing and peak
commit scratch. Existing Window inline/backing included; owner inline
fields, allocator headers/rounding, temporary stack arrays (e.g.
8192-byte hot initialization/codec scratch), codec static tables,
registry, caller borrowed input/returned snapshot bytes, copied views,
caller key vectors, OS memory and GPU excluded. No process memory cap
or OOM recovery guarantee; bounded Rust allocations may still fail at
allocator/OS. Caller may own unbounded external bytes and must cap
them independently. No new allocations after metadata commit.

## Tests / proof

15 Rust tests (four new owner, 11 imported registry/CRC/planner), real
MCS2 and MCC1 validation, wrong origin/CRC/fingerprint, known-air vs
missing, incomplete/duplicate/stale requests and supersession,
budget refusal preserving pending staged data, dirty and pin
refusals, save-readback exact current revision, no-op/invalid edits,
reload fresh generations, retained overlap dirty/pinned state,
and 100 randomized moving-window commits comparing complete hot
typed arrays, exact generations and origin across full/strip planners.
All passed against frozen cold CRC codec commit 39d5b51. ARM64
Android object cross-compiles (not run). No raw official test world.

## Matched actual checked payload staging on synthetic shape

Original synthetic fixture made from **aggregate only** natural reference
histogram (QA 216 sections: 135 uniform known-air only, 63 mixed,
18 other-only; nonuniform palette-size distribution 5..35). For 216
possible hash classes these counts and histogram are used; palette
classes permuted independently of occupancy, not claiming measured
joint distribution. Synthetic positions/IDs, mixed air approximately
20%; a small working window samples only a subset, not the exact
actual distribution. Dense stress uses 300 synthetic validated extension
IDs, forcing MCC1 dense representation. No actual terrain generation,
raw state data, real-world coordinates or gameplay comparison.

CPU-pinned Linux host Rust1.97, 12 alternated AB/BA pairs per case,
same Window<false> baseline metadata invariants. A MCS2 input, B MCC1
input; both real validated codecs produce exactly same hot u16 arrays
and ring transitions at every tested move (full random parity tests),
host sample verifies all final section digests/generations, same loads,
resident+retained sizes. Time includes in-memory prepare, caller
key/byte lookup, actual checked validation+decode/copy, stage and
commit. External fixture encoding and initial resident load outside
timing; no disk/network, streaming worker, rendering, real camera or
frame time. Includes differing CRC and validation implementations;
not a pure compression-only speed comparison.

[Final matched raw](results/host-paired.csv), [summary](results/summary.json),
[source hashes](results/source-inputs.sha256) and earlier identical-source
repetition before commit retained separately.

| Workload | A→B input bytes/sample | Paired median wall change | B wins |
|---|---:|---:|---:|
| Shape horizontal radius2, 200 moves/1000 loads | 8,248,000→1,301,800 | -86.22% | 12/12 |
| Shape diagonal radius3, 120 moves/1560 loads | 12,866,880→591,600 | -94.90% | 12/12 |
| Shape teleport radius2, 80 moves/2000 loads | 16,496,000→1,777,280 | -86.60% | 12/12 |
| Dense radius2, 200 moves/1000 loads | 8,248,000→8,252,000 | -66.22% | 12/12 |

Both formats same hot resident bytes (r2 204800, r3 401408) and
retained old+incoming peak horizontal r2 245760, diagonal r3 507904,
teleport r2 409600. Conservative reserved peaks additionally include
one temp representation: A/B horizontal r2 253952/254012,
diagonal r3 516096/516156, teleport r2 417792/417852. Peak count31/63/51
including temp, all within cap. Metadata backing equal r2 1480,
r3 2824 (selected backing only), commit scratch matched as measured.
Cold reduces *borrowed input bytes* for shape, not hot memory; dense
input slightly larger despite faster implementation. No compressed hot
default, no universal disk format switch, actual ARM timing, peak RSS,
game speed/FPS/energy or rendering claim. Explicit cold boundary
candidate only.

## Reproduction

    sha256sum -c results/source-inputs.sha256
    rustc --edition=2021 -O -Dwarnings --test owner.rs -o /tmp/payload-owner-tests
    /tmp/payload-owner-tests
    rustc --edition=2021 -O -Dwarnings host_probe.rs -o /tmp/payload-owner-probe
    taskset -c <allowed-cpu> /tmp/payload-owner-probe >/tmp/payload-owner-pairs.csv
    rustc --edition=2021 -O -Dwarnings --target aarch64-linux-android --crate-type=lib --emit=obj owner.rs -o /tmp/payload-owner-aarch64.o

No network, assets, game files or compiled binaries included.

See [LOOKUP.md](LOOKUP.md) for additive read-only hot cell access evidence (stamped APIs unchanged).
