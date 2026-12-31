#!/usr/bin/env python3
"""Production finite-only GL route and actual inventory UI contract on host stubs.
Real Rust/JNI/EGL world, durability and conservation gates live in native tests.
"""
from pathlib import Path
import shutil,tempfile,subprocess
root=Path(__file__).resolve().parents[1];src=root/'src/io/opencore/voxelpreview'
main=(src/'MainActivity.java').read_text(encoding='utf8');launcher=(src/'LauncherActivity.java').read_text(encoding='utf8');app=(src/'VoxelApplication.java').read_text(encoding='utf8')
assert 'nativeActivateSlot(filesDirPath,requestedSlot)' in main and 'confirmedActive(requestedSlot,activation,actual)' in main
assert 'if(requestedSlot==0&&!leaving&&!WORLD_DOCUMENT.suppressAutosave(backupPreparing)' in main
assert 'if(modernSlot()||!canInput()||backupPreparing' in main and 'if(modernSlot()||!ready||!sized)' in main
assert 'nativeCreateFiniteDemo(dir,new SecureRandom().nextInt())' in app and 'slot!=FiniteDemoContract.SLOT||copy' in app
assert 'FiniteDemoContract.statusLabel(slotList==null?4:slotList.finiteCode)' in launcher
assert 'nativeFiniteStatus(dir)' in app and '.put("report_schema_version",2)' in main and '"finite_nwp1"' in main and '"finite_baseline"' in main
assert 'if(input.hasPending(ACTION_PLACE|ACTION_REMOVE))' in main and 'finiteActionEpoch=finite&&(action[0]&(ACTION_PLACE|ACTION_REMOVE))!=0' in main
assert 'if(finiteSlot()&&!activated)' in main and 'if(!modernSlot()) {' in main

def method(needle):
 start=main.index(needle);i=main.index('{',start)+1;level=1
 while level:
  if main[i]=='{':level+=1
  elif main[i]=='}':level-=1
  i+=1
 return main[start:i]
