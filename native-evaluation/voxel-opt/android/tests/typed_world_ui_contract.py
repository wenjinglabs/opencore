#!/usr/bin/env python3
"""Host contract for actual production Java status/material and extracted save/reload/menu code.
Native JNI/EGL integration is tested separately; fake native return codes here exercise
all failure routes and ensure a typed slot never reaches VXL1 file methods.
"""
from pathlib import Path
import tempfile,subprocess,shutil
root=Path(__file__).resolve().parents[1];src=root/'src/io/opencore/voxelpreview'
main=(src/'MainActivity.java').read_text(encoding='utf8')
launcher=(src/'LauncherActivity.java').read_text(encoding='utf8')
app=(src/'VoxelApplication.java').read_text(encoding='utf8')
# Verify actual integration entrypoint ordering in addition to real extracted Java behavior.
assert launcher.index('slotGate.authorizeOpen(token)')<launcher.index('startActivity(new Intent(this,MainActivity.class).putExtra')
assert main.index('nativeActivateSlot(filesDirPath,requestedSlot)')<main.index('confirmedActive(requestedSlot,activation,actual)')<main.index('activated=true;ready=true')
assert 'if(requestedSlot==0&&!leaving&&!WORLD_DOCUMENT.suppressAutosave(backupPreparing)&&pendingSustainedExport.isEmpty())' in main
assert 'if(!ready||!sized||leaving||loadingWorld||destroyed)return;' in main
assert 'if(modernSlot()||!canInput()||backupPreparing' in main
assert app.index('WorldBackup.Committed old=null;boolean readOkay=false')<app.index('LauncherActivity.nativeCopyLegacySlot(dir,slot,old.bytes)')
assert 'if(!slotBusy.compareAndSet(false,true))return false;' in app

def method(needle):
    start=main.index(needle);body=main.index('{',start);level=1;i=body+1
    # These specific methods contain no string literals with braces.
    while level:
        if main[i]=='{':level+=1
        elif main[i]=='}':level-=1
        i+=1
    return main[start:i]

