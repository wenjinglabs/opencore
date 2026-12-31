# Budgeted atomic 3D multi-section edit (isolated)

Exact frozen actual MCC1 3D owner, budget wrapper and batch-edit
extension combined only in a generated temporary module. Batch
preflight/commit remains authoritative, no change to single edit
or external worker behavior. Only an additive wrapper invokes
actual owner edit_batch and then the existing sync_canceled.
Failed and no-op batches preserve exact old pending ticket, staged
payload and logical budget. For changed batch, the owner drops actual
pending/staged hot payload before wrapper releases its pending-hot
reservation. Existing independently held encoded job leases are not
released early, even after cancellation and owner destruction; only
actual job Drop frees them. No new heap resource allocation by wrapper;
fixed preflight stack receipts belong to the earlier batch.

Three actual shapes (including 392 sections) with far target and two
live encoded jobs, one truly staged. Explicit late expected-current
refusal and no-op retain exact staged and logical bytes; actual 2-section
atomic edit clears pending, old staged and unstaged lease refusals,
dirty far begin refusal, exact full committed cells. Old leases remain
charged across owner destruction then release independently.

`RUSTC=/path/to/rustc ./run.sh`: 24 reservation/stale/drop gates,
1,687,552 exact committed cell comparisons. Counts are requested
logical payload and actual owned data validation, not physical RSS,
VRAM, power or phone performance. No actual persistence or production
integration.

Independent all32 supported shapes: 672 late invalid/foreign/order/no-op/
stale/snapshot/cancel/drop guards, 24,772,608 exact committed-cell
comparisons; staged reservation remains on failure/no-op and released
only after actual changed commit. External worker and snapshot leases
remained charged through owner destruction and actual thread Drop.
No total process or GPU memory claim.
