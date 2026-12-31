# Native preview path-independent rebuild evidence

The exact 0.12 Core ZIP was extracted into an isolated directory and both
native libraries were actually crossbuilt using pinned Rust1.97.0 and NDK
r27c API29. Preview JNI22 and typed C tc_24 symbol sets/dependencies and
all four 16 KiB LOAD alignments matched, but the binaries were not
bit-identical to the shipped binaries (normal source/output path and
provenance differ). The 0.13 dependency closure was separately extracted
and crossbuilt with the same ABI checks by independent review. These are
real build/ABI checks, not a physical Android run.

Future preview `native/build.sh` remaps the project source root to
`/OpenCore` and build output to `/OpenCoreBuild` for Rust and Clang.
A/B independent directories with identical extracted 0.12 sources and the
same flags yielded exact preview SHA
`13a6b02c1c00ba931bd873794c30b3f14231666157fe8d1e14485ddf4c922504`
in both. With the actual revised script and the 0.13 Core source,
two fresh extracted directories yielded exact preview SHA
`efb81c853173fc5b949f8d5f06e0bb2a26befb2af1aee155ca6090245ea501e1`
in both. This does NOT replace the previously signed 0.12/0.13 libraries,
which used the original script. Standalone typed C API build was also
identical in the isolated A/B remapped experiment
(`026c361d9e955b1707b090011404f1309b1aa289a1f6f857e135f0614057b1d2`);
its shipping source and pinned prior binary intentionally remain unchanged.

The remap does not promise identical output across different compiler,
NDK, sysroot, standard library or dependency versions, nor reproducible
APK signing/ZIP timestamps. `rebuild-preview.sh` verifies a pinned Core ZIP,
extracts bounded source into two fresh dirs, calls the included actual
builder twice and verifies both equal each other **and the shipped native
library bytes**. No private signing key required. This test is for future
remapped releases; pre-remap 0.12/0.13 may correctly fail exact shipped SHA
comparison despite building the same ABI. Keep exact previous binaries and
signed APKs unchanged.
