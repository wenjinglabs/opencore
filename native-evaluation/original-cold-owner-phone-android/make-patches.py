#!/usr/bin/env python3
"""Generate narrow source diffs from committed .24. Never edit production."""
from pathlib import Path
import difflib,sys
r=Path(__file__).resolve().parent;repo=r.parent.parent;base=Path(sys.argv[1]).resolve();p=Path("src/io/opencore/voxelpreview")
out=Path(sys.argv[2]).resolve();out.mkdir(parents=True,exist_ok=True)
def change(s,a,b):
 if s.count(a)!=1:raise ValueError((s.count(a),a[:140]))
 return s.replace(a,b)
def build(name,changes=(),edit=None,rel=p):
 old=(base/rel/name).read_text();s=old
 for a,b in changes:s=change(s,a,b)
 if edit:s=edit(s)
 assert s!=old
 (out/(name+".patch")).write_text(''.join(difflib.unified_diff(old.splitlines(keepends=True),s.splitlines(keepends=True),fromfile=name,tofile=name)))
build("StreamingEntryGate.java",[
 ("enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D,EDITABLE3D }","enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D,EDITABLE3D,COLD_OWNER }"),
 ("synchronized boolean busy(){return pending!=null||active!=null;}","synchronized boolean busy(){return pending!=null||active!=null;}\n    synchronized boolean busy(Mode mode){return mode!=null&&(pending!=null&&pending.mode==mode||active!=null&&active.mode==mode);}")
])
build("TypedPreviewHandoff.java",[("static synchronized void cancelUnclaimed(){pending=null;}","static synchronized void cancelUnclaimed(){pending=null;}\n    static synchronized boolean busy(){return pending!=null||active!=null;}")])
build("MainActivity.java",[
 ("private boolean resumed;","private boolean resumed;\n    private boolean coldOwnerDenied;"),
 ("super.onCreate(state);\n        // Internal Activity only;","super.onCreate(state);\n        // Before any renderer or native game entrance: permanent process fact.\n        if(!ColdOwnerBenchmarkActivity.admitOldOwner()){coldOwnerDenied=true;finish();return;}\n        // Internal Activity only;"),
 ("super.onResume();\n        resumed=true;","super.onResume();\n        if(coldOwnerDenied)return;\n        resumed=true;"),
 ("@Override protected void onPause() {\n        resumed=false;","@Override protected void onPause() {\n        if(coldOwnerDenied){super.onPause();return;}\n        resumed=false;"),
 ("@Override protected void onDestroy() {\n        destroyed=true;","@Override protected void onDestroy() {\n        if(coldOwnerDenied){super.onDestroy();return;}\n        destroyed=true;"),
 ("super.onWindowFocusChanged(hasFocus);\n        if (!hasFocus)","super.onWindowFocusChanged(hasFocus);\n        if(coldOwnerDenied)return;\n        if (!hasFocus)"),
 ("@Override public void onBackPressed(){requestMenu();}","@Override public void onBackPressed(){if(coldOwnerDenied)finish();else requestMenu();}"),
 ("super.onNewIntent(intent);\n        // Never reuse","super.onNewIntent(intent);\n        if(coldOwnerDenied)return;\n        // Never reuse"),
 ("super.onActivityResult(request,result,data);","super.onActivityResult(request,result,data);\n        if(coldOwnerDenied)return;")
])
build("TypedSectionViewerActivity.java",[("super.onCreate(saved);\n        // Claim","super.onCreate(saved);\n        if(!ColdOwnerBenchmarkActivity.admitOldOwner()){finish();return;}\n        // Claim")])
# Actual VoxelApplication native worker entry points and explicit file
# queues. Preserve task bodies. Admission is exact process permit BEFORE
# enqueue, not merely Activity booleans or delayed callback state.
def method(s,signature):
 i=s.index(signature);j=s.index('{',i);d=0
 for k in range(j,len(s)):
  if s[k]=='{':d+=1
  elif s[k]=='}':
   d-=1
   if d==0:return i,k+1,s[i:k+1]
 raise ValueError(signature)
