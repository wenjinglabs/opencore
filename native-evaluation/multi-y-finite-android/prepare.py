#!/usr/bin/env python3
"""Exact .24 source-only finite Activity composition in empty outside scratch."""
from pathlib import Path
import hashlib,json,shutil,subprocess,sys
r=Path(__file__).resolve().parent;repo=r.parent.parent
if len(sys.argv)!=3:raise SystemExit("prepare.py <exact .24 android> <empty scratch outside repo/base>")
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();p=Path("src/io/opencore/voxelpreview")
if out.is_relative_to(repo) or out.is_relative_to(base) or base.is_relative_to(out):raise SystemExit("scratch outside repo/base only")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
def digest(f):return hashlib.sha256(f.read_bytes()).hexdigest()
def pin(f,h):
 if digest(f)!=h:raise SystemExit("source pin mismatch "+str(f))
review=r.parent/"release-024-class-allowlist/reviewed-sources.sha256";pin(review,"58aedcd2ff874e17eeb883a766ab1b6d57a6e31dd1bf2249572552625ad73bb7")
entries=dict((n,h)for h,n in (line.split("  ",1)for line in review.read_text().splitlines()))
actual={str(f.relative_to(base/"src")):f for f in (base/"src").rglob("*.java") if f.is_file()}
if len(entries)!=74 or set(actual)!=set(entries):raise SystemExit("unreviewed source set")
for n,h in entries.items():
 if actual[n].is_symlink():raise SystemExit("unexpected Java symlink")
 pin(actual[n],h)
pin(base/"AndroidManifest.xml","6114c0c7247b639a8426bd9bad7163aca010b5ef66519fc0e69c38bc2c66af12")
finite=r.parent/"multi-y-finite-ui";pin(finite/"results/SHA256SUMS","a6a5060f2c90604180bb0385392f0d684dff9bbd48c26b37f4ce7bba9e34838f")
for line in (finite/"results/SHA256SUMS").read_text().splitlines():
 h,n=line.split("  ",1);pin(finite/n,h)
pin(finite/"results/generated.sha256","dc93110a2e94720f72b7c88b844eb3bfad6580b22214b8ee58a7a27cf4de76b6")
gen=out/"generated";subprocess.run([sys.executable,str(finite/"prepare.py"),str(gen)],check=True)
for line in (finite/"results/generated.sha256").read_text().splitlines():
 h,n=line.split("  ",1);pin(gen/n,h)
# New UI deterministic transform from pinned prior manual layout.
ui=out/"ui";subprocess.run([sys.executable,str(r/"make-ui.py"),str(ui)],check=True)
for n in ("FiniteScene3DForm.java","FiniteScene3DManualIntent.java","FiniteScene3DManualActivity.java"):pin(ui/n,digest(r/p/n))
android=out/"android";shutil.copytree(base,android);added={}
names=("FiniteScene3DCpuPort.java","FiniteScene3DEntryHandoff.java","FiniteScene3DExecution.java","FiniteScene3DJniCalls.java","FiniteScene3DManualSession.java","FiniteScene3DOwnerPort.java","FiniteScene3DPreview.java","FiniteScene3DRoute.java")
for folder,ns in ((gen,names),(finite,("FiniteScene3DInfo.java","FiniteScene3DActionProof.java")),(ui,("FiniteScene3DForm.java","FiniteScene3DManualIntent.java","FiniteScene3DManualActivity.java"))):
 for n in ns:
  dest=android/p/n
  if dest.exists():raise SystemExit("unexpected existing finite root")
  if n=="FiniteScene3DPreview.java":
   s=(folder/n).read_text()
   assert s.count('System.loadLibrary("finite3d")')==1 and s.count("static native ")==26
   s=s.replace('System.loadLibrary("finite3d")','System.loadLibrary("voxelpreview")');dest.write_text(s)
  else:shutil.copyfile(folder/n,dest)
  added[str(p/n)]=digest(dest)
# Shared old strict owner bytes must already match baseline. Only enum is new.
pin(base/p/"EglOwnerLoop.java",digest(gen/"EglOwnerLoop.java"))
shutil.copyfile(gen/"StreamingEntryGate.java",android/p/"StreamingEntryGate.java")
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit("launcher expected source occurrence absent "+a[:80])
 return s.replace(a,b)
