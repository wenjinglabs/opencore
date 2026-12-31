# WIP: packed immutable canonical builtin table
Separate C experiment after exact prior source-only resident-state-layout
A/original and B/static &str-table full proof. Same exact original engine,
registry extension validation, identity and all storage/owner/renderer
semantics. C replaces only fixed builtin canonical table access with
one exact immutable 6,133-byte ASCII text and checked monotone u16 offsets
[116]. No pointer-per-entry table, no unsafe slicing; compile-time total,
order and ASCII checks plus checked str::get. Complete existing canonical
fingerprint and raw-ID/extension checks remain. No new default, production,
APK or PSS claim. WIP source only, compile/measurement/tests pending.
