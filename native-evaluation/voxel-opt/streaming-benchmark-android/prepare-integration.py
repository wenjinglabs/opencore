#!/usr/bin/env python3
"""Explicit staged/source integration recipe, no version/native/signing changes."""
from pathlib import Path
import argparse, shutil
here=Path(__file__).resolve().parent
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("android_dir",type=Path,help="explicit staged tree only until release owner separately approves")
a=parser.parse_args()
target=a.android_dir.resolve();pkg=target/"src/io/opencore/voxelpreview";src=here/"src/io/opencore/voxelpreview"
manifest=target/"AndroidManifest.xml";launcher=pkg/"LauncherActivity.java";roam=pkg/"StreamingPreviewActivity.java";entry=pkg/"StreamingEntryGate.java"
def once(text,old,new):
    if text.count(old)!=1:raise SystemExit("unexpected source anchor: "+repr(old[:100]))
    return text.replace(old,new)
files=sorted(src.glob("*.java"))
if len(files)!=10 or not pkg.is_dir() or any((pkg/f.name).exists() for f in files if f.name!="StreamingEntryGate.java"):
    raise SystemExit("unexpected source layout/already integrated")
m=manifest.read_text()
if 'android:versionCode="17" android:versionName="0.17.0"' not in m or '<uses-permission' in m or 'StreamingBenchmarkActivity' in m:
    raise SystemExit("not expected permission-free 0.17 manifest")
m=once(m,"    </application>",'''        <activity android:name=".StreamingBenchmarkActivity" android:exported="false"
            android:screenOrientation="sensorLandscape" android:launchMode="singleTop"
            android:configChanges="orientation|screenSize|keyboardHidden"/>
    </application>''')
r=roam.read_text()
r=once(r,"    private final StreamingInput input=new StreamingInput();","    static StreamingNativeContract.Api benchmarkApi(){return NATIVE;}\n    private final StreamingInput input=new StreamingInput();")
e=entry.read_text()
if 'enum Mode' in e or 'synchronized Entry claim(){if(active!=null||pending==null)' not in e:raise SystemExit("unexpected entry gate")
l=launcher.read_text()
l=once(l,'INSPECT_NMOD=192, EXPORT_NMOD_SAMPLE=193;', 'INSPECT_NMOD=192, EXPORT_NMOD_SAMPLE=193, IMPORT_BENCHMARK=194;')
l=once(l,'    private Button play,streamingPreview;','''    private Button play,streamingPreview,benchmarkStart,benchmarkImport;
    private TextView benchmarkStatus;
    private final BenchmarkImportGate benchmarkGate=new BenchmarkImportGate();
    private BenchmarkImportGate.Ticket benchmarkPicker;
    private BenchmarkPlanDocuments.Callback benchmarkReadCallback;
    private String benchmarkNotice="尚未导入测试方案";''')
l=once(l,'        title("世界备份（手动）",19);','''        title("原创区块测试方案（本地数据）",19);
        label("手动选择不超过16 KiB、适配本版本的 JSON 数据。仅允许已定义移动/转向/空闲/显式区块移动或传送，最多120秒；不执行代码、不覆盖存档、不自动更新 APK。所选文档提供方可能自行同步。",14);
        benchmarkStatus=label(benchmarkNotice,13);
        benchmarkImport=button("导入测试方案（JSON）");benchmarkImport.setOnClickListener(v->chooseBenchmarkPlan());
        benchmarkStart=button("开始已校验测试方案");benchmarkStart.setOnClickListener(v->startBenchmarkPlan());
        Button benchmarkExample=button("复制本版本示例 JSON");benchmarkExample.setOnClickListener(v->copyBenchmarkExample());
        refreshBenchmark();
        title("世界备份（手动）",19);''')
l=once(l,'TypedPreviewHandoff.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();showPendingInspection();','TypedPreviewHandoff.cancelUnclaimed();BenchmarkLaunch.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();refreshBenchmark();showPendingInspection();')
l=once(l,'@Override protected void onPause(){resumed=false;slotGate.endVisit();slotList=null;super.onPause();}', '''@Override protected void onPause(){
        resumed=false;slotGate.endVisit();slotList=null;
        if(benchmarkPicker==null&&(benchmarkGate.busy()||benchmarkGate.ready()!=null))benchmarkNotice="离开启动器，未启动方案已取消";
        benchmarkGate.pause();if(benchmarkPicker==null)benchmarkReadCallback=null;super.onPause();
    }''')
l=once(l,'    @Override protected void onDestroy(){\n        if(isFinishing())', '    @Override protected void onDestroy(){\n        benchmarkGate.destroy();benchmarkPicker=null;benchmarkReadCallback=null;\n        if(isFinishing())')
l=once(l,'    private void openSlot(int slot){\n        if(!resumed||isFinishing()||isDestroyed())return;','''    private void openSlot(int slot){
        if(!resumed||isFinishing()||isDestroyed())return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("漫游或测试原生会话尚在使用/清理，请稍后重试。");return;}''')
l=once(l,'    private void proposeSlot(WorldSlotGate.Action action,int slot){\n        if(!liveLauncher())return;', '''    private void proposeSlot(WorldSlotGate.Action action,int slot){
        if(!liveLauncher())return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("等待原生漫游或测试清理");return;}''')
l=once(l,'    private void createSlot(WorldSlotGate.Proposal proposal){\n        if(!liveLauncher())return;', '''    private void createSlot(WorldSlotGate.Proposal proposal){
        if(!liveLauncher())return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("等待原生漫游或测试清理");return;}''')
l=once(l,'    private void openTypedViewer(TypedSectionInspector.Result result){\n        if(!resumed||isFinishing()||isDestroyed())return;', '''    private void openTypedViewer(TypedSectionInspector.Result result){
        if(!resumed||isFinishing()||isDestroyed())return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("等待原生漫游或测试清理");return;}''')
