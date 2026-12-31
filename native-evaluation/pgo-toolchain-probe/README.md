# Rust 1.97 LLVM PGO toolchain smoke (host only)

The [Rust book's PGO workflow](https://doc.rust-lang.org/rustc/profile-guided-optimization.html) uses instrumented representative runs, merges raw LLVM profiles, and recompiles with identical optimization flags plus the merged profile. The [Rust compiler developer guide](https://github.com/rust-lang/rustc-dev-guide/blob/main/src/profile-guided-optimization.md) explains profile-weighted inlining and layout. These are compiler capabilities, not evidence of a speedup. Relevant current mesh prior art is the [Voxelize May 2026 optimization report](https://github.com/voxelize/voxelize/blob/main/crates/mesher/OPTIMIZATION_REPORT_2026-05-18.md), which motivates separating sparse from dense work. The [binary greedy meshing reference](https://github.com/cgerikj/binary-greedy-meshing) uses precomputed occupancy masks and merged faces; a full replacement cannot be assumed to preserve current exact face order, seams, render quality and budget. No external source copied.

## Actual tool proof, 2027-01-01 Beijing

- Restored selected Rust 1.97.0 (LLVM 22.1.6). Instrumented tiny authored probe, result 2498500, generated one actual 1592 B raw profile.
- Existing Android NDK r27c LLVM-profdata 18.0.3 failed merging, exit 1, profile format 10 vs expected 9. Do not silently use it for Rust PGO.
- The already-pinned Rust release TOML (`https://static.rust-lang.org/dist/channel-rust-1.97.0.toml`, date 2026-07-09) listed official matching LLVM tools archive `https://static.rust-lang.org/dist/2026-07-09/llvm-tools-1.97.0-x86_64-unknown-linux-gnu.tar.xz`, SHA256 `a847ff42fffb4cd8919c63238a7981d89789bb732e2b784c346347ed3d55bd95`. Downloaded 39,135,872 B, verified exact hash before extraction. llvm-profdata version 22.1.6-rust-1.97.0-stable accepted the profile; IR instrumentation, 10 functions, 53 blocks, count 2519. The recompiled profile-use probe executed and returned exactly 2498500.
- This is host-only functional enablement, no actual speed or memory benchmark, no product change, no profile or executable committed. Host profile weights are **not** physical ARM64 device data. Do not cross-apply to shipping native ARM without target-equivalent evidence.

## Next experiment design

Use an isolated exact selected native source stage, same compiler options A/instrumented training/P-profile-use. Keep training and evaluation routes disjoint; representative cold open, edits, accepted/rejected control, near/far/diagnostic draw and save/reopen with exact correctness. Count profile warnings/missing functions, preserve ABI/modes/exports and output parity, compare fresh balanced A/B CPU+wall tails and size. New compiler flags require separate review; no runtime auto-learning or shipping default from a smoke test.
