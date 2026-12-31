#!/usr/bin/env python3
"""Deterministic isolated F256 adaptation of already reviewed .24 ticker and controls."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
r=Path(__file__).resolve().parent;ne=r.parent;repo=ne.parent
if len(sys.argv)!=3:raise SystemExit("make-ui.py <exact .25 Android> <empty outside scratch>")
base=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve()
if out.is_relative_to(repo) or out.is_relative_to(base) or base.is_relative_to(out):raise SystemExit("outside scratch only")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
src=base/"src/io/opencore/voxelpreview"
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def pin(p,h):
 if p.is_symlink() or sha(p)!=h:raise SystemExit("source mismatch "+str(p))
def one(s,a,b):
 if s.count(a)!=1:raise SystemExit("expected exact source "+a[:95]+" count "+str(s.count(a)))
 return s.replace(a,b)
for f,h in {"FiniteScene3DManualSession.java":"2afcbf6ea1f3005e72fedaacce1d78d34c1b8b8fe9eee32224e92c86e5c0ad79",
 "FiniteScene3DManualActivity.java":"28927f4739131c4a2cea38e6fafa44605910f079c2392dd193d808d054c82976",
 "FiniteScene3DInfo.java":"c1fc4f4d1af9e9720ce9ba210dbe0a4f9763a4008d409bb695d5c7952df7633c",
 "Scene3DTouchInput.java":"4c9f61f1c449bc04f0299931a542d20f9b866606398df18d15160751d344f446",
 "EditableScene3DInteractiveTicker.java":"ea0983b0a64be32701d3d7cd43aeeab721df2a214792ced8e02123289dfa5896"}.items():pin(src/f,h)
prior=ne/"multi-y-editable-interactive/manual-interactive.patch"
pin(prior,"187be1f2b06a92ea0cb81bd4b78516e30912bc44cd886c1a352cbbd6ce750c8e")
patch=prior.read_text().replace("EditableScene3D","FiniteScene3D")
# The F256 route has one named recipe, no generic material selection.
patch=patch.replace("             case EDIT:return canEdit(v);","             case EDIT:case CRAFT:return canEdit(v);")
# Finite also has a detached() proof between detach and cleanNoLease.
# Apply that hunk by its unique exact predicate after the shared patch.
a=patch.index("@@ -129,7 +134,7 @@");b=patch.index("\n@@",a+1)
patch=patch[:a]+patch[b+1:]
patchfile=out/"session.patch";patchfile.write_text(patch)
n="FiniteScene3DManualSession.java";shutil.copyfile(src/n,out/n)
subprocess.run(["patch","--batch","--forward","--fuzz=0","-p0","-i",str(patchfile)],cwd=out,check=True)
patchfile.unlink()
s=(out/n).read_text()
s=one(s,"return visit==null&&pending==null&&port==null&&owner==null","return visit==null&&interactive==null&&pending==null&&port==null&&owner==null")
s=one(s,"明确开始固定 30 Hz 交互；不自动编辑或保存。","明确开始固定 30 Hz 交互；不自动合成、放置、移除、保存或提交转换。")
s=one(s,"交互已停止；可以明确尝试一次当前已提交方块编辑。","交互已停止；当前新收据只允许手动尝试一次合成或编辑。")
# Finite stock authority after a late/zero-frame Stop requires a new
# explicitly dispatched and accepted manual DRAW, not a historical front.
s=one(s,"private boolean manualFrameRequired;","private boolean manualFrameRequired,manualDrawProved;")
s=s.replace("manualFrameRequired=true;","manualFrameRequired=true;manualDrawProved=false;")
s=one(s,"interactive=null;manualFrameRequired=!editReady;","interactive=null;manualFrameRequired=!editReady;manualDrawProved=false;")
s=one(s,"return interactive==null&&currentGl(v)&&pending==null&&route.freshDrawForUi();","return interactive==null&&(!manualFrameRequired||manualDrawProved)&&currentGl(v)&&pending==null&&route.freshDrawForUi();")
s=one(s,"return interactive==null&&canInner(v,kind);","return interactive==null&&(kind!=Kind.PRESENT||!manualFrameRequired||manualDrawProved)&&canInner(v,kind);")
s=one(s,"return c.surface==null?cpuCommand(v,c):glCommand(v,c,null,null);","if(c.kind!=Kind.PRESENT){manualFrameRequired=true;manualDrawProved=false;}\n        return c.surface==null?cpuCommand(v,c):glCommand(v,c,null,null);")
s=one(s,"if(i==null){if(c.kind==Kind.PRESENT&&got.nativeStatus==0&&route.canEdit())manualFrameRequired=false;deliver(v,epoch,got);}",'if(i==null){\n                    if(c.kind==Kind.DRAW)manualDrawProved=got.nativeStatus==0&&route.freshDrawForUi();\n                    else if(c.kind==Kind.PRESENT){\n                        if(got.nativeStatus==0&&route.canEdit()&&(!manualFrameRequired||manualDrawProved))manualFrameRequired=false;\n                        manualDrawProved=false;\n                    }else manualDrawProved=false;\n                    deliver(v,epoch,got);\n                }')
s=one(s,"observer=o;notice=\"等待明确操作；上次原生快照不是当前成功收据。\";return visit=new Visit();","observer=o;manualFrameRequired=true;manualDrawProved=false;notice=\"等待明确操作；上次原生快照不是当前成功收据。\";return visit=new Visit();")
s=one(s,"port=p;lease=exact;owner=null;retireRequested=false;","port=p;lease=exact;owner=null;retireRequested=false;manualFrameRequired=true;manualDrawProved=false;")
# Defense in depth: same-package callers cannot forge quiescent Stop
# from a receipt that predates (or is not current in) this exact run.
# Store reference to already-existing immutable F256 state, no hot-path
# allocation or copy; clear on each authorized dispatch/end/retirement.
s=one(s,"private final Visit visit;private final Object focus,port;private final OwnerToken owner;","private final Visit visit;private final Object focus,port;private final OwnerToken owner;\n        private FiniteScene3DInfo acceptedFrame;")
s=s.replace("interactive=null;manualFrameRequired=true;manualDrawProved=false;","if(interactive!=null)interactive.acceptedFrame=null;\n        interactive=null;manualFrameRequired=true;manualDrawProved=false;")
s=one(s,"boolean editReady=explicitQuiescentStop&&exactInteractive(i)&&pending==null&&route.canEdit();","boolean editReady=explicitQuiescentStop&&exactInteractive(i)&&pending==null&&i.acceptedFrame!=null&&i.acceptedFrame==route.state()&&route.canEdit();\n        i.acceptedFrame=null;")
s=one(s,"if(c.surface==null){route.cancelQueuedMain(c);return false;}\n        return glCommand(i.visit,c,i,done);","if(c.surface==null){route.cancelQueuedMain(c);return false;}\n        i.acceptedFrame=null;return glCommand(i.visit,c,i,done);")
s=one(s,"                    deliver(v,epoch,got);\n                }\n            }else{",'                    deliver(v,epoch,got);\n                }else if(exactInteractive(i)&&c.kind==Kind.PRESENT&&got.nativeStatus==0&&got.state!=null&&got.state==route.state()&&route.canEdit()){\n                    i.acceptedFrame=got.state; // exact actual receipt for this token\n                }\n            }else{')
(out/n).write_text(s)
# One scheduler and one owner transaction chain, adapted from the exact
# approved D224 ticker. The finite parser already compares paired stock and
# attempts; add explicit comments and end-of-run fresh accepted count guard.
n="FiniteScene3DInteractiveTicker.java"
s=(src/"EditableScene3DInteractiveTicker.java").read_text().replace("EditableScene3D","FiniteScene3D")
s=one(s,"No auto edit, save, select, shift, teleport, native owner, or renderer.","No auto craft/edit/save/commit/shift/teleport, native owner, or renderer.")
s=one(s,"manual.endInteractive(r.token,reason==Stop.USER&&!fault&&quiescent);","manual.endInteractive(r.token,reason==Stop.USER&&!fault&&quiescent&&r.accepted>0);")
s=one(s,"Frozen route already validates the full D224 proof.","Frozen route already validates the full F256 pair/world/inventory proof.")
# sameDurable/sameAttempts in F256 include the full inventory and pair
# version, delta version, fixed registry/pack fingerprints and history;
# do not replace them with a scalar world-revision-only assertion.
(out/n).write_text(s)
# Reuse the exact reviewed interactive pointer handling and presentation
# controls, adapting only owner/session class references. Old manual stock
# action false,false and strict lifecycle drain semantics are preserved.
n="FiniteScene3DManualActivity.java";s=(src/n).read_text()
e=(src/"EditableScene3DManualActivity.java").read_text()
# Pin actual complete predecessor .25 reviewed source set in prepare.py;
# also exact extracted source hash here to prevent altered gesture logic.
pin(src/"EditableScene3DManualActivity.java", "ab00c2542fe0328a692cdb9f7ac159bab0ba15aca2c8d6cbc445a5b15a79f437")
def adapt(x):return x.replace("EditableScene3D","FiniteScene3D")
for a,b in [("import android.os.Looper;","import android.os.Looper;\nimport android.os.SystemClock;"),("import android.view.Gravity;","import android.view.Gravity;\nimport android.view.MotionEvent;")]:
 s=one(s,a,b)
a=e.index("    private EditableScene3DInteractiveTicker<Surface> ticker;");b=e.index("    private int pollBudget",a)
s=one(s,"    private int pollBudget,profile=-1;",adapt(e[a:b])+"    private int pollBudget,profile=-1;")
a=e.index("    private void setupInteractive(");b=e.index("    private void movementButton(",a)
chunk=adapt(e[a:b])
chunk=one(chunk,"无法开始当前会话；请先连接健康 EGL。没有自动重试或回退。","无法开始当前有限演示；请先连接健康 EGL。没有自动重试或回退。")
s=one(s,"    private void movementButton(",chunk+"    private void movementButton(")
s=one(s,"FrameLayout frame=new FrameLayout(this);frame.setBackgroundColor","FrameLayout frame=new FrameLayout(this);frame.setMotionEventSplittingEnabled(true);frame.setBackgroundColor")
s=one(s,"        // Existing strict holder adapter:","        setupInteractive(surface,frame);\n        // Existing strict holder adapter:")
s=one(s,"            @Override public void onRevoking(SurfaceLease<Surface> lease){cancelIntent();visibleModal=null;if(visit!=null)scene.onRevoking(lease);}","""            @Override public void onRevoking(SurfaceLease<Surface> lease){
                cancelIntent();visibleModal=null;
                try{stopPlaying(FiniteScene3DInteractiveTicker.Stop.LIFECYCLE);}
                finally{if(visit!=null)scene.onRevoking(lease);}
            }""")
s=one(s,'''        section(root,"3 · 操作一次并刷新");
        note(root,"每次按键固定 100 ms 位移或一次转向，只执行一个明确动作和至多一次私有绘制＋EGL 提交。不会自动移动、循环绘制或放置方块。",12);''','''        section(root,"3 · 连续交互（可选）");
        note(root,"明确开始后，画面左下按住方向，右侧跳跃或停止；拖动画面转向。固定 30Hz 仿真节拍，每次最多一步；过载丢旧步、不追帧、不自动改变画质。",12);
        interactiveStatus=text("未开始连续交互。",12);root.addView(interactiveStatus);
        r=row();startInteractive=button("开始交互 · 30Hz 仿真",this::startPlaying);stopInteractive=button("停止交互",()->stopPlaying(FiniteScene3DInteractiveTicker.Stop.USER));
        add(r,startInteractive);add(r,stopInteractive);root.addView(r);
        note(root,"停止后才能单独点击合成、移除或放置；若停止时仍在执行，先等待，再明确刷新新画面。库存操作消耗收据，不自动刷新、编辑、存档或提交转换。EGL 接受次数不是屏幕 FPS。",12);
        section(root,"4 · 操作一次并刷新（停止后）");
        note(root,"停止连续交互后，每次单步按键固定 100ms 或一次转向，只执行一个明确动作和至多一次私有绘制＋EGL 提交。",12);''')
for a,b in [("4 · 有限库存与固定配方","5 · 有限库存与固定配方"),("5 · 有符号区块转换","6 · 有符号区块转换"),("6 · 退出 EGL 后手动保存与恢复","7 · 退出 EGL 后手动保存与恢复")]:s=one(s,a,b)
s=one(s,"private void retire(){if(!live)return;cancelIntent();visibleModal=null;bridge.pauseAndRevoke();pollBudget=100;refresh();}","""private void retire(){if(!live)return;cancelIntent();visibleModal=null;
        try{stopPlaying(FiniteScene3DInteractiveTicker.Stop.LIFECYCLE);}finally{bridge.pauseAndRevoke();}
        pollBudget=100;refresh();
    }""")
# Explicit guards even if a stale button or callback bypasses disabled views.
for a,b in [
 ("if(!live||profile<0||!scene.canOpen(visit))return;","if(!live||interactiveBusy()||profile<0||!scene.canOpen(visit))return;"),
 ("if(!live||visit==null||intent!=null||scene.pending(visit)","if(!live||visit==null||intent!=null||interactiveBusy()||scene.pending(visit)"),
 ("if(!live||selected==null||intent!=null)return;","if(!live||selected==null||intent!=null||interactiveBusy())return;"),
 ("if(!live||scene.hasPort(visit)||scene.pending(visit)||scene.blocked(visit))return;","if(!live||interactiveBusy()||scene.hasPort(visit)||scene.pending(visit)||scene.blocked(visit))return;"),
 ("if(!live||intent!=null||scene.pending(visit)||!scene.can(visit,a.kind))return;","if(!live||intent!=null||interactiveBusy()||scene.pending(visit)||!scene.can(visit,a.kind))return;"),
 ("if(!live||intent!=null)return;","if(!live||intent!=null||interactiveBusy())return;"),
 ("if(!live||intent!=null||!scene.can(visit,Kind.DRAW))return;","if(!live||intent!=null||interactiveBusy()||!scene.can(visit,Kind.DRAW))return;"),
 ("if(!live||intent!=null||!scene.can(visit,Kind.STAGE))return;","if(!live||intent!=null||interactiveBusy()||!scene.can(visit,Kind.STAGE))return;"),
 ("if(!live||visibleModal==null||visibleModal!=scene.modal(visit))return;","if(!live||interactiveBusy()||visibleModal==null||visibleModal!=scene.modal(visit))return;")]:
 s=one(s,a,b)
s=s.replace("FiniteScene3DInfo b=live?scene.snapshot(visit):null;","FiniteScene3DInfo b=live&&!interactiveBusy()?scene.snapshot(visit):null;")
s=one(s,'''            try{scene.foreground(visit,false);}
            finally{try{bridge.pauseAndRevoke();}finally{ui.removeCallbacks(poll);pollPosted=false;}}''','''            try{stopPlaying(FiniteScene3DInteractiveTicker.Stop.LIFECYCLE);}
            finally{
                try{scene.foreground(visit,false);}
                finally{try{bridge.pauseAndRevoke();}finally{ui.removeCallbacks(poll);pollPosted=false;}}
            }''')
s=one(s,'''                try{scene.foreground(visit,false);}
                finally{
                    try{if(bridge!=null)bridge.detachCallbacks();}''','''                try{
                    try{stopPlaying(FiniteScene3DInteractiveTicker.Stop.LIFECYCLE);}
                    finally{scene.foreground(visit,false);}
                }
                finally{
                    try{if(bridge!=null)bridge.detachCallbacks();}''')
s=one(s,'''            if(scene.wantsSurfaceRevoke(visit)){cancelIntent();bridge.pauseAndRevoke();}
            bridge.lastLifecycleRetirement(); // exact main delivery only
            if(allowExplicitIntent)advanceIntent();
            FiniteScene3DInfo b=scene.snapshot(visit);
            boolean busy=scene.pending(visit)||intent!=null,blocked=scene.blocked(visit),gl=scene.currentGl(visit);''','''            if(scene.wantsSurfaceRevoke(visit)){cancelIntent();
                try{stopPlaying(FiniteScene3DInteractiveTicker.Stop.LIFECYCLE);}finally{bridge.pauseAndRevoke();}
            }
            bridge.lastLifecycleRetirement(); // exact main delivery only
            if(allowExplicitIntent&&!playing()&&!interactiveBusy())advanceIntent();
            FiniteScene3DInfo b=scene.snapshot(visit);
            boolean play=playing(),interactiveWait=interactiveBusy();
            if(!play)clearTouch();updateInteractiveStatus(play);
            boolean busy=scene.pending(visit)||intent!=null||interactiveWait,blocked=scene.blocked(visit),gl=scene.currentGl(visit);''')
s=one(s,"            enabled(reset,ordinary&&scene.can(visit,Kind.RESET));","""            enabled(reset,ordinary&&scene.can(visit,Kind.RESET));
            enabled(startInteractive,ordinary&&gl&&b!=null&&!b.pending()&&b.fault()==0&&b.blocked()==0);
            enabled(stopInteractive,live&&play);
            enabled(stopOverlay,live&&play);enabled(jumpInteractive,live&&play);
            for(Button x:held)enabled(x,live&&play);
            overlayPad.setVisibility(play?View.VISIBLE:View.GONE);overlayRight.setVisibility(play?View.VISIBLE:View.GONE);""")
s=one(s,"if(live&&pollBudget>0&&!pollPosted","if(live&&!play&&pollBudget>0&&!pollPosted")
assert s.count("Action.craft(),false,false")==1 and s.count("Action.edit(action),false,false")==1
assert "private void cancelIntent(){intent=null;frameScope=null;}" in s
(out/n).write_text(s)
