# WIP: actual original resident owner/state memory profile
Source-only profiling of frozen Rust original 3D owner, read-only/typed
editable/finite core. No production edits, renderer/collision optimizer,
new representation or save-format work. Exact synthetic shape profiles
measure actual Rust requested live/peak bytes, not RSS/physical memory.
Candidate under consideration only: fixed immutable built-in canonical
state strings currently recreated for every Registry; verify source and
actual memory before any isolated optional implementation.
All source/tests here WIP, compilation/measurements pending.
