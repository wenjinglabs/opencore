# Independent exact signed 0.21 artifact verification

The read-only audit verifies the specific independently built and signed
0.21 files and the trusted preceding 0.20 release. The included sanitized
[aggregate result](results/audit.json) is from actual candidate artifacts,
not synthetic timing. It independently parses APK binary AXML, DEX and
ARM64 ELF, checks exact signature with trusted official Android Build
Tools, ZIP data alignment, Core source Git blob bytes and previous typed
ABI, and compares two separately extracted and rebuilt source directories
with the shipped native bytes. It does not sign, compile, install, upload,
or read signing keys. Five binary parser regression groups, including
malformed AXML/DEX/ELF/ZIP, passed. None requires a physical phone.

Supply the exact previous and signed current APK/Core pairs, trusted
Android SDK build tools, a checkout with the verified candidate commit,
and two actual canonical rebuild results produced by
`voxel-opt/release-audit/rebuild-preview.sh`. The separate bare Git
repository for remote evidence must have fetched the exact public source
commit read-only (no main/production ref modification); the script
independently checks the actual FETCH_HEAD commit object and tree. It
does not fetch anything itself or accept a caller-created JSON assertion
instead. The prior release pins, new native and expected source commit
are fixed by the exact release audit.

```sh
python -B audit.py --repo /path/to/opencore \
  --apk /private/current.apk --core /private/current-core.zip \
  --old-apk /private/previous.apk --old-core /private/previous-core.zip \
  --tools /path/to/trusted/android-build-tools \
  --remote-repo /private/separate-readonly-remote.git \
  --rebuild-dir /private/canonical-rebuild-results \
  --source-commit 9b4612696167e3691a7fe35c4ec9af4711d2cace \
  --remote-commit 13a0ebe8752ac1a6a88a1583b6fc0079ef52fd87 \
  --tree 40ef0fbb5456587450ea4ac1326a4086f99fc46f
```

The audit result distinguishes exact package/source and reproducible
native byte validation from phone installation, actual display,
frame pacing, FPS, battery and physical memory. Those remain untested.
