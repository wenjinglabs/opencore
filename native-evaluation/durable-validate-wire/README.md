# WIP: isolated allocation-free metadata-only SWD2 / NWP2 store validation

Source-only experiment, not production or APK changes. The existing guarded
store repeatedly decodes complete canonical sparse delta entries solely to
extract metadata. Candidate shares the exact existing complete canonical
wire preflight (all identity, CRC, entry coordinates/order/material/base,
revision and logical decode-budget checks), removing only the temporary
materialization in the store's metadata path. Actual session reopen, NWP2
payload/stock authority, exact bytes/CAS/fsync/rename and ack do not change.
No acceptance change intended for ordinary valid and invalid wires; a
metadata-only operation can now succeed under allocator pressure where the
old unnecessary fallible entry-vector allocation refused. No reduced logical
limit; actual return of a decoded Delta still allocates and validates capacity.

WIP checkpoint: baseline and candidate counted A/B completed; full tests/ARM in progress. verify_wire.rs
is actual authored test source, not yet verified at this checkpoint.
