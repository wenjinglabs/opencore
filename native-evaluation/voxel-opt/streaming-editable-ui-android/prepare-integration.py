#!/usr/bin/env python3
"""Explicit isolated 0.18 staging recipe for future editable demo UI; no version/native/signing change."""
from pathlib import Path
import argparse,shutil
here=Path(__file__).resolve().parent
parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("android_dir",type=Path);a=parser.parse_args()
target=a.android_dir.resolve();pkg=target/"src/io/opencore/voxelpreview";src=here/"src/io/opencore/voxelpreview"
manifest=target/"AndroidManifest.xml";launcher=pkg/"LauncherActivity.java";entry=pkg/"StreamingEntryGate.java"
def once(text,old,new):
    if text.count(old)!=1:raise SystemExit("unexpected source anchor: "+repr(old[:100]))
    return text.replace(old,new)
files=sorted(src.glob("*.java"))
if len(files)!=5 or any((pkg/f.name).exists() for f in files if f.name!="StreamingEntryGate.java"):raise SystemExit("unexpected source layout")
m=manifest.read_text()
if 'android:versionCode="18" android:versionName="0.18.0"' not in m or '<uses-permission' in m or 'EditableStreamingActivity' in m:raise SystemExit("not expected 0.18 permission-free manifest")
m=once(m,"    </application>",'''        <activity android:name=".EditableStreamingActivity" android:exported="false"
            android:screenOrientation="sensorLandscape" android:launchMode="singleTop"
            android:configChanges="orientation|screenSize|keyboardHidden"/>
    </application>''')
if 'enum Mode { ROAM,BENCHMARK }' not in entry.read_text():raise SystemExit("unexpected existing entry modes")
l=launcher.read_text()
l=once(l,'    private Button play,streamingPreview,benchmarkStart,benchmarkImport;','''    private Button play,streamingPreview,benchmarkStart,benchmarkImport;
    private TextView editableStatus;private EditText editableCenterX,editableCenterZ;
    private Button editableResume;''')
l=once(l,'        title("原创区块测试方案（本地数据）",19);','''        title("原创可编辑区块世界（独立实验）",19);
        label("固定一个独立本地原创世界；新建仅在确认空存档时发生，打开不自动新建。可放置/移除原创方块，必须主动保存；未知边界为阻挡。有未保存更改不移动窗口，不自动回退、覆盖或删除已有存档。不是 Minecraft 导入或整合包。",14);
        editableStatus=label("尚未打开独立编辑世界",13);
        LinearLayout editableCoords=new LinearLayout(this);editableCoords.setOrientation(LinearLayout.HORIZONTAL);
        editableCenterX=editableCenterField();editableCenterZ=editableCenterField();
        editableCoords.addView(editableCenterX,new LinearLayout.LayoutParams(0,-2,1));editableCoords.addView(editableCenterZ,new LinearLayout.LayoutParams(0,-2,1));content.addView(editableCoords);
        label("明确选择出生区块中心 X / Z（默认 -1,-1；若站位受阻，可选其他有符号中心重新打开同一世界，不创建第二世界）。",12);
        Button editableCreate=button("明确新建独立世界（仅空）");editableCreate.setOnClickListener(v->chooseEditable(true));
        Button editableOpen=button("打开已保存的独立编辑世界");editableOpen.setOnClickListener(v->chooseEditable(false));
        editableResume=button("继续内存中的编辑会话");editableResume.setOnClickListener(v->launchEditable(false,0,0,true));refreshEditable();
        title("原创区块测试方案（本地数据）",19);''')
l=once(l,'TypedPreviewHandoff.cancelUnclaimed();BenchmarkLaunch.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();refreshBenchmark();','TypedPreviewHandoff.cancelUnclaimed();BenchmarkLaunch.cancelUnclaimed();EditableLaunch.cancelUnclaimed();StreamingPreviewLaunch.cancelUnclaimed();refreshBenchmark();refreshEditable();')
l=once(l,'    private void openWorld(){openSlot(WorldSlotGate.LEGACY);}','''    private void openWorld(){openSlot(WorldSlotGate.LEGACY);}
    private EditText editableCenterField(){
        EditText e=new EditText(this);e.setSingleLine(true);e.setInputType(android.text.InputType.TYPE_CLASS_NUMBER|android.text.InputType.TYPE_NUMBER_FLAG_SIGNED);e.setText("-1");return e;
    }
    private void refreshEditable(){
        if(editableStatus==null)return;
        editableStatus.setText(EditableLaunch.hasLease()?(EditableLaunch.canResume()?"同一原生编辑会话可继续（未经自动保存）":"已有原生编辑会话或正在清理；不要开启另一世界。"):"可明确新建空世界，或打开已有独立主档。");
        if(editableResume!=null)editableResume.setEnabled(slotGate.canOpenPreview());
    }
    private void chooseEditable(boolean create){
        if(!liveLauncher())return;final int x,z;
        try{x=Integer.parseInt(editableCenterX.getText().toString());z=Integer.parseInt(editableCenterZ.getText().toString());if(!EditableNativeContract.center(x,z))throw new NumberFormatException();}
        catch(Exception invalid){toast("出生区块中心须为 ±1874999 内有符号整数。");return;}
        if(create)new AlertDialog.Builder(this).setTitle("明确新建独立原创世界？")
            .setMessage("中心 ("+x+","+z+")；仅空的独立存储才创建一个世界。不会替换旧世界或迁移现有槽位；已有主档时需明确打开。")
            .setNegativeButton("取消",null).setPositiveButton("新建",(d,w)->launchEditable(true,x,z,false)).show();
        else launchEditable(false,x,z,false);
    }
    private void launchEditable(boolean create,int x,int z,boolean resumeLease){
        if(!liveLauncher())return;
        if(resumeLease&&!EditableLaunch.canResume()){toast("没有可继续会话，或原生会话仍需清理");refreshEditable();return;}
        if(!resumeLease&&StreamingPreviewLaunch.GATE.busy()){toast("已有原生会话；继续同一编辑会话或等待清理。");return;}
        WorldSlotGate.Token token=slotGate.beginOpenPreview();
        if(token==null||!slotGate.authorizeOpen(token)){toast("等待本地槽位检查完成");return;}
        renderSlots();boolean started=resumeLease?EditableLaunch.resume(this):EditableLaunch.open(this,create,x,z);
        if(!started){slotGate.launchFailed(token);renderSlots();refreshEditable();}
    }''')
l=once(l,'    private void renderSlots(){\n        refreshBenchmark();','    private void renderSlots(){\n        refreshBenchmark();refreshEditable();')
manifest.write_text(m,encoding="utf8");launcher.write_text(l,encoding="utf8")
for f in files:shutil.copyfile(f,pkg/f.name)
print("Staged original editable UI + typed shared lease; native/version/permissions unchanged.")
