#!/usr/bin/env python3
"""Closed exact .24 native source + frozen F256 source, scratch only.
Separate-control and D224/F256 common52 variants preserve all four
legacy/stream/SWD1/RO3D archives and old100 JNI.
"""
from pathlib import Path
import hashlib,json,re,shutil,sys
h=Path(__file__).resolve().parent;repo=h.parents[2];repo_ne=repo/"native-evaluation"
if len(sys.argv)!=4 or sys.argv[3] not in ("common","separate"):raise SystemExit("usage: prepare.py OLD_024_CORE_SOURCE OUT common|separate")
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();mode=sys.argv[3]
if out.is_relative_to(repo) or out==base or out.is_relative_to(base):raise SystemExit("explicit external scratch output")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def pin(p,d):
    if sha(p)!=d:raise SystemExit("source pin mismatch "+str(p))
def parse(manifest):
    rows={}
    for line in manifest.read_text().splitlines():
        d,name=line.split(maxsplit=1);p=Path(name)
        if p.is_absolute() or ".." in p.parts or str(p) in rows:raise SystemExit("unsafe/duplicate manifest leaf")
        rows[str(p)]=d
    return rows
def once(s,a,b):
    if s.count(a)!=1:raise SystemExit("exact builder anchor mismatch "+a[:80])
    return s.replace(a,b,1)
manifest=h/"results/old-native-272.sha256"
pin(manifest,"4e1f900db7da9288d8c85f6126b6aae4989a0b907776a5032751fa38de539ddd")
old=parse(manifest)
assert len(old)==272
files={str(p.relative_to(base)) for p in (base/"native-evaluation").rglob("*") if p.is_file()}
if files!=set(old):raise SystemExit("exact closed .24 native source file set mismatch")
for n,d in old.items():
    pin(base/n,d);dst=out/n;dst.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(base/n,dst)
added={}
for dirname,msha in {
 "multi-y-editable-jni":"4ab248598e5852864254bb84f2e2cbaa7c6510f5a2951504bfbd437b88f6df75",
 "multi-y-finite-pack":"e55919cf6ba5cffdbc5bf221b4282d0dea6f9376969d46250969a7f3e5400a82",
 "multi-y-finite-durable":"2c837670b963b18b1a0bcd59073342013c884e80ea0c33426c2d9c05786756ac",
 "multi-y-finite-jni":"eee3fabb35cefb422f4e5244edc6ff2af5eb0a7fae4377762202cdd3f31e456f",
}.items():
    droot=repo_ne/dirname;m=droot/"results/SHA256SUMS";pin(m,msha);rows=parse(m);rows["results/SHA256SUMS"]=msha
    for local,d in rows.items():
        p=droot/local;pin(p,d);n="native-evaluation/"+dirname+"/"+local
        if n in old:
            if old[n]!=d:raise SystemExit("old source / frozen manifest mismatch "+n)
            continue
        if n in added:raise SystemExit("unexpected duplicate source leaf")
        dst=out/n;dst.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(p,dst);added[n]=d
native=out/"native-evaluation/voxel-opt/native";builder=native/"build.sh";exports=native/"exports.map"
pin(builder,"bbbcc868f0ab718045da7a71306cf8d5883f9b1c85ca82fc9118ff63982666e1")
pin(exports,"6e4bd255f8f7cc42c2e6d7759c5226d85cac4035d0c9f485ae24d11dd60cbbb7")
# Export order exact old100, new26 exact names from the reviewed D224 C
# declarations with the sole Select→Craft substitution in F256 ABI.
oldmap=exports.read_text();oldnames=re.findall(r"\b(Java_\w+);",oldmap)
if len(oldnames)!=100 or len(set(oldnames))!=100:raise SystemExit("old100")
c=(out/"native-evaluation/multi-y-editable-jni/native/jni.c").read_text()
names=re.findall(r"\bJ\((nativeEditable3D\w+)\)",c)
if len(names)!=26 or len(set(names))!=26 or names.count("nativeEditable3DSelect")!=1:raise SystemExit("old26")
finitenames=["Java_io_opencore_voxelpreview_FiniteScene3DPreview_"+("nativeFinite3DCraft" if n=="nativeEditable3DSelect" else n.replace("nativeEditable3D","nativeFinite3D")) for n in names]
assert len(set(finitenames))==26 and not set(finitenames)&set(oldnames)
exports.write_text(once(oldmap," local: *;",''.join("  "+n+";\n" for n in finitenames)+" local: *;"))
s=builder.read_text()
a=s.index("# Exact reviewed editable multi-Y SWD2 build closure")
b=s.index('llvm="$NDK/toolchains',a)
if mode=="common":
    block='''# Exact frozen F256/D224 common52 source (same reviewed controller and
# renderer modules, distinct immutable route states). RO3D and all prior
# non-editable/legacy archives remain separate byte for byte.
edit3="$root/../../multi-y-editable-jni"
finite="$root/../../multi-y-finite-jni"
finite_common="$scene_tmp/finite-common"
python3 "$finite/prepare-shared.py" "$finite_common"
finite_gen="$finite_common/finite"
common_gen="$finite_common/shared"
"$RUSTC" "${remap[@]}" "--remap-path-prefix=$common_gen=/OpenCoreFiniteShared" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name editable_finite_scene3d --crate-type staticlib "$common_gen/lib.rs" -o "$out/libeditable_finite_scene3d.a"
'''
    s=s[:a]+block+s[b:]
    s=once(s,'"$out/libscene3_preview.a" "$out/libeditable_scene3d.a"','"$out/libscene3_preview.a" "$out/libeditable_finite_scene3d.a"')