l=once(l,'    private void renderSlots(){\n        if(play!=null)', '    private void renderSlots(){\n        refreshBenchmark();\n        if(play!=null)')
l=once(l,'    private boolean liveLauncher(){return resumed&&!isFinishing()&&!isDestroyed();}', '''    private void refreshBenchmark(){
        if(benchmarkStatus==null||benchmarkStart==null)return;
        BenchmarkPlan plan=benchmarkGate.ready();
        if(plan==null)benchmarkStatus.setText(benchmarkNotice);
        else {
            StringBuilder summary=new StringBuilder("已校验（尚未运行） · "+plan.appVersion+" · "+plan.size()+" 步 / "+plan.totalTicks+" 模拟步，固定20ms；窗口操作 "+plan.moveCount+"。\\n");
            for(int i=0;i<plan.size();i++){
                BenchmarkPlan.Step s=plan.step(i);summary.append(i+1).append(". ").append(s.action.name()).append(" ×").append(s.ticks);
                if(s.action==BenchmarkPlan.Action.WALK)summary.append(" 左右/前后% ").append(s.a).append(",").append(s.b);
                else if(s.action==BenchmarkPlan.Action.LOOK)summary.append(" 转向/俯仰mrad每步 ").append(s.a).append(",").append(s.b);
                else if(s.windowAction())summary.append(" 区块 ").append(s.a).append(",").append(s.b);
                if(s.windowAction())summary.append(" / ").append(s.expected.name());summary.append('\\n');
            }
            summary.append("仅此方案，不读取任何旧世界。须主动点击开始；失焦或超时结果无效。");
            benchmarkStatus.setText(summary.toString());
        }
        benchmarkStart.setEnabled(plan!=null&&slotGate.canOpenPreview());
        if(benchmarkImport!=null)benchmarkImport.setEnabled(!benchmarkGate.busy());
    }
    private void chooseBenchmarkPlan(){
        if(!liveLauncher()||benchmarkGate.busy()||BenchmarkPlanDocuments.busy()){toast("已有方案读取，稍后重试");return;}
        BenchmarkImportGate.Ticket ticket=benchmarkGate.choose();if(ticket==null)return;
        benchmarkPicker=ticket;benchmarkNotice="选择测试方案 JSON";refreshBenchmark();
        try{
            Intent choose=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
            startActivityForResult(choose,IMPORT_BENCHMARK);
        }catch(RuntimeException unavailable){benchmarkPicker=null;benchmarkGate.cancelPicker(ticket);benchmarkNotice="文件选择未打开";refreshBenchmark();}
    }
    private void startBenchmarkPlan(){
        if(!liveLauncher())return;
        BenchmarkPlan plan=benchmarkGate.ready();if(plan==null)return;
        if(StreamingPreviewLaunch.GATE.busy()){toast("原生会话尚未清理，请稍后重试");return;}
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token))return;
        renderSlots();
        if(BenchmarkLaunch.open(this,plan)){benchmarkGate.consume(plan);benchmarkNotice="方案已启动；再次测试需重新导入";}
        else {slotGate.launchFailed(token);renderSlots();}
    }
    private void copyBenchmarkExample(){
        if(!liveLauncher())return;
        String sample=BenchmarkPlanDocuments.example(BenchmarkPlanDocuments.installed(this));
        if(sample==null){toast("无法确认本版本测试示例");return;}
        try{
            android.content.ClipboardManager clipboard=(android.content.ClipboardManager)getSystemService(CLIPBOARD_SERVICE);
            if(clipboard==null){toast("剪贴板不可用");return;}
            clipboard.setPrimaryClip(android.content.ClipData.newPlainText("OpenCore 测试方案",sample));toast("示例已复制；可保存为本地 JSON 后手动导入");
        }catch(RuntimeException unavailable){toast("复制未确认");}
    }
    private boolean liveLauncher(){return resumed&&!isFinishing()&&!isDestroyed();}''')
l=once(l,'        super.onActivityResult(request,result,data);\n        if(request==INSPECT_NMOD', '''        super.onActivityResult(request,result,data);
        if(request==IMPORT_BENCHMARK){
            BenchmarkImportGate.Ticket t=benchmarkPicker;benchmarkPicker=null;
            if(result!=RESULT_OK||data==null||data.getData()==null){benchmarkGate.cancelPicker(t);benchmarkNotice="测试方案未选择";refreshBenchmark();return;}
            if(!benchmarkGate.beginRead(t)){toast("测试方案选择已失效");return;}
            benchmarkNotice="正在有界读取并校验本地方案…";refreshBenchmark();
            benchmarkReadCallback=plan->{
                if(isFinishing()||isDestroyed()||!benchmarkGate.finishRead(t,plan))return;
                benchmarkReadCallback=null;
                benchmarkNotice=plan==null?"方案读取或校验未通过；仅接受本版本有界 JSON 数据":"已校验方案";
                if(resumed)refreshBenchmark();
            };
            boolean started=BenchmarkPlanDocuments.read(this,data.getData(),BenchmarkPlanDocuments.installed(this),benchmarkReadCallback);
            if(!started){benchmarkReadCallback=null;benchmarkGate.finishRead(t,null);benchmarkNotice="无法开始方案读取";refreshBenchmark();}
            return;
        }
        if(request==INSPECT_NMOD''')
# Every anchor checked before writing, root-controlled staged copy only.
manifest.write_text(m,encoding="utf8");launcher.write_text(l,encoding="utf8");roam.write_text(r,encoding="utf8")
for f in files:shutil.copyfile(f,pkg/f.name)
print("Staged benchmark import/typed entry/one-use activity; same eight JNI, package/version and permissions unchanged.")
