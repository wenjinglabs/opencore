#!/usr/bin/env python3
"""Create a source-pinned private Core ZIP from verified local ARM64 artifacts."""
import argparse
import hashlib
import json
import pathlib
import os
import tempfile
import re
import subprocess
import zipfile

PREF="native-evaluation/"
# Only direct library source, audited source dependencies and selected
# original sample data. Never recurse over project/private inputs.
ROOTS=("voxel-opt/native/", "typed-core-api/", "section-world/", "section-view/",
       "typed-section-mesh/", "typed-section-preview/", "state-registry-v2/",
       "native-mod-manifest/", "native-world-slots/", "unified-slot-game/", "typed-mesh-fast/",
       "water-grid-reference/", "section-residency/", "comparator-reference/",
       "mixed-comparator-reference/", "native-mod-crafting/",
       "native-inventory-world-pair/", "native-finite-game/")
SUFFIXES={".rs",".c",".h",".sh",".py",".md",".toml",".lock",".map",".nmod"}
EXACT={"mc-headless/rust-adapter/state_registry.rs","voxel-opt/native/LICENSE-OpenCore-Apache-2.0",
       "finite-mesh-study/candidate.rs",
       # Production streaming preview exact native closure; no experimental
       # harnesses, logs, binaries or unrelated source directories.
       "streaming-android-preview/native/lib.rs", "streaming-android-preview/native/jni.c",
       "signed-section-game/controller.rs", "signed-section-game/section_play.rs",
       "section-payload-owner/owner.rs", "section-payload-owner/lookup_tests.rs",
       "cold-section-codec/codec.rs", "cold-section-codec/crc.rs",
       "streaming-playable-host/mesh.rs", "streaming-playable-host/renderer.rs",
       "streaming-playable-host/gl_common.rs",
       # Exact original editable durable JNI source/build closure only.
       "streaming-editable-android/native/lib.rs",
       "streaming-editable-android/native/jni.c",
       "streaming-editable-android/native/android.rs",
       "streaming-editable-android/native/generate.py",
       "streaming-editable-android/native/modules.rs",
       "streaming-editable-android/native/section_play.rs",
       "streaming-editable-android/native/durable.rs",
       "streaming-edit-durable/modules.rs",
       "streaming-edit-durable/section_play.rs",
       "streaming-edit-durable/durable.rs",
       "streaming-edit-durable/recovery.rs",
       "streaming-edit-bridge/controller.rs",
       "streaming-edit-bridge/generator.rs",
       "streaming-edit-bridge/generator_exact.rs",
       "streaming-world-delta/delta.rs",
       "streaming-world-delta/prepared.rs",
       "streaming-world-delta-store/src/store.rs",
       "streaming-world-delta-filesdir/src/lib.rs",
       # Exact original 3D generation + explicit default-surface JNI closure only.
       "section-residency-3d/window.rs",
       "section-payload-owner-3d/prepare.py",
       "section-payload-owner-3d/extension.rs",
       "section-payload-owner-3d/tests.rs",
       "section-stream-budget-3d/prepare.py",
       "section-stream-budget-3d/budget.rs",
       "section-stream-budget-3d/tests.rs",
       "section-controller-3d/adapter.rs",
       "section-window-pose-3d/prepare.py",
       "section-window-pose-3d/pose_gate.rs",
       "section-window-pose-3d/session.rs",
       "section-window-pose-3d/verify.rs",
       "section-mesh-3d/prepare.py",
       "section-mesh-3d/mesh3.rs",
       "section-mesh-3d/diagnostic.rs",
       "section-mesh-3d/verify-gles.rs",
       "section-mesh-3d/fixtures.rs",
       "section-mesh-3d/reference.rs",
       "section-mesh-3d/modules.rs",
       "section-mesh-3d-compact/prepare.py",
       "section-mesh-3d-compact/compact.rs",
       "section-mesh-3d-compact/packed_gl.rs",
       "section-mesh-3d-compact/verify-compact-gles.rs",
       "section-mesh-3d-cache/prepare.py",
       "section-mesh-3d-cache/cache.rs",
       "section-controller-mesh-3d/min-anchor.rs",
       "section-scene-transition-3d/prepare.py",
       "section-scene-transition-3d/scene_budget.rs",
       "section-scene-transition-3d/scene_view.rs",
       "section-scene-transition-3d/check.rs",
       "original-scene-service-3d/prepare.py",
       "original-scene-service-3d/original.rs",
       "original-scene-service-3d/presenter.rs",
       "original-scene-service-3d/service.rs",
       "original-scene-service-3d/check.rs",
       "original-scene-service-3d/probe.rs",
       "original-scene-front-blit/prepare.py",
       "original-scene-front-blit/transfer.rs",
       "original-scene-front-blit/service-transfer.rs",
       "original-scene-jni-3d/native/bridge.rs",
       "original-scene-jni-3d/native/lib.rs",
       "original-scene-jni-3d/native/jni.c",
       "original-scene-jni-3d/native/host_oracle.rs",
       "original-scene-egl-present/prepare.py",
       "original-scene-egl-present/default-present.rs",
       "original-scene-egl-present/service-present.rs",
       "original-scene-present-jni-3d/prepare.py",
       "original-scene-present-jni-3d/native/default_bridge.rs",
       "original-scene-present-jni-3d/native/default_jni.c",
       # Exact SWD2 source-only generator pin closure (no binaries/worlds).
       "multi-y-editable-jni/prepare.py",
       "streaming-world-delta-store/src/store_tests.rs",
       "multi-y-durable-edit/results/SHA256SUMS",
       "multi-y-editable-jni/native/abi.rs",
       "multi-y-editable-jni/native/bridge.rs",
       "multi-y-editable-jni/native/edit-surface.rs",
       "multi-y-editable-jni/native/jni.c",
       "multi-y-editable-jni/native/lib.rs",
       "multi-y-durable-edit/README.md",
       "multi-y-durable-edit/arm.rs",
       "multi-y-durable-edit/durable.rs",
       "multi-y-durable-edit/editable_scene.rs",
       "multi-y-durable-edit/editor.rs",
       "multi-y-durable-edit/generator.rs",
       "multi-y-durable-edit/independent.rs",
       "multi-y-durable-edit/main.rs",
       "multi-y-durable-edit/prepare.py",
       "multi-y-durable-edit/results/generated.sha256",
       "multi-y-durable-edit/results/pinned-sources.sha256",
       "multi-y-durable-edit/results/proof.txt",
       "multi-y-durable-edit/run-arm.sh",
       "multi-y-durable-edit/run-independent.sh",
       "multi-y-durable-edit/run.sh",
       "multi-y-durable-edit/store-resync.rs",
       "multi-y-durable-edit/verify.rs"}
