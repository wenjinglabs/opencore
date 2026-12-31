# Independent validation of the adaptive phone probe

The tests make no gameplay, power or ARM performance claims. Do not publish private handset JSON.

* `selector_qa.rs`: independent full stable-sort-then-truncate oracle vs included pinned A/B and a candidate, exhaustive three-symbol streams through length eight, longer changing runs, duplicate tuples, large room, scratch reuse and traced live heap growth. (Tracking excludes input/oracle, allocator metadata and hidden transient realloc implementation details; not RSS.)
* `wide.rs`: unlike the unique coordinates in the speed workloads, ties here make all four 64-bit section-mask words observable. 768 independent cases.
* `reports_v2.py <release-host-exe> <output-dir>`: both profiles; five error invocations; exact Python sorted tuples/digests on 24- and 48-byte keys; all nine fixtures, operation counts, each sample, counterbalanced A/B/C permutations and positive thread CPU nanoseconds.
* `late_fault.sh`: builds a separate temporary crate with a deliberately incorrect C digest on the ninth case's second sample group. Expects only `repeat_parity`, without partial traces. Does not modify production sources.
* `apk_audit_v2.py <signed.apk> --build-tools <dir>`: verifies v2 package/version, manifest, no permissions, compile target, DEX layout, AArch64 ELF, dynamic exports and dependencies, modern single-signer signature and 16 KiB alignment.
* Exact selector QA (from the parent work directory): `adaptive-topk/qa/run.sh adaptive-phone/native/src/adaptive.rs reentry`, followed by `adaptive-topk/qa/run_wide.sh`.

Comparative result per candidate: 97,630 exact narrow cases and 768 exact wide cases. On the 8192/64 fresh-scratch narrow fixtures, peak additional *live allocated bytes* up to 3,072 for each ring candidate and single-Vec batch lanes; up to 6,144 for dual-Vec batch. Include hashes rather than identifying experimental implementations by version alone.
