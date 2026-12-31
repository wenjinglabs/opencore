# Independent actual post-pack ARM64 rebuild check

Additional source-only assurance **after** the reviewed Next APK/Core
pair was assembled and separately audited. This does not change, sign,
publish, install or test the APK/Core, nor replace the previous actual
separate native A/B and final archive extraction proofs. The already
reviewed original 0.24 artifacts and Next side-by-side identity remain
unchanged.

Use the exact two actually assembled final reviewed Next Core ZIPs
(1,965,437 B each, SHA256
`6ff671a84234a031c35ff4f8f2937b52b98cc6cbf7213636277c3d809833d6d9`).
Both contain the expected exact reviewed native DSO
`8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643`,
bound actual signed APK/audit/approved review, exact source and remote
tree, 339 archive entries and original331 native source paths/bytes/
modes. The verification manifests from the already-reviewed native
preparation are used solely as expected hashes and modes; those
checkout source files and previously compiled objects are not compiler
inputs.

The script independently extracts each actual ZIP into its own new
private scratch root, checks all regular members/CRC/source SHA and
44 executable/287 regular source file modes, then invokes only that
archive's extracted canonical executable build.sh. Each output, HOME
and TMPDIR is independently new. Minimal environment, previously verified
official local Rust1.97.0 and NDK r27c API29 (clang18.0.3) toolchains,
host bash/python/standard utilities. No Cargo/network fetch or prior
object reuse. Local locked toolchain installation is a necessary
assumption (validated in the prior actual toolchain/native proof);
this is not an OS-network-sandbox guarantee. Both builds should
independently produce the exact shipped ARM64 preview DSO, then
verify extracted source bytes/modes remained exact after generation,
exact126 JNI/4×16KiB PT_LOAD/nonexec stack/no textrel/search path/six
actual dependencies, compare all six fresh static archives and typed
rlib between independently built outputs, and compare the six archives
against the earlier approved canonical separate build.

Run on fresh external scratch:
```sh
python3 -B rebuild.py --core-a EXACT_FINAL_CORE_A --core-b EXACT_FINAL_CORE_B \
  --out FRESH_PRIVATE_SCRATCH --rustc VERIFIED_RUSTC --ndk VERIFIED_NDK
```

## Actual completed extra post-pack proof

Both actual independently extracted Core A/B builds **exit0**. Each
rebuilt preview DSO exactly 1,873,544 B, SHA256
`8e4e11444b8a1b17f066fde05bd337aa735af46a7796422bba1ace50f5ef3643`,
byte-identical A/B and the actual DSO archived in each final Core.
All six independently compiled static archives exactly match the
previous reviewed canonical separate source build; all seven newly
compiled archive outputs (including typed_core_safe.rlib) A/B identical.
Both post-generation extracted source file sets exactly331, all byte
hashes and 44 executable/287 regular modes unchanged. Both original
final Core ZIP bytes unchanged; no modifications to approved artifacts.

The independent `verify_postpack.py` oracle then rechecks actual extracted
source against each original archived source entry, every actual output
byte/hash, six previous static archive pins, all seven A/B archive hashes,
actual ELF64 AArch64 DYN, 126 exact JNI symbols, four 16KiB PT_LOADs,
no writable-executable LOAD, GNU_STACK RW nonexec, no TEXTREL/RPATH/
RUNPATH, and exact six dynamic dependencies (GLESv3/EGL/log/dl/m/c).
Actual independent verification also passes:

```sh
python3 -B verify_postpack.py --core-a EXACT_FINAL_CORE_A --core-b EXACT_FINAL_CORE_B   --proof-dir ACTUAL_REBUILD_SCRATCH --ndk VERIFIED_NDK
```

Proof aggregates in `results/postpack-rebuild.json` and
`results/independent-verification.json` contain only actual hashes,
exit status, version/ELF metadata and the observed compiler-build wall
time through parent wait (not throughput, CPU or runtime benchmark).
Build runtime roughly 231 seconds observed each in concurrent x86_64
cloud; no phone performance inference. This extra proof happened after
the independently approved prior native A/B and final Core assembly/
re-extraction proof; it is not a prerequisite re-labeled as an earlier
test. No signing, private key access, install, publication, game FPS,
memory, heat or power claim.