fixture=r'''
package io.opencore.voxelpreview;
import java.io.*;
import java.util.concurrent.atomic.AtomicLong;
import io.opencore.voxelpreview.FiniteDemoContract.Info;
final class MainActivity {
 static int checks;static void check(boolean b){if(!b)throw new AssertionError("route "+checks);checks++;}
 static final int ACTION_REMOVE=1,ACTION_PLACE=2;static final class SystemClock {static long ns=1_000_000_000L;static long elapsedRealtimeNanos(){return ns+=1000;}}
 static final class Toast{static final int LENGTH_SHORT=0,LENGTH_LONG=1;static Toast makeText(Object a,String b,int c){return new Toast();}void show(){}}
 static final class AlertDialog {interface Click{void call(Object d,int w);}static final class Builder{Builder(Object o){}Builder setTitle(String s){return this;}Builder setMessage(String s){return this;}Builder setNegativeButton(String s,Click c){return this;}Builder setPositiveButton(String s,Click c){return this;}void show(){}}}
 interface GL10{}
 boolean destroyed,resumed=true,leaving,loadingWorld,timingActive=true,activated=true,autoSaveBlocked,backupPreparing;
 int requestedSlot=4,actual=4,slate=4,amber=0,selected=2,lastAction,dirty,reopen,saveResult,reloadResult,nativeQueries,crafts,selects,saves,reloads,returns;
 int savedSlate=4,savedAmber=0;
 String filesDirPath="/private/files",status,notice;
 final AtomicLong timingEpoch=new AtomicLong(1);final FiniteInventoryGate finiteGate=new FiniteInventoryGate();Info shown;
 final FakeInput input=new FakeInput();final FakeView view=new FakeView();final FakeDoc WORLD_DOCUMENT=new FakeDoc();final FakeMaterials materialGate=new FakeMaterials();final GameRenderer renderer=new GameRenderer();
 static final class FakeInput {int pulse;void consume(float[] a,int[] out){out[0]=pulse;pulse=0;}void clear(){pulse=0;}}
 static final class FakeView {Runnable pending;boolean fail;void queueEvent(Runnable r){if(fail)throw new IllegalStateException();if(pending!=null)throw new AssertionError("queued twice");pending=r;}void run(){Runnable r=pending;pending=null;r.run();}}
 static final class FakeDoc{boolean busy(){return false;}}
 static final class FakeMaterials{long pollSync(){return 0;}}
 static final class FakeFile{FileOutputStream startWrite(){throw new AssertionError("finite legacy write");}void finishWrite(FileOutputStream s){throw new AssertionError();}void failWrite(FileOutputStream s){throw new AssertionError();}File getBaseFile(){throw new AssertionError("finite legacy load");}}
 boolean typedSlot(){return WorldSlotGate.typedSlot(requestedSlot);}boolean finiteSlot(){return requestedSlot==4;}
 void runOnUiThread(Runnable r){r.run();}void updateWorldButtons(){}void renderMaterial(){}boolean isFinishing(){return false;}void returnToLauncher(){returns++;}
 void invalidateTiming(){timingEpoch.incrementAndGet();}void invalidateTiming(SustainedTiming.Reason r,boolean c){invalidateTiming();}
 void requestMaterialSync(){finiteGate.requestSync();}void showStatus(String s,boolean b){status=s;}
 void publishFinite(FiniteInventoryGate.Publication p){if(finiteGate.accept(p)){shown=p.info;notice=p.notice;}}
 int nativeActiveSlot(){return actual;}int[] nativeFiniteInfo(){nativeQueries++;return actual==4?new int[]{slate,amber,selected,dirty,reopen,lastAction}:null;}
 int nativeFiniteSelect(int id){selects++;selected=id;lastAction=0;return 0;}
 int nativeCraftFinite(){crafts++;if(reopen==1)return 14;if(slate<2){lastAction=2;return 13;}slate-=2;amber++;dirty=1;lastAction=1;return 0;}
 int nativeSaveFiniteDemo(){saves++;if(saveResult!=0){reopen=1;dirty=1;return saveResult;}savedSlate=slate;savedAmber=amber;dirty=0;return 0;}
 int nativeReloadFiniteDemo(boolean confirmed){check(confirmed);reloads++;if(reloadResult!=0)return reloadResult;slate=savedSlate;amber=savedAmber;selected=2;dirty=0;reopen=0;lastAction=0;return 0;}
 byte[] nativeSave(){throw new AssertionError("finite nativeSave legacy");}boolean nativeLoad(byte[] b){throw new AssertionError("finite nativeLoad legacy");}
 int nativeSaveTypedSlot(String d,int id){throw new AssertionError("finite typed save");}int nativeReloadTypedSlot(String d,int id){throw new AssertionError("finite typed reload");}
 int nativeFrame(float dt,float s,float f,float x,float y,int act){
    if((act&3)==0)return 0;
    if(reopen!=0){lastAction=3;return 0;}
    if((act&1)!=0){dirty=1;lastAction=1;return 0;}
    if(selected==1?slate==0:amber==0){lastAction=2;return 0;}
    if(selected==1)slate--;else amber--;dirty=1;lastAction=1;return 0;
 }
 final class GameRenderer {
    boolean ready=true,sized=true,packed,cpuTimerAvailable=true;long lastFrame,seenTimingEpoch=-1,cpuClock;String loadNotice;
    final float[] controls=new float[4];final int[] action=new int[1];final FrameTiming timings=new FrameTiming();
    SustainedTiming sustained;FiniteDemoContract.Info lastFiniteNative;final FakeFile worldFile=new FakeFile();
    void observeSustained(long a,long b,boolean c,boolean d,long e,long f){}void maybePublishTiming(long a,long b){}void sampleStats(long a){}void syncMaterial(long a){}
    long threadCpuTime(){return cpuClock+=500;}byte[] readSnapshot(){throw new AssertionError("finite legacy snapshot");}
'''
fixture+='\n'.join(method(n) for n in ('private boolean activeConfirmed()','private FiniteDemoContract.Info readFiniteNative()','void finiteCommand(long token,boolean crafting,int id)','private void publishFiniteState(FiniteDemoContract.Info actual,String notice)','boolean saveConfirmed(boolean manual,boolean allowBadLegacy)','private void load(boolean manual)','public void onDrawFrame(GL10 gl)'))
fixture+=r'''
 }
'''+method('private void requestMenu()')+r'''
 void command(boolean craft,int id){long token=finiteGate.beginCommand();check(token!=0);renderer.finiteCommand(token,craft,id);check(!finiteGate.pending());}
 void pulse(int p){input.pulse=p;renderer.onDrawFrame(null);}
 public static void main(String[] args){
    MainActivity a=new MainActivity();a.finiteGate.requestSync();a.renderer.onDrawFrame(null);check(a.shown.slate==4&&a.shown.amber==0&&a.shown.selected==2&&a.nativeQueries==1);
    for(int i=0;i<100;i++)a.renderer.onDrawFrame(null);check(a.nativeQueries==1);
    a.command(true,0);check(a.crafts==1&&a.shown.slate==2&&a.shown.amber==1&&a.shown.dirty&&a.notice.contains("合成已确认"));
    a.pulse(2);check(a.shown.slate==2&&a.shown.amber==0&&a.notice.contains("扣减 1"));
    a.pulse(2);check(a.renderer.ready&&a.shown.amber==0&&a.notice.contains("库存不足"));
    a.command(false,1);check(a.selects==1&&a.shown.selected==1&&a.notice.contains("选择已确认"));
    a.pulse(2);check(a.shown.slate==1&&a.shown.amber==0);
    a.pulse(3);check(a.shown.slate==1&&a.shown.amber==0&&a.notice.contains("无掉落"));
    a.command(true,0);check(a.crafts==1&&a.shown.slate==1&&a.notice.contains("库存不足"));
    check(!a.renderer.saveConfirmed(false,false)&&a.saves==0);check(a.renderer.saveConfirmed(true,false)&&a.saves==1&&!a.shown.dirty);
    a.pulse(2);check(a.shown.slate==0&&a.shown.dirty);
    a.saveResult=12;check(!a.renderer.saveConfirmed(true,false)&&a.saves==2&&a.shown.needsReopen&&a.shown.dirty);
    check(!a.renderer.saveConfirmed(true,false)&&a.saves==2);a.command(true,0);check(a.crafts==1&&a.shown.needsReopen);
    a.reloadResult=5;a.renderer.load(true);check(a.reloads==1&&a.shown.needsReopen&&a.shown.slate==0);
    a.reloadResult=0;a.renderer.load(true);check(a.reloads==2&&a.shown.slate==1&&a.shown.amber==0&&a.shown.selected==2&&!a.shown.needsReopen&&!a.shown.dirty);
    long stale=a.finiteGate.beginCommand();a.finiteGate.requestSync();a.renderer.finiteCommand(stale,true,0);check(a.crafts==1);
    a.timingActive=false;a.command(false,1);check(a.selects==1&&!a.finiteGate.pending());a.timingActive=true;
    a.actual=0;check(!a.renderer.saveConfirmed(true,false)&&a.saves==2);a.renderer.load(true);check(a.reloads==2);a.command(true,0);check(a.crafts==1);
    a.requestMenu();a.view.run();check(a.returns==0&&!a.leaving&&a.saves==2);
    a.actual=4;a.saveResult=0;a.view.fail=true;a.requestMenu();check(!a.leaving&&a.returns==0&&a.saves==2);
    a.view.fail=false;a.requestMenu();a.view.run();check(a.returns==1&&a.saves==3);
    System.out.println("PASS "+checks+" actual finite GL craft/select/placement/no-stock/save/reload/failure/menu route assertions; idle getter suppressed");
 }
}
'''
with tempfile.TemporaryDirectory() as td:
 p=Path(td);f=p/'MainActivity.java';f.write_text(fixture,encoding='utf8')
 compiler=[shutil.which('javac')] if shutil.which('javac') else ['java','-m','jdk.compiler/com.sun.tools.javac.Main']
 subprocess.run(compiler+['-encoding','UTF-8','-d',str(p),str(f),str(root/'tests/FiniteContractTest.java')]+[str(src/n) for n in ('FiniteDemoContract.java','FiniteInventoryGate.java','WorldSlotContract.java','WorldSlotGate.java','WorldBackup.java','FrameTiming.java','CallbackPacer.java','SustainedTiming.java')],check=True)
 subprocess.run(['java','-cp',str(p),'io.opencore.voxelpreview.FiniteContractTest'],check=True)
 subprocess.run(['java','-cp',str(p),'io.opencore.voxelpreview.MainActivity'],check=True)