# Standalone C .so was built from these exact library sources; the previous
# audited bundle is used to confirm they are byte-identical before reuse.
TYPED_ROOTS=("typed-core-api/","section-world/","typed-section-mesh/")
TYPED_EXACT={"mc-headless/rust-adapter/state_registry.rs"}
LICENSES=("Rust-LICENSE-APACHE","Rust-LICENSE-MIT","Rust-COPYRIGHT-library.html")
NATIVE="lib/arm64-v8a/libvoxelpreview.so"
TYPED="lib/arm64-v8a/libtyped_core.so"


def require(value, message):
    if not value:
        raise ValueError(message)

def digest(data):
    return hashlib.sha256(data).hexdigest()

def git(repo,*args):
    return subprocess.check_output(["git","-C",str(repo),*args],timeout=30)

def source_paths(repo,commit):
    require(re.fullmatch(r"[0-9a-f]{40}",commit),"full source commit required")
    records=git(repo,"ls-tree","-r","-z",commit,"--","native-evaluation").split(b"\0")
    result={}
    for record in records:
        if not record:continue
        entry,path=record.split(b"\t",1)
        mode,kind,_=entry.split()
        path=path.decode("utf-8")
        require(path.startswith(PREF),"tree path")
        rel=path[len(PREF):]
        allowed=(rel in EXACT or (rel.startswith(ROOTS) and
                 pathlib.PurePosixPath(rel).suffix in SUFFIXES))
        if not allowed:continue
        # Reject symlinks, binaries and traversal. A .nmod is the one
        # explicitly approved original sample only.
        require(mode in (b"100644",b"100755") and kind==b"blob","source entry type")
        require(all(x not in ("",".","..") for x in rel.split("/")),"source path traversal")
        if rel.endswith(".nmod"):
            require(rel=="native-mod-manifest/samples/native-demo.nmod","unapproved sample")
        data=git(repo,"show",commit+":"+path)
        require(len(data)<=1024*1024 and b"\0" not in data,"source not bounded text")
        require(data.decode("utf-8") is not None,"source text encoding")
        result[path]=(data,mode==b"100755")
    require(len(result)>=30 and sum(len(v[0]) for v in result.values())<=16*1024*1024,"source limits")
    return result