fixture=r'''
package io.opencore.voxelpreview;
import java.io.*;
import java.util.*;
public final class SlotUiFixture {
    static int checks;
    static void check(boolean ok){if(!ok)throw new AssertionError("check "+checks);checks++;}
    int requestedSlot=1, actual=1, nativeResult=0, saves,reloads,legacyCalls,returns;
    boolean activated=true,ready=true,sized=true,resumed=true,destroyed,leaving,loadingWorld,backupPreparing,autoSaveBlocked;
    long lastFrame;String loadNotice,status,filesDirPath="/private/files";final FiniteInventoryGate finiteGate=new FiniteInventoryGate();
    final SlotUiFixture renderer=this;
    final FakeFile worldFile=new FakeFile();
    final FakeInput input=new FakeInput();
    final FakeDocument WORLD_DOCUMENT=new FakeDocument();
    final FakeView view=new FakeView();
    static final class FakeDocument {boolean busy(){return false;}}
    static final class FakeInput {void clear(){}}
    static final class FakeView {Runnable pending;void queueEvent(Runnable r){if(pending!=null)throw new AssertionError("queued twice");pending=r;}void run(){Runnable r=pending;pending=null;r.run();}}
    static final class FakeFile {
        FileOutputStream startWrite(){throw new AssertionError("typed passed legacy write");}
        void finishWrite(FileOutputStream s){throw new AssertionError("typed passed legacy finish");}
        void failWrite(FileOutputStream s){throw new AssertionError("typed passed legacy failure");}
        File getBaseFile(){throw new AssertionError("typed passed legacy load");}
    }
    static final class AlertDialog {interface Click{void call(Object d,int w);}static final class Builder {
        Builder(Object activity){}Builder setTitle(String s){return this;}Builder setMessage(String s){return this;}
        Builder setNegativeButton(String s,Click c){return this;}Builder setPositiveButton(String s,Click c){return this;}void show(){}
    }}
    static final class Toast {static final int LENGTH_LONG=1,LENGTH_SHORT=0;static Toast makeText(Object o,String t,int len){return new Toast();}void show(){}}
    boolean isFinishing(){return false;}boolean typedSlot(){return WorldSlotGate.typedSlot(requestedSlot);}boolean finiteSlot(){return requestedSlot==4;}
    void returnToLauncher(){returns++;}void updateWorldButtons(){}void renderMaterial(){}void invalidateTiming(){}void requestMaterialSync(){}
    void runOnUiThread(Runnable r){r.run();}void showStatus(String text,boolean usable){status=text;}
    int nativeActiveSlot(){return actual;}int nativeSaveTypedSlot(String dir,int requested){check(dir.equals(filesDirPath)&&requested==requestedSlot);saves++;return nativeResult;}
    int nativeReloadTypedSlot(String dir,int requested){check(dir.equals(filesDirPath)&&requested==requestedSlot);reloads++;return nativeResult;}
    FiniteDemoContract.Info readFiniteNative(){throw new AssertionError("typed routed to finite read");}int nativeSaveFiniteDemo(){throw new AssertionError("typed routed to finite save");}int nativeReloadFiniteDemo(boolean yes){throw new AssertionError("typed routed to finite reload");}void publishFiniteState(FiniteDemoContract.Info i,String s){throw new AssertionError("typed routed to finite publish");}
    byte[] nativeSave(){legacyCalls++;throw new AssertionError("typed reached nativeSave");}
    boolean nativeLoad(byte[] b){legacyCalls++;throw new AssertionError("typed reached nativeLoad");}
    byte[] readSnapshot(){throw new AssertionError("typed reached readSnapshot");}
    public static void main(String[] args){
        for(int i=-2;i<=6;i++)for(int j=-2;j<=6;j++)for(int k=-2;k<=6;k++)for(boolean copy:new boolean[]{false,true}){
            int[] nativeCodes={i,j,k};WorldSlotContract.ListResult r=WorldSlotContract.checkedList(nativeCodes,copy);
            boolean okay=i>=0&&i<=4&&j>=0&&j<=4&&k>=0&&k<=4;check((r!=null)==okay);
            if(okay){
                WorldSlotGate g=new WorldSlotGate();g.beginVisit();check(g.finishRefresh(g.beginRefresh(),r.gate));
                check(r.gate.legacyCopyEligible==copy);
                for(int slot=1;slot<=3;slot++){
                    int v=nativeCodes[slot-1];check(r.code(slot)==v);
                    check(g.canOpen(slot)==(v==1));check(g.propose(WorldSlotGate.Action.CREATE,slot)!=null==(v==0));
                    check(g.propose(WorldSlotGate.Action.DUPLICATE,slot)!=null==(v==0&&copy));
                }
                nativeCodes[0]=99;check(r.code(1)==i);
            }
        }
        for(int[] bad:new int[][]{null,{}, {0},{0,0},{0,0,0,0}})check(WorldSlotContract.checkedList(bad,true)==null);
        for(int req=-2;req<=5;req++)for(int status=-1;status<=11;status++)for(int actual=-2;actual<=5;actual++)
            check(WorldSlotContract.confirmedActive(req,status,actual)==(req>=0&&req<=4&&status==0&&req==actual));
        for(int id=-1;id<=8;id++)for(boolean typed:new boolean[]{false,true}){
            check(CreativeMaterials.valid(id,typed)==(id>=1&&id<=(typed?7:6)));
            for(int actual=-1;actual<=8;actual++)for(boolean setter:new boolean[]{false,true})
                check(CreativeMaterials.selectionConfirmed(id,setter,actual,typed)==(id>=1&&id<=(typed?7:6)&&setter&&id==actual));
        }
        check(CreativeMaterials.rgb(7,true)==0xe68d2f&&CreativeMaterials.label(7,true).equals("琥珀瓦"));
        check(CreativeMaterials.rgb(7,false)==0&&CreativeMaterials.confirmed(7,false)==0);
        for(int slot=1;slot<=3;slot++)for(int status=-1;status<=12;status++){
            SlotUiFixture f=new SlotUiFixture();f.requestedSlot=f.actual=slot;f.nativeResult=status;
            check(!f.saveConfirmed(false,false)&&f.saves==0);f.load(false);check(f.reloads==0);
            check(f.saveConfirmed(true,false)==(status==0));check(f.saves==1);
            f.load(true);check(f.reloads==1&&f.legacyCalls==0);
            f.requestMenu();check(f.leaving&&f.view.pending!=null&&f.returns==0);f.view.run();
            check(f.saves==2&&f.returns==(status==0?1:0));if(status!=0)check(!f.leaving);
            SlotUiFixture paused=new SlotUiFixture();paused.requestedSlot=paused.actual=slot;paused.nativeResult=status;
            paused.requestMenu();paused.resumed=false;paused.view.run();check(paused.returns==0&&!paused.leaving);
            SlotUiFixture wrong=new SlotUiFixture();wrong.requestedSlot=slot;wrong.actual=0;
            check(!wrong.saveConfirmed(true,false)&&wrong.saves==0);wrong.load(true);check(wrong.reloads==0);
            wrong.requestMenu();wrong.view.run();check(wrong.returns==0&&wrong.saves==0&&wrong.legacyCalls==0);
        }
        SlotUiFixture invalidOld=new SlotUiFixture();invalidOld.actual=invalidOld.requestedSlot=0;
        invalidOld.autoSaveBlocked=true;check(!invalidOld.saveConfirmed(false,false)&&!invalidOld.saveConfirmed(true,false)&&invalidOld.legacyCalls==0);
        System.out.println("PASS "+checks+" production typed slot status/activation/palette/save/reload/menu assertions");
    }
'''
# Native/Android methods above stub only platform boundary; tested production methods are verbatim.
fixture += '\n'.join(method(x) for x in ('private boolean activeConfirmed()', 'boolean saveConfirmed(boolean manual,boolean allowBadLegacy)', 'private void load(boolean manual)', 'private void requestMenu()'))+'\n}'
with tempfile.TemporaryDirectory() as td:
    t=Path(td);f=t/'SlotUiFixture.java';f.write_text(fixture,encoding='utf8')
    compiler=[shutil.which('javac')] if shutil.which('javac') else ['java','-m','jdk.compiler/com.sun.tools.javac.Main']
    subprocess.run(compiler+['-encoding','UTF-8','-d',str(t),str(f)]+[str(src/n) for n in ('WorldSlotContract.java','WorldSlotGate.java','CreativeMaterials.java','WorldBackup.java','FiniteDemoContract.java','FiniteInventoryGate.java')],check=True)
    subprocess.run(['java','-cp',str(t),'io.opencore.voxelpreview.SlotUiFixture'],check=True)