else:
    block='''# Exact additive F256 standalone archive, control retains all old100 archives.
finite="$root/../../multi-y-finite-jni"
finite_root="$scene_tmp/finite";mkdir "$finite_root"
finite_gen="$finite_root/generated"
python3 "$finite/prepare.py" "$finite_gen"
"$RUSTC" "${remap[@]}" "--remap-path-prefix=$finite_gen=/OpenCoreFinite3" --edition=2024 -Copt-level=3 -Ccodegen-units=1 -Cpanic=unwind -Cdebuginfo=0 -Coverflow-checks=yes -Awarnings --target aarch64-linux-android --crate-name finite_scene3d --crate-type staticlib "$finite_gen/lib.rs" -o "$out/libfinite_scene3d.a"
'''
    s=s[:b]+block+s[b:]
    s=once(s,'"$out/libscene3_preview.a" "$out/libeditable_scene3d.a"','"$out/libscene3_preview.a" "$out/libeditable_scene3d.a" "$out/libfinite_scene3d.a"')
s=once(s,'"$edit3/native/jni.c" "$out/libvoxelpreview.a"','"$edit3/native/jni.c" "-ffile-prefix-map=$finite_gen=/OpenCoreFinite3" "$finite_gen/jni.c" "$out/libvoxelpreview.a"')
builder.write_text(s);builder.chmod(0o755)
after={str(p.relative_to(out)):sha(p) for p in (out/"native-evaluation").rglob("*") if p.is_file()}
if set(after)!=set(old)|set(added):raise SystemExit("unexpected source set")
changed={n for n,d in old.items() if after[n]!=d}
assert changed=={"native-evaluation/voxel-opt/native/build.sh","native-evaluation/voxel-opt/native/exports.map"}
assert all(after[n]==d for n,d in added.items())
# Preserve exact archived old mode bits plus newly added tracked source modes.
# Mode audit is separate from byte closure; no active/old extraction changes.
mode_manifest=h/"results/source-331.modes"
pin(mode_manifest,"bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8")
modes={}
for line in mode_manifest.read_text().splitlines():
    perm,name=line.split(maxsplit=1)
    if perm not in ("644","755") or name in modes:raise SystemExit("invalid mode manifest")
    modes[name]=int(perm,8)
if set(modes)!=set(after):raise SystemExit("mode closure mismatch")
for name,perm in modes.items():
    (out/name).chmod(perm)
    if ((out/name).stat().st_mode&0o777)!=perm:raise SystemExit("source mode mismatch")
(out/"source-modes.tsv").write_bytes(mode_manifest.read_bytes())
(out/"source-closure.sha256").write_text(''.join(f"{after[n]}  {n}\n" for n in sorted(after)))
(out/"exports126.txt").write_text('\n'.join(sorted(oldnames+finitenames))+'\n')
(out/"lineage.json").write_text(json.dumps({"mode":mode,"old":len(old),"added":len(added),"total":len(after),"changed":sorted(changed),"old_JNI":100,"added_F256":26,"total_JNI":126},indent=2)+'\n')
print(f"PASS exact .24 {len(old)} native leaves + {len(added)} frozen F256 leaves, {len(changed)} staged builder/export changes, exact 126 JNI names ({mode})")