def zipwrite(z,name,data,executable=False):
    # Fixed times prevent file mtimes or local user data leaking into archive.
    i=zipfile.ZipInfo(name,date_time=(1980,1,1,0,0,0))
    i.compress_type=zipfile.ZIP_DEFLATED
    i.create_system=3;i.external_attr=(0o100755 if executable else 0o100644)<<16
    z.writestr(i,data)

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ["repo","apk","native","audit","previous-core","out"]:
        p.add_argument("--"+name,type=pathlib.Path,required=True)
    for name in ["source-commit","remote-commit","tree","previous-core-sha256"]:
        p.add_argument("--"+name,required=True)
    a=p.parse_args()
    require(re.fullmatch(r"[0-9a-f]{40}",a.remote_commit) and re.fullmatch(r"[0-9a-f]{40}",a.tree),"verified remote commit/tree format")
    require(git(a.repo,"rev-parse",a.source_commit+"^{tree}").decode().strip()==a.tree,
            "local source tree mismatch")
    require(a.apk.stat().st_size<=16*1024*1024 and a.native.stat().st_size<=8*1024*1024 and
            a.previous_core.stat().st_size<=32*1024*1024 and a.audit.stat().st_size<=65536,"input cap")
    report=json.loads(a.audit.read_text())
    apk=a.apk.read_bytes();native=a.native.read_bytes()
    require(report.get("status")=="ok" and report.get("apk_sha256")==digest(apk) and
            report.get("native_sha256")==digest(native) and report.get("physical_install_tested") is False,
            "release audit mismatch")
    version=report.get("version")
    require(isinstance(version,str) and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+",version),"version")
    with zipfile.ZipFile(a.apk) as z:
        require(z.read(NATIVE)==native,"preview library not from exact APK")
    sources=source_paths(a.repo,a.source_commit)
    require(re.fullmatch(r"[0-9a-f]{64}",a.previous_core_sha256) and
            digest(a.previous_core.read_bytes())==a.previous_core_sha256,"previous core pin mismatch")
    with zipfile.ZipFile(a.previous_core) as prev:
        infos=prev.infolist()
        require(len(infos)<=512 and sum(i.file_size for i in infos)<=32*1024*1024 and
                len(prev.namelist())==len(set(prev.namelist())) and prev.testzip() is None,"previous core invalid")
        m=json.loads(prev.read("manifest.json"));typed=prev.read(TYPED)
        require(m.get("typed_core_lib_sha256")==digest(typed) and
                re.fullmatch(r"[0-9a-f]{40}",m.get("typed_core_remote_commit","")),"typed library provenance")
        def typed_dependency(path):
            if not path.startswith(PREF):return False
            rel=path[len(PREF):]
            return ((rel.startswith(TYPED_ROOTS) and pathlib.PurePosixPath(rel).suffix in
                     {".rs",".c",".h",".toml",".lock",".sh"}) or rel in TYPED_EXACT)
        current_deps={path for path in sources if typed_dependency(path)}
        previous_deps={path[7:] for path in prev.namelist() if path.startswith("source/") and typed_dependency(path[7:])}
        require(current_deps==previous_deps and bool(current_deps),
                "standalone typed-control dependency set changed; rebuild required")
        for path in current_deps:
            require(prev.read("source/"+path)==sources[path][0],"standalone typed-control source changed; rebuild required")
        licenses={n:prev.read("licenses/"+n) for n in LICENSES}
    manifest={"version":version,"abi":"arm64-v8a","android_min_api":29,
      "apk_sha256":digest(apk),"preview_lib_sha256":digest(native),"typed_core_lib_sha256":digest(typed),
      "source_remote_commit":a.remote_commit,"source_tree":a.tree,"typed_core_remote_commit":m["typed_core_remote_commit"],
      "repository":"https://github.com/wenjinglabs/opencore/tree/feature/rust-native-evaluation",
      "physical_install_tested":False,
      "scope":"Single original Rust game engine; preview JNI plus separate reusable typed control ABI; other isolated source experiments not APK-integrated unless explicitly documented; no full Minecraft/Java modpack or on-device performance claim."}
    a.out.parent.mkdir(parents=True,exist_ok=True)
    require(a.out.name=="OpenCoreNativeCore-"+version+"-arm64.zip","output name version")
    require(not a.out.exists(),"refusing to overwrite existing artifact")
    fd,temp_name=tempfile.mkstemp(prefix=a.out.name+".",suffix=".tmp",dir=a.out.parent)
    os.close(fd);tmp=pathlib.Path(temp_name)
    try:
        with zipfile.ZipFile(tmp,"w") as z:
            zipwrite(z,"README.txt",("OpenCore native core "+version+"; Android ARM64 API29+.\n"
                     "Preview JNI library and separate typed-control C ABI from the same project, not a second gameplay engine.\n"
                     "Source-pinned dependencies and original synthetic sample only. Additional source experiments not necessarily shipped as gameplay.\n"
                     "No Minecraft binaries/assets/worlds, private data, signing keys. See manifest.json for exact hashes and commits.\n"
                     "No physical Android performance or installation test.\n").encode())
            zipwrite(z,"manifest.json",(json.dumps(manifest,indent=2,sort_keys=True)+"\n").encode())
            zipwrite(z,NATIVE,native);zipwrite(z,TYPED,typed)
            for path,(data,executable) in sorted(sources.items()):
                zipwrite(z,"source/"+path,data,executable)
            zipwrite(z,"include/typed_core.h",sources[PREF+"typed-core-api/typed_core.h"][0])
            for n,data in licenses.items():zipwrite(z,"licenses/"+n,data)
        with zipfile.ZipFile(tmp) as z:
            require(z.testzip() is None and len(z.namelist())==len(set(z.namelist())),"bundle CRC or duplicate entries")
            require(digest(z.read(NATIVE))==manifest["preview_lib_sha256"] and
                    digest(z.read(TYPED))==manifest["typed_core_lib_sha256"],"bundle library hash mismatch")
        # Destination was checked absent; never replace another artifact.
        os.link(tmp,a.out)
        tmp.unlink()
    finally:
        if tmp.exists():tmp.unlink()
    print(json.dumps({"path":str(a.out),"size":a.out.stat().st_size,"sha256":digest(a.out.read_bytes()),
                      "source_count":len(sources),"manifest":manifest},sort_keys=True))

if __name__=="__main__":main()