launch=android/p/"LauncherActivity.java";s=launch.read_text()
s=once(s,"private Button play,streamingPreview,scene3DPreview,editable3DPreview,benchmarkStart,benchmarkImport;","private Button play,streamingPreview,scene3DPreview,editable3DPreview,benchmarkStart,benchmarkImport,finite3DPreview;\n    private boolean finite3DResumeOffered;")
s=once(s,'        title("原创区块测试方案（本地数据）",19);','''        title("原创多高度有限合成演示（独立 NWP2）",19);
        label("固定原创声明配方；独立配对存档，只有确认空存档新建才得到 8 板岩、0 琥珀瓦；明确打开不会补库存。2 板岩合成 1 琥珀瓦，放置扣 1，移除不返还。当前 EGL 提交收据才允许明确合成/编辑，世界与库存成对主动保存。不自动恢复、覆盖或丢弃，不导入 Minecraft 模组。",14);
        finite3DPreview=button("打开多高度有限合成演示（选择参数）");
        finite3DPreview.setOnClickListener(v->launchFinite3D());refreshFinite3D();
        title("原创区块测试方案（本地数据）",19);''')
s=once(s,"EditableScene3DManualActivity.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();","EditableScene3DManualActivity.cancelUnclaimed();FiniteScene3DManualActivity.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();")
s=once(s,"refreshScene3D();refreshBenchmark();refreshEditable();refreshEditable3D();showPendingInspection();","refreshScene3D();refreshBenchmark();refreshEditable();refreshEditable3D();refreshFinite3D();showPendingInspection();")
s=once(s,"if(resumed&&focus)refreshEditable3D();","if(resumed&&focus){refreshEditable3D();refreshFinite3D();}")
s=once(s,"    private void renderSlots(){","""    private void launchFinite3D(){
        if(!liveLauncher()||!hasWindowFocus())return;
        boolean resume=finite3DResumeOffered,retained=FiniteScene3DManualActivity.hasLease();
        if(resume!=retained||(resume&&!FiniteScene3DManualActivity.canResume())||(!resume&&StreamingPreviewLaunch.GATE.busy())){
            refreshFinite3D();toast("有限演示状态已变化，或已有另一原生所有者；请重新选择。");return;
        }
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();boolean started=resume?FiniteScene3DManualActivity.resume(this):FiniteScene3DManualActivity.open(this);
        if(!started){slotGate.launchFailed(token);renderSlots();toast("尚未连接选定有限演示；不会开启第二世界。");}
    }
    private void refreshFinite3D(){
        if(finite3DPreview==null)return;
        boolean retained=FiniteScene3DManualActivity.hasLease(),resumable=retained&&FiniteScene3DManualActivity.canResume();
        finite3DResumeOffered=resumable;
        finite3DPreview.setText(resumable?"继续保留的有限演示（未自动保存）":retained?"有限演示会话尚未退场":"打开多高度有限合成演示（选择参数）");
        finite3DPreview.setEnabled(slotGate.canOpenPreview()&&(resumable||!retained&&!StreamingPreviewLaunch.GATE.busy()));
    }
    private void renderSlots(){""")
s=once(s,"refreshBenchmark();refreshEditable();refreshScene3D();refreshEditable3D();\n        if(play","refreshBenchmark();refreshEditable();refreshScene3D();refreshEditable3D();refreshFinite3D();\n        if(play")
launch.write_text(s)
manifest=android/"AndroidManifest.xml";s=manifest.read_text()
s=once(s,"    </application>\n","        <activity android:name=\"io.opencore.voxelpreview.FiniteScene3DManualActivity\" android:exported=\"false\" android:launchMode=\"singleTop\"\n            android:configChanges=\"orientation|screenSize|keyboardHidden\"/>\n    </application>\n")
manifest.write_text(s)
def files(d):return {str(f.relative_to(d)):digest(f) for f in d.rglob("*")if f.is_file()}
x,y=files(base),files(android);changed={str(p/"LauncherActivity.java"),str(p/"StreamingEntryGate.java"),"AndroidManifest.xml"}
assert set(y)-set(x)==set(added) and not set(x)-set(y) and {k for k in x if x[k]!=y[k]}==changed
(out/"gate.json").write_text(json.dumps({"schema":1,"scope":"restored_finite_manual_source_only","added":added,"replaced":{k:y[k] for k in sorted(changed)},"baseline_manifest_sha256":x["AndroidManifest.xml"]},sort_keys=True,indent=2)+"\n")
print("PASS exact finite source additions 13 Java roots, 2 Java replacements and internal manifest Activity, version24 unchanged")