def mod(s,signature,transform):
 i,j,old=method(s,signature);return s[:i]+transform(old)+s[j:]
def native_job(s,signature,executor,busy):
 def t(m):
  m=change(m,executor+".execute(() -> {","if(!ColdOwnerBenchmarkActivity.queueAppWork("+executor+",() -> {")
  # Five native methods finish with same executor closure.
  old="        });return true;" if "        });return true;" in m else "        });\n        return true;"
  return change(m,old,"        })){"+busy+".set(false);return false;}\n        return true;")
 return mod(s,signature,t)
def doc_job(s,signature,executor,reject):
 def t(m):
  m=change(m,executor+".execute(() -> {","if(!ColdOwnerBenchmarkActivity.queueAppWork("+executor+",() -> {")
  assert m.count("        });")==1
  return change(m,"        });","        })){"+reject+";}")
 return mod(s,signature,t)
def app(s):
 for sig,ex,b in [
  ("boolean inspectTypedSectionDocument(","typedInspector","typedBusy"),
  ("boolean inspectNativeModDocument(","modDocuments","modBusy"),
  ("boolean exportNativeModSample(","modDocuments","modBusy"),
  ("boolean readSlotList(","slotWorker","slotBusy"),
  ("boolean createTypedWorld(","slotWorker","slotBusy")]:
  s=native_job(s,sig,ex,b)
 for sig,ex,reject in [
  ("void readCommittedWorld(","worldDocuments","main.post(()->callback.received(null,\"read\"))"),
  ("void inspectWorldDocument(","worldDocuments","main.post(()->callback.received(null,\"read\"))"),
  ("void exportWorldDocument(","worldDocuments","main.post(()->callback.received(false))"),
  ("void requestLatest(","io","main.post(()->callback.received(null,true))"),
  ("void clearLatest(","io","main.post(()->callback.received(false))"),
  ("void preparePerformance(","io","main.post(()->callback.received(null))"),
  ("private void export(Uri uri,","io","main.post(()->callback.received(false))")]:
  s=doc_job(s,sig,ex,reject)
 # Existing sustained provider work and game sparse resources can only
 # originate from MainActivity (sticky old entry); still fence export.
 def sustained(m):
  m=change(m,"try{sustainedDocuments.execute(()->{","try{if(!ColdOwnerBenchmarkActivity.queueAppWork(sustainedDocuments,()->{")
  return change(m,"});return true;}catch(RuntimeException unavailable)","})){sustainedDocumentBusy.set(false);return false;}return true;}catch(RuntimeException unavailable)")
 s=mod(s,"boolean exportSustained(",sustained)
 return change(s,"    interface SlotList {","    boolean coldOwnerAppIdle(){return !slotBusy.get()&&!typedBusy.get()&&!modBusy.get()&&!sustainedDocumentBusy.get()&&ColdOwnerBenchmarkActivity.appWorkIdle();}\n    interface SlotList {")
