#!/usr/bin/env python3
"""Root-authorized private candidate integration recipe. Compose with root's
separate exact native/version patch. Does not edit production, version,
existing save/native code, sign or package."""
import hashlib,json,shutil,subprocess,sys,xml.etree.ElementTree as E
from pathlib import Path
here=Path(__file__).resolve().parent
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve()
if out.is_relative_to(here.parent.parent) or out==base or out.is_relative_to(base):raise SystemExit("external scratch required")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch required")
subprocess.run([sys.executable,str(here/"prepare.py"),str(base),str(out/"source")],check=True)
target=out/"android";shutil.copytree(out/"source/android",target)
launcher=target/"src/io/opencore/voxelpreview/LauncherActivity.java";manifest=target/"AndroidManifest.xml"
if hashlib.sha256(launcher.read_bytes()).hexdigest()!="8842500a616917d19fc7827ac97595395454f57864078bcae4943f0c2f34fba3":raise SystemExit("launcher baseline pin")
if hashlib.sha256(manifest.read_bytes()).hexdigest()!="03e7fdf8fa2d256ed6eb7ebcfc2c455fbeca8ce0e6feb3902fc5103497128de2":raise SystemExit("manifest baseline pin")
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit("integration anchor mismatch "+a[:40])
 return s.replace(a,b,1)
s=launcher.read_text()
s=once(s,"private Button play,streamingPreview,scene3DPreview,benchmarkStart,benchmarkImport;","private Button play,streamingPreview,scene3DPreview,editable3DPreview,benchmarkStart,benchmarkImport;")
s=once(s,"private boolean resumed,scene3DResumeOffered;","private boolean resumed,scene3DResumeOffered,editable3DResumeOffered;")
s=once(s,'        title("原创区块测试方案（本地数据）",19);','''        title("原创多高度可编辑世界（独立 SWD2）",19);
        label("固定独立的新格式存档，明确选择种子、有符号 X/Y/Z 中心和局部出生坐标，只在空存储创建。七种原创方块；须有当前 EGL 接受收据才可移除/放置。离开 EGL 后手动保存、对账或明确处置未存编辑，不自动保存、回退、迁移或删除旧世界。返回可继续本进程保留的会话。不是 Minecraft/模组导入。",14);
        editable3DPreview=button("打开多高度编辑世界（选择参数）");
        editable3DPreview.setOnClickListener(v->launchEditable3D());refreshEditable3D();
        title("原创区块测试方案（本地数据）",19);''')
s=once(s,"OriginalScene3DManualActivity.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();refreshScene3D();refreshBenchmark();refreshEditable();","OriginalScene3DManualActivity.cancelUnclaimed();EditableScene3DManualActivity.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();refreshScene3D();refreshBenchmark();refreshEditable();refreshEditable3D();")
s=once(s,"super.onWindowFocusChanged(focus);if(feedbackPanel!=null)feedbackPanel.foreground(resumed&&focus&&!isFinishing()&&!isDestroyed());","super.onWindowFocusChanged(focus);if(feedbackPanel!=null)feedbackPanel.foreground(resumed&&focus&&!isFinishing()&&!isDestroyed());if(resumed&&focus)refreshEditable3D();")
s=once(s,"    private void renderSlots(){\n        refreshBenchmark();refreshEditable();refreshScene3D();",'''    private void launchEditable3D(){
        if(!liveLauncher()||!hasWindowFocus())return;
        boolean resume=editable3DResumeOffered,retained=EditableScene3DManualActivity.hasLease();
        if(resume!=retained||(resume&&!EditableScene3DManualActivity.canResume())||(!resume&&StreamingPreviewLaunch.GATE.busy())){
            refreshEditable3D();toast("多高度编辑会话状态已变化，或已有另一原生所有者；请重新选择。");return;
        }
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();
        boolean started=resume?EditableScene3DManualActivity.resume(this):EditableScene3DManualActivity.open(this);
        if(!started){slotGate.launchFailed(token);renderSlots();toast("无法连接所选多高度会话；不会开启另一个世界。");}
    }
    private void refreshEditable3D(){
        if(editable3DPreview==null)return;
        boolean retained=EditableScene3DManualActivity.hasLease();
        boolean resumable=retained&&EditableScene3DManualActivity.canResume();
        editable3DResumeOffered=resumable;
        editable3DPreview.setText(resumable?"继续保留的多高度编辑会话（未自动保存）":retained?"多高度编辑会话未完成退场":"打开多高度编辑世界（选择参数）");
        editable3DPreview.setEnabled(slotGate.canOpenPreview()&&(resumable||!retained&&!StreamingPreviewLaunch.GATE.busy()));
    }
    private void renderSlots(){
        refreshBenchmark();refreshEditable();refreshScene3D();refreshEditable3D();''')
launcher.write_text(s)
m=manifest.read_text()
m=once(m,'        <activity android:name=".OriginalScene3DManualActivity" android:exported="false" android:launchMode="singleTop"/>','''        <activity android:name=".OriginalScene3DManualActivity" android:exported="false" android:launchMode="singleTop"/>
        <activity android:name=".EditableScene3DManualActivity" android:exported="false" android:launchMode="singleTop"
            android:configChanges="orientation|screenSize|keyboardHidden"/>''')
manifest.write_text(m)
x=E.parse(manifest).getroot();ns="{http://schemas.android.com/apk/res/android}"
prior=E.parse(base/"AndroidManifest.xml").getroot()
assert x.attrib==prior.attrib and not x.findall("uses-permission")
assert len(x.findall("application/activity"))==8
a=[v for v in x.findall("application/activity") if v.get(ns+"name")==".EditableScene3DManualActivity"][0]
assert a.attrib=={ns+"name":".EditableScene3DManualActivity",ns+"exported":"false",ns+"launchMode":"singleTop",ns+"configChanges":"orientation|screenSize|keyboardHidden"} and len(a)==0
proof=json.loads((out/"source/source-gate.json").read_text())
proof.update({"unchanged_manifest":False,"unchanged_launcher":False,"unchanged_version":True,"manifest_activity":".EditableScene3DManualActivity","manifest_sha256":hashlib.sha256(manifest.read_bytes()).hexdigest(),"launcher_sha256":hashlib.sha256(launcher.read_bytes()).hexdigest()})
proof["replaced"].append("LauncherActivity.java")
proof["sha256"]["LauncherActivity.java"]=proof["launcher_sha256"]
(out/"integration-gate.json").write_text(json.dumps(proof,indent=2)+"\n")
print("PASS private launcher+manifest integration: exact 12 Java adds + 3 replaces and 1 internal Activity insertion; version unchanged for root separate patch")
