#!/usr/bin/env python3
"""Run actual production models/report and verbatim GameRenderer route on host platform stubs."""
from pathlib import Path
import shutil,tempfile,subprocess,json
root=Path(__file__).resolve().parents[1];src=root/'src/io/opencore/voxelpreview'
main=(src/'MainActivity.java').read_text(encoding='utf8');app=(src/'VoxelApplication.java').read_text(encoding='utf8')
assert 'durations.check(ids[0])' in main and 'resources.setChecked(false)' in main
assert 'if(hasFocus){if(finiteSlot()&&!finiteGate.pending()&&!finiteKnown())requestFiniteSync();maybeDispatchSustained();}' in main
assert main.index('if(!active)interruptSustained(')<main.index('timingActive=active;invalidateTiming(null,false)')
assert 'voxelApp().abandonSustained(sustainedOwner);' in main
assert 'if(sustained!=null)observeSustained(now,timingEpoch.get(),eligible&&timingActive,sample,wallDelta,cpuDelta)' in main
assert 'final boolean sample=active&&timings.begin(now)' in main
assert 'view.postDelayed(this,10_000L)' in main and 'resourceAllowed(token)' in app
assert 'sustainedResources.shouldRead(ticket,now)' in app and 'android.os.Debug.getPss()' in app
assert 'stopResourceTicks(token);updateSustainedControls();' in main and 'pendingSustainedExport.isEmpty())view.queueEvent(() -> renderer.save(false))' in main
assert 'if(request==SUSTAINED_EXPORT)' in main and 'SustainedReport.encode(version,record.timing,record.resources)' in main
assert 'ACTION_CREATE_DOCUMENT' in main and 'opencore-voxel-sustained.json' in main
assert 'android.permission.INTERNET' not in (root/'AndroidManifest.xml').read_text()

def method(needle):
 start=main.index(needle);i=main.index('{',start)+1;level=1
 while level:
  if main[i]=='{':level+=1
  elif main[i]=='}':level-=1
  i+=1
 return main[start:i]