build("VoxelApplication.java",edit=app)
build("BenchmarkPlanDocuments.java",[
 ("try{WORKER.execute(()->{","try{if(!ColdOwnerBenchmarkActivity.queueAppWork(WORKER,()->{"),
 ("});return true;}catch(RuntimeException unavailable){BUSY.set(false);return false;}","})){BUSY.set(false);return false;}return true;}catch(RuntimeException unavailable){BUSY.set(false);return false;}")
])
build("LauncherActivity.java",[
 ("private Button play,streamingPreview,scene3DPreview,editable3DPreview,benchmarkStart,benchmarkImport;","private Button play,streamingPreview,scene3DPreview,editable3DPreview,benchmarkStart,benchmarkImport,coldOwnerStart;\n    private TextView coldOwnerStatus;"),
 ("        title(\"世界备份（手动）\",19);",'''        title("原创冷区块 CPU 对照（独立本地测试）",19);
        label("本进程从未进入原始/类型化/有限世界或独立区块查看器，其他原生会话、槽位及文档工作实际退场才可测试。不是 app 冷启动或 FPS；退出界面后等待已开始的工作实际结束。不会自动关闭旧世界。",13);
        coldOwnerStatus=label("等待核对独立测试入口。",13);
        coldOwnerStart=button("打开 A/F 本地冷区块测试");coldOwnerStart.setOnClickListener(v->launchColdOwner());
        Button coldCheck=button("核对冷区块测试退场状态");coldCheck.setOnClickListener(v->{if(liveLauncher()){renderSlots();if(!ColdOwnerBenchmarkActivity.coldBusy())refreshSlotList();}});
        refreshColdOwner();
        title("世界备份（手动）",19);'''),
 ("EditableScene3DManualActivity.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();","EditableScene3DManualActivity.cancelUnclaimed();ColdOwnerBenchmarkActivity.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();"),
 ("if(resumed&&focus)refreshEditable3D();","if(resumed&&focus){refreshEditable3D();refreshColdOwner();}"),
 ("    private void renderSlots(){",'''    private boolean coldLauncherReady(){
        return liveLauncher()&&hasWindowFocus()&&slotGate.canOpenPreview()&&!worldReading&&!typedReading&&!nativeModReading&&
            !typedPickerPending&&nativeModPicker==0&&benchmarkPicker==null&&!benchmarkGate.busy()&&!BenchmarkPlanDocuments.busy()&&
            pendingWorld==null&&pendingExit.isEmpty()&&!TypedPreviewHandoff.busy()&&ColdOwnerBenchmarkActivity.canLaunch(this);
    }
    private void launchColdOwner(){
        if(!coldLauncherReady()){refreshColdOwner();toast("未确认空闲独占入口；不会自动关闭旧世界。");return;}
        WorldSlotGate.Token token=slotGate.beginOpenPreview();if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();if(!ColdOwnerBenchmarkActivity.open(this)){slotGate.launchFailed(token);renderSlots();toast("未取得测试独占入口。");}
    }
    private void refreshColdOwner(){
        if(coldOwnerStart==null)return;boolean ready=coldLauncherReady();
        coldOwnerStatus.setText(ColdOwnerBenchmarkActivity.olderEntered()?"本进程曾尝试旧世界或查看器；需要全新进程才可测试。不关闭或清空任何旧世界。":
            ColdOwnerBenchmarkActivity.coldBusy()?"冷区块测试持有入口或等待实际返回。":ready?"已确认可明确打开独立测试入口。":"等待其他会话、文档或槽位操作结束。");
        coldOwnerStart.setEnabled(ready);
    }
    private void renderSlots(){'''),
 ("        refreshBenchmark();refreshEditable();refreshScene3D();refreshEditable3D();\n        if(play!=null)play.setEnabled(slotGate.canOpen(0));\n        if(streamingPreview!=null)streamingPreview.setEnabled(slotGate.canOpenPreview());\n        if(refreshSlots!=null)refreshSlots.setEnabled(slotGate.canRefresh());","        refreshColdOwner();refreshBenchmark();refreshEditable();refreshScene3D();refreshEditable3D();\n        boolean coldBlocked=ColdOwnerBenchmarkActivity.coldBusy();\n        if(play!=null)play.setEnabled(!coldBlocked&&slotGate.canOpen(0));\n        if(streamingPreview!=null)streamingPreview.setEnabled(!coldBlocked&&slotGate.canOpenPreview());\n        if(refreshSlots!=null)refreshSlots.setEnabled(!coldBlocked&&slotGate.canRefresh());"),
 ("slotOpen[id].setEnabled(slotGate.canOpen(id));","slotOpen[id].setEnabled(!coldBlocked&&slotGate.canOpen(id));"),
 ("slotNew[id].setEnabled(slotGate.canPropose(WorldSlotGate.Action.CREATE,id));","slotNew[id].setEnabled(!coldBlocked&&slotGate.canPropose(WorldSlotGate.Action.CREATE,id));"),
 ("slotCopy[id].setEnabled(slotGate.canPropose(WorldSlotGate.Action.DUPLICATE,id));","slotCopy[id].setEnabled(!coldBlocked&&slotGate.canPropose(WorldSlotGate.Action.DUPLICATE,id));"),
 ("private void refreshSlotList(){\n        if(!liveLauncher())return;","private void refreshSlotList(){\n        if(!liveLauncher()||ColdOwnerBenchmarkActivity.coldBusy())return;"),
 ("private void chooseBenchmarkPlan(){\n        if(!liveLauncher()","private void chooseBenchmarkPlan(){\n        if(ColdOwnerBenchmarkActivity.coldBusy())return;\n        if(!liveLauncher()"),
 ("private void readSavedWorld(){\n        if(!resumed","private void readSavedWorld(){\n        if(ColdOwnerBenchmarkActivity.coldBusy())return;\n        if(!resumed"),
 ("private void chooseInspection(){","private void chooseInspection(){\n        if(ColdOwnerBenchmarkActivity.coldBusy())return;"),
 ("private void chooseTypedInspection(){","private void chooseTypedInspection(){\n        if(ColdOwnerBenchmarkActivity.coldBusy())return;"),
 ("private void chooseNativeMod(boolean exportSample){","private void chooseNativeMod(boolean exportSample){\n        if(ColdOwnerBenchmarkActivity.coldBusy())return;"),
 ("benchmarkStart.setEnabled(plan!=null&&slotGate.canOpenPreview());","benchmarkStart.setEnabled(plan!=null&&slotGate.canOpenPreview()&&!ColdOwnerBenchmarkActivity.coldBusy());"),
 ("scene3DPreview.setEnabled(slotGate.canOpenPreview()&&(!retained||resumable));","scene3DPreview.setEnabled(slotGate.canOpenPreview()&&(!retained||resumable)&&!ColdOwnerBenchmarkActivity.coldBusy());"),
 ("BenchmarkImportGate.Ticket t=benchmarkPicker;benchmarkPicker=null;","BenchmarkImportGate.Ticket t=benchmarkPicker;benchmarkPicker=null;\n            if(ColdOwnerBenchmarkActivity.coldBusy()){benchmarkGate.cancelPicker(t);benchmarkNotice=\"独占测试中，未读取方案\";refreshBenchmark();return;}"),
 ("if(matched)nativeModPicker=0;","if(matched)nativeModPicker=0;\n            if(ColdOwnerBenchmarkActivity.coldBusy()){toast(\"独占测试中，未处理声明文档\");return;}"),
 ("boolean matched=typedPickerPending;typedPickerPending=false;","boolean matched=typedPickerPending;typedPickerPending=false;\n            if(ColdOwnerBenchmarkActivity.coldBusy()){toast(\"独占测试中，未检查区块文件\");return;}"),
 ("byte[] bytes=pendingWorld;boolean valid=pendingWorldValid;pendingWorld=null;","byte[] bytes=pendingWorld;boolean valid=pendingWorldValid;pendingWorld=null;\n            if(ColdOwnerBenchmarkActivity.coldBusy()){toast(\"独占测试中，未写入备份\");return;}"),
 ("if(request==INSPECT_WORLD){","if(request==INSPECT_WORLD){\n            if(ColdOwnerBenchmarkActivity.coldBusy()){toast(\"独占测试中，未读取备份\");return;}"),
 ("String json=pendingExit;pendingExit=\"\";","String json=pendingExit;pendingExit=\"\";\n        if(ColdOwnerBenchmarkActivity.coldBusy()){toast(\"独占测试中，未写入报告\");return;}")
])
build("AndroidManifest.xml",[("    </application>\n","        <activity android:name=\".ColdOwnerBenchmarkActivity\" android:exported=\"false\" android:launchMode=\"singleTop\"\n            android:configChanges=\"orientation|screenSize|keyboardHidden\"/>\n    </application>\n")],rel=Path("."))
