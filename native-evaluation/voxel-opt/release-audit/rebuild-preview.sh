#!/usr/bin/env bash
# Reproduce the native preview library from an exact Core ZIP, not the APK signing.
set -euo pipefail
: "${RUSTC:?verified Rust 1.97.0}" "${NDK:?verified NDK r27c}" "${CORE_ZIP:?existing verified Core ZIP}" "${CORE_SHA256:?exact Core ZIP digest}" "${OUT:?new empty output directory}"
[[ "$CORE_SHA256" =~ ^[0-9a-fA-F]{64}$ ]]
[[ -f "$CORE_ZIP" ]]
echo "$CORE_SHA256  $CORE_ZIP" | sha256sum -c
mkdir -p "$OUT"; OUT="$(realpath "$OUT")"
[[ -z "$(find "$OUT" -mindepth 1 -maxdepth 1 -print -quit)" ]]
python3 - "$CORE_ZIP" "$OUT" <<'PY'
import pathlib,sys,zipfile,stat
src,dst=map(pathlib.Path,sys.argv[1:])
with zipfile.ZipFile(src) as z:
    infos=z.infolist()
    assert len(infos)<=512 and len(z.namelist())==len(set(z.namelist()))
    assert sum(i.file_size for i in infos)<=32*1024*1024
    assert z.testzip() is None
    for tag in ["A","B"]:
        for i in infos:
            name=pathlib.PurePosixPath(i.filename)
            assert not name.is_absolute() and all(x not in (".","..") for x in name.parts)
            assert stat.S_ISREG(i.external_attr>>16)
            if i.filename.startswith("source/"):
                d=dst/tag/name; d.parent.mkdir(parents=True,exist_ok=True)
                d.write_bytes(z.read(i))
PY
for tag in A B; do
    bash "$OUT/$tag/source/native-evaluation/voxel-opt/native/build.sh" "$OUT/$tag-out"
done
cmp "$OUT/A-out/libvoxelpreview.so" "$OUT/B-out/libvoxelpreview.so"
sha256sum "$OUT"/{A,B}-out/libvoxelpreview.so
# For an older pre-remap archive the equality test may fail. Never claim
# verified bit-identical delivery without comparing the packaged bytes.
python3 - "$CORE_ZIP" "$OUT/A-out/libvoxelpreview.so" <<'PY'
import hashlib,pathlib,sys,zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    expected=hashlib.sha256(z.read("lib/arm64-v8a/libvoxelpreview.so")).hexdigest()
actual=hashlib.sha256(pathlib.Path(sys.argv[2]).read_bytes()).hexdigest()
if actual!=expected:raise SystemExit("Canonical rebuilds equal, but shipped binary differs from rebuilt SHA")
print("PASS both independent rebuilds equal shipped preview native bytes")
PY