fixture=r'''
package io.opencore.voxelpreview;
import java.util.concurrent.atomic.AtomicLong;
import io.opencore.voxelpreview.SustainedTiming.*;
final class MainActivity {
 static int checks;
 static void check(boolean ok){if(!ok)throw new AssertionError("route check "+checks);checks++;}
 static final long S=SustainedTiming.SECOND;
 static final class SystemClock {static long now;static int reads;static long elapsedRealtimeNanos(){return now+1000L*reads++;}static void at(long t){now=t;reads=0;}}
 static final class Toast {static final int LENGTH_SHORT=0;static Toast makeText(Object a,String b,int c){return new Toast();}void show(){}}
 interface GL10{}
 final Object sustainedOwner=new Object();final AtomicLong worldEpoch=new AtomicLong(1),timingEpoch=new AtomicLong(4);
 final VoxelApplication application=new VoxelApplication();final GameRenderer renderer=new GameRenderer();
 boolean destroyed,resumed=true,leaving,loadingWorld,timingActive=true;
 int requestedSlot=0,callbackTarget=30;boolean nativeActive=true;
 static final int ACTION_PLACE=2,ACTION_REMOVE=1;final FiniteInventoryGate finiteGate=new FiniteInventoryGate();
 int nextNativeStatus=0,resourceStarts,updates;long cpuClock;
 final FakeLabel sustainedStatus=new FakeLabel();final FakeInput input=new FakeInput();final FakeMaterials materialGate=new FakeMaterials();
 static final class FakeLabel{void setText(String s){}}
 static final class FakeInput{void consume(float[] a,int[] b){}}
 static final class FakeMaterials{long pollSync(){return 0;}}
 VoxelApplication voxelApp(){return application;}boolean typedSlot(){return WorldSlotGate.typedSlot(requestedSlot);}boolean finiteSlot(){return requestedSlot==4;}
 void publishFinite(FiniteInventoryGate.Publication p){if(p!=null)finiteGate.accept(p);}
 void runOnUiThread(Runnable r){r.run();}void updateSustainedControls(){updates++;}
 void startResourceTicks(SustainedRunGate.Token t){if(t.resources)resourceStarts++;}void stopResourceTicks(SustainedRunGate.Token token){}
 int nativeFrame(float dt,float a,float b,float c,float d,int actions){return nextNativeStatus;}
 void showStatus(String text,boolean usable){}
 void invalidateTiming(Reason reason,boolean cancelArmed){
   application.sustainedGate.interrupt(sustainedOwner,SystemClock.elapsedRealtimeNanos(),reason,cancelArmed);
   timingEpoch.incrementAndGet();
 }
 final class GameRenderer {
   boolean ready=true,sized=true,packed,cpuTimerAvailable=true;int surfaceWidth=1280,surfaceHeight=720;
   long lastFrame,seenTimingEpoch=-1,sustainedStartNs;
   final float[] controls=new float[4];final int[] action=new int[1];final FrameTiming timings=new FrameTiming();
   SustainedTiming sustained;SustainedRunGate.Token sustainedToken;FiniteDemoContract.Info lastFiniteNative;
   FiniteDemoContract.Info readFiniteNative(){throw new AssertionError("idle finite getter");}
   boolean activeConfirmed(){return nativeActive;}
   long threadCpuTime(){return cpuClock+=500;}
   void maybePublishTiming(long now,long epoch){}void sampleStats(long now){}void syncMaterial(long token){}
'''
fixture+='\n'.join(method(n) for n in ('void startSustained(SustainedRunGate.Token token,long dispatchEpoch)','private void cancelSustainedStart(SustainedRunGate.Token token)','void stopSustained(SustainedRunGate.Token token)','void finishInterruptedSustained(SustainedRunGate.Token token)','private void finishSustainedIfTerminal(SustainedRunGate.Token token)','private void observeSustained(long now,long currentEpoch,boolean eligible,boolean sampled,long wallNs,long cpuNs)','public void onDrawFrame(GL10 gl)'))
fixture+=r'''
 }
 SustainedRunGate.Token dispatch(int target,boolean resource){
    SustainedRunGate.Token token=application.sustainedGate.arm(sustainedOwner,target,resource,requestedSlot,callbackTarget,renderer.packed,worldEpoch.get());
    check(token!=null&&application.sustainedGate.dispatch(token));return token;
 }
 SustainedRunGate.Token start(int target,boolean resource,long now){
    SystemClock.at(now);SustainedRunGate.Token t=dispatch(target,resource);renderer.startSustained(t,timingEpoch.get());return t;
 }
 void draws(long start,int count){for(int i=0;i<count;i++){SystemClock.at(start+i*10_000_000L);renderer.onDrawFrame(null);}}
 static void invalid(SustainedRunGate.Terminal t,Reason reason){check(t!=null&&!t.timing.valid&&t.timing.reason==reason&&t.timing.wall==null&&t.resources==null);}
 public static void main(String[] args){
    long start=S*5;
    MainActivity a=new MainActivity();SustainedRunGate.Token t=a.start(30,false,start);check(t.phase==SustainedRunGate.Phase.RUNNING&&a.resourceStarts==0);
    a.draws(start,3000);SystemClock.at(start+30*S);a.renderer.onDrawFrame(null);
    SustainedRunGate.Terminal completed=a.application.sustainedGate.latest();check(completed!=null&&completed.timing.valid&&completed.timing.reason==Reason.TARGET_REACHED);
    check(completed.timing.wall.count==750&&completed.timing.cpu.count==750&&completed.timing.wall.min==1000&&completed.timing.cpu.min==500&&completed.timing.interval.min==10_000_000L&&completed.resources==null);
    check(a.application.sustainedGate.current()==null&&a.renderer.sustained==null);
    // Actual typed scope and resource window opt-in; same start/stop methods.
    a.requestedSlot=2;t=a.start(120,true,start+40*S);check(t.phase==SustainedRunGate.Phase.RUNNING&&a.resourceStarts==1);
    Object id=a.application.sustainedGate.resourceIdentity(t);ResourceWindow.Ticket ticket=a.application.resources.request(id,start+40*S);check(ticket!=null&&a.application.resources.shouldRead(ticket,start+40*S));
    check(a.application.resources.complete(ticket,start+41*S,2,123));
    a.draws(start+40*S,3100);SystemClock.at(start+71*S);check(a.application.sustainedGate.requestStop(t));a.renderer.stopSustained(t);
    completed=a.application.sustainedGate.latest();check(completed.timing.valid&&completed.timing.reason==Reason.USER_STOPPED&&completed.timing.scope.storage==Storage.TYPED_VXS2&&completed.timing.scope.renderer==Renderer.TYPED_BASELINE&&completed.resources.pssCount==1);
    // Stop before thirty seconds yields invalid and no metrics.
    t=a.start(60,false,start+100*S);a.draws(start+100*S,50);check(a.application.sustainedGate.requestStop(t));SystemClock.at(start+102*S);a.renderer.stopSustained(t);invalid(a.application.sustainedGate.latest(),Reason.TOO_SHORT);
    // GL/native activation mismatch cannot start, leaving latest terminal unchanged.
    SustainedRunGate.Terminal previous=a.application.sustainedGate.latest();a.nativeActive=false;t=a.start(30,false,start+110*S);check(t.phase==SustainedRunGate.Phase.CANCELLED&&a.application.sustainedGate.latest()==previous);a.nativeActive=true;
    // Stale dispatched start after focus change must not run.
    t=a.dispatch(30,false);a.application.sustainedGate.interrupt(a.sustainedOwner,start+111*S,Reason.FOCUS_LOST,false);a.renderer.startSustained(t,a.timingEpoch.get());check(a.renderer.sustained==null&&a.application.sustainedGate.current()==null);
    t=a.start(30,true,start+120*S);a.draws(start+120*S,70);SystemClock.at(start+121*S);a.invalidateTiming(Reason.FOCUS_LOST,false);a.renderer.onDrawFrame(null);invalid(a.application.sustainedGate.latest(),Reason.FOCUS_LOST);
    // A pause can reserve and publish invalid without waiting for GL; old model is discarded before new explicit start.
    t=a.start(30,false,start+130*S);a.draws(start+130*S,70);a.application.sustainedGate.interrupt(a.sustainedOwner,start+131*S,Reason.INTERRUPTED,true);
    Result abandoned=a.application.sustainedGate.reserveAbandon(t,start+131*S);check(a.application.finishSustained(t,abandoned));invalid(a.application.sustainedGate.latest(),Reason.INTERRUPTED);
    SustainedRunGate.Token old=t;t=a.start(30,false,start+140*S);check(t.phase==SustainedRunGate.Phase.RUNNING);a.renderer.finishInterruptedSustained(old);check(a.renderer.sustainedToken==t);
    a.draws(start+140*S,10);a.nextNativeStatus=8;SystemClock.at(start+141*S);a.renderer.onDrawFrame(null);a.renderer.finishInterruptedSustained(t);invalid(a.application.sustainedGate.latest(),Reason.FRAME_FAILED);
    MainActivity finite=new MainActivity();finite.requestedSlot=4;SustainedRunGate.Token f=finite.start(30,false,start);check(f.phase==SustainedRunGate.Phase.RUNNING);finite.draws(start,3000);SystemClock.at(start+30*S);finite.renderer.onDrawFrame(null);
    SustainedRunGate.Terminal fr=finite.application.sustainedGate.latest();check(fr.timing.valid&&fr.timing.scope.storage==Storage.FINITE_NWP1&&fr.timing.scope.renderer==Renderer.FINITE_BASELINE);
    System.out.println("PASS "+checks+" actual GL route/start/stop/focus/native failure/typed resource/abandon/finite scope assertions");
    System.out.println(SustainedReport.encode("0.15.0",completed.timing,completed.resources));
    System.out.println(SustainedReport.encode("0.15.0",a.application.sustainedGate.latest().timing,null));
    System.out.println(SustainedReport.encode("0.15.0",fr.timing,null));
 }
}
final class VoxelApplication {
 final SustainedRunGate sustainedGate=new SustainedRunGate();final ResourceWindow resources=new ResourceWindow();
 boolean beginSustainedResources(Object id,long start,long end,boolean opt){return resources.begin(id,start,end,opt);}
 void cancelSustainedResources(Object id){resources.close(id,false,-1);}
 boolean finishSustained(SustainedRunGate.Token token,SustainedTiming.Result reserved){if(reserved==null)return false;return sustainedGate.publish(token,reserved,resources.close(reserved.runIdentity,reserved.valid,reserved.endNs));}
}
'''
with tempfile.TemporaryDirectory() as td:
 p=Path(td);f=p/'MainActivity.java';f.write_text(fixture,encoding='utf8')
 compiler=[shutil.which('javac')] if shutil.which('javac') else ['java','-m','jdk.compiler/com.sun.tools.javac.Main']
 subprocess.run(compiler+['-encoding','UTF-8','-d',str(p),str(f),str(root/'tests/SustainedTimingTest.java'),str(root/'tests/SustainedRunGateTest.java')]+[str(src/n) for n in ('SustainedTiming.java','ResourceWindow.java','SustainedReport.java','SustainedRunGate.java','WorldSlotGate.java','FiniteDemoContract.java','FiniteInventoryGate.java','FrameTiming.java','CallbackPacer.java')],check=True)
 subprocess.run(['java','-cp',str(p),'io.opencore.voxelpreview.SustainedTimingTest'],check=True)
 subprocess.run(['java','-cp',str(p),'io.opencore.voxelpreview.SustainedRunGateTest'],check=True)
 lines=subprocess.check_output(['java','-cp',str(p),'io.opencore.voxelpreview.MainActivity'],text=True).splitlines()
 print(lines[0]);a,b,c=map(json.loads,lines[1:]);assert a['report_valid'] and a['scope']['world_storage']=='typed_vxs2' and a['resource_observations']['max_observed_process_pss_kib']==123
 assert not b['report_valid'] and b['reason']=='frame_failed' and b['timing'] is None and b['resource_observations'] is None
 assert a['report_schema_version']==b['report_schema_version']==c['report_schema_version']==2 and c['report_valid'] and c['scope']['world_storage']=='finite_nwp1' and c['scope']['renderer_path']=='finite_baseline'
 print('PASS production manual sustained JSON valid and invalid terminal route')
