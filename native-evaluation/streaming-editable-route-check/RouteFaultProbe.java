// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;
import static io.opencore.voxelpreview.EditableHostEgl.*;
import static io.opencore.voxelpreview.EditableNativeContract.*;
/** Actual native route under deterministic Java transport faults. No
 * production UI or native source changes; only unavailable Info result
 * injected after real successful native operation, never fake success. */
public class RouteFaultProbe{
 static int checks;static void ok(boolean b,String s){checks++;if(!b)throw new AssertionError(s);}
 static void eq(long a,long b,String s){ok(a==b,s+" actual="+a+" expected="+b);}
 static class API implements Api{
  final Context ctx;boolean loseAfterOpen,loseAfterEdit,loseAfterSave,dropNextInfo;int openCalls,createCalls;volatile CountDownLatch enteredFrame,allowFrame,enteredInfo,allowInfo;
  API(Path dir){ctx=new Context(dir.toFile());}
  public long open(boolean create,int x,int z){openCalls++;long v=nativeEditableOpen(ctx,create,x,z);if(loseAfterOpen&&v>0){loseAfterOpen=false;dropNextInfo=true;}return v;}
  public int create(long s,long g){createCalls++;return nativeEditableRendererCreate(s,g);}
  public int frame(long s,long g,float dt,float x,float z,float yaw,float pitch,boolean j,int w,int h){
   CountDownLatch entered=enteredFrame,allow=allowFrame;
   if(entered!=null&&allow!=null){enteredFrame=null;allowFrame=null;entered.countDown();try{if(!allow.await(10,TimeUnit.SECONDS))return INTERNAL;}catch(InterruptedException no){Thread.currentThread().interrupt();return INTERNAL;}}
   return nativeEditableFrame(s,g,dt,x,z,yaw,pitch,j,w,h);
  }
  public int select(long s,long g,int m){return nativeEditableSelect(s,g,m);}
  public int edit(long s,long g,long r,long o,long w,int a){int v=nativeEditableEdit(s,g,r,o,w,a);if(loseAfterEdit&&v==OK){loseAfterEdit=false;dropNextInfo=true;}return v;}
  public int move(long s,long g,long r,long o,long w,int x,int z,int m){return nativeEditableMove(s,g,r,o,w,x,z,m);}
  public int save(long s,long g,long r,long o,byte[] d){int v=nativeEditableSave(s,g,r,o,d);if(loseAfterSave&&v==OK){loseAfterSave=false;dropNextInfo=true;}return v;}
  public int reconcile(long s,long g,long r,long o){return nativeEditableReconcile(s,g,r,o);}
  public int discard(long s,long g,long r,long o,boolean c,int x,int z){return nativeEditableDiscardReopen(s,g,r,o,c,x,z);}
  public int release(long s,long g){return nativeEditableRelease(s,g);}
  public int contextLost(long s,long g){return nativeEditableContextLost(s,g);}
  public int close(long s,long r,long o){return nativeEditableClose(s,r,o);}
  public long prepareAbandon(long s,long r,long o){return nativeEditablePrepareAbandon(s,r,o);}
  public int abandon(long s,long t,boolean c){return nativeEditableAbandon(s,t,c);}
  public long[] info(long s){
   CountDownLatch entered=enteredInfo,allow=allowInfo;
   if(entered!=null&&allow!=null){enteredInfo=null;allowInfo=null;entered.countDown();try{if(!allow.await(10,TimeUnit.SECONDS))return null;}catch(InterruptedException no){Thread.currentThread().interrupt();return null;}}
   if(dropNextInfo){dropNextInfo=false;return null;}return nativeEditableInfo(s);
  }
 }
 static class Worker implements AutoCloseable{
  final ExecutorService q=Executors.newSingleThreadExecutor();
  final EditableRoute route;final EditableRoute.Context c;
  Worker(EditableRoute route)throws Exception{this.route=route;route.allowAttach();c=call(()->{ok(create(0),"actual EGL create");var c=route.attachContext();ok(c!=null&&c.ready,"actual route attach");ok(route.resize(c,160,120),"actual route resize");return c;});}
  <T>T call(Callable<T> a)throws Exception{return q.submit(a).get(15,TimeUnit.SECONDS);}
  void draw(float yaw,float pitch)throws Exception{call(()->{eq(route.frame(c,0,0,0,yaw,pitch,false,true),OK,"route actual fresh frame");return null;});}
  EditableRoute.Result act(EditableRoute.Command cmd,int value,int x,int z,EditableRoute.Consent consent)throws Exception{
   var req=route.prepare(cmd,c,value,x,z,consent);ok(req!=null,"route prepared "+cmd);return call(()->route.execute(req));
  }
  void pause()throws Exception{
   var old=route.pause();ok(old==c,"retire exact route context");call(()->{ok(route.releaseGl(old),"route owning release");ok(destroy(0),"actual EGL destroyed");return null;});
   route.knownStopped(old);ok(route.parkWorker(),"park exact inactive state");
  }
  public void close()throws Exception{q.shutdown();ok(q.awaitTermination(15,TimeUnit.SECONDS),"worker terminated");}
 }
 static void mainRun(Path p)throws Exception{
  Files.createDirectories(p);Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxrwx--x"));
  API api=new API(p);EditableRoute route=new EditableRoute(api);
  api.loseAfterOpen=true;eq(route.openWorker(true,-1,-1),INTERNAL,"positive actual lease with first Info unavailable");route.foreground(true);
  long s=route.session();ok(s>0&&route.needsOpenRefresh()&&route.info()==null&&api.openCalls==1,"exact held lease awaits explicit read-only initial proof");
  Path primary=p.resolve("opencore-swd-private-v1/streaming-world-delta-v1/world.swd1");byte[] old=Files.readAllBytes(primary);
  eq(route.openWorker(true,-1,-1),BAD_INPUT,"never create/reopen another native lease");
  api.dropNextInfo=true;ok(!route.refreshOpen()&&route.needsOpenRefresh(),"transient retry still unavailable, exact lease retained");
  ok(route.refreshOpen()&&!route.needsOpenRefresh()&&route.info().session==s&&route.info().spawn(-1,-1)&&route.info().live==1&&api.openCalls==1,"explicit exact initial positive lease read-only proof");
  ok(Arrays.equals(old,Files.readAllBytes(primary)),"no extra create/save/open");
  // A transient before-attach Info fault must not become permanent
  // authority fault or issue a native renderer create. EGL is destroyed
  // before a later real surface recreation retries attachment.
  ok(create(0),"actual preattach test EGL");api.dropNextInfo=true;
  ok(route.attachContext()==null&&!route.authorityFault()&&api.createCalls==0&&route.context()==null,"transient preattach read refuses without native attach");
  eq(nativeEditableInfo(s)[2],0,"pre-attach failure leaves native inactive");ok(destroy(0),"actual failed preattach EGL destroyed");
  ok(route.canResumeParked(),"explicit reattach remains retryable");
  // Real EGL onSurfaceCreated enters a delayed pre-reservation read, then
  // UI pause revokes attach before actual native renderer create. No
  // late callback may issue attach after foreground retirement.
  CountDownLatch infoEntered=new CountDownLatch(1),infoAllow=new CountDownLatch(1);
  api.enteredInfo=infoEntered;api.allowInfo=infoAllow;
  ExecutorService late=Executors.newSingleThreadExecutor();
  try{
   route.allowAttach();
   Future<EditableRoute.Context> attach=late.submit(()->{ok(create(0),"actual delayed onSurfaceCreated EGL");try{return route.attachContext();}finally{ok(destroy(0),"actual late EGL destroy");}});
   ok(infoEntered.await(10,TimeUnit.SECONDS),"pre-reservation Info entered");
   route.pause();
   try{ok(!route.parkWorker(),"cannot park while native owner read in flight");}finally{infoAllow.countDown();}
   ok(attach.get(10,TimeUnit.SECONDS)==null&&api.createCalls==0&&nativeEditableInfo(s)[2]==0,"pause revoked late pre-reservation native attach");
   ok(route.parkWorker(),"actual inactive state parked after late context teardown");
   // A second stale callbacks's actual new context without explicit
   // user surface start/resume cannot attach despite native gen0.
   Future<EditableRoute.Context> stale=late.submit(()->{ok(create(0),"actual stale callback EGL");try{return route.attachContext();}finally{ok(destroy(0),"actual stale callback EGL destroy");}});
   ok(stale.get(10,TimeUnit.SECONDS)==null&&api.createCalls==0,"stale attach without allowAttach refused");
  }finally{infoAllow.countDown();late.shutdown();ok(late.awaitTermination(15,TimeUnit.SECONDS),"late worker exit");}
  route.foreground(true);
  try(var gl=new Worker(route)){
   gl.draw(0,0);gl.draw(0,.5f);ok(route.canEdit(gl.c),"fresh frame enables explicit action");
   var sel=gl.act(EditableRoute.Command.SELECT,7,0,0,null);ok(sel.confirmed&&sel.status==OK,"select confirmed");
   gl.draw(0,0);api.loseAfterEdit=true;
   var edit=gl.act(EditableRoute.Command.EDIT,PLACE,0,0,null);
   ok(!edit.confirmed&&route.uncertain(),"actual native success with missing after report is unknown");
   long[] actual=nativeEditableInfo(s);eq(actual[5],2,"actual edit already committed");eq(actual[6],1,"still dirty");ok(Arrays.equals(old,Files.readAllBytes(primary)),"no write");
   ok(!route.canDraw(gl.c)&&!route.canEdit(gl.c),"unknown suppresses commands");
   gl.pause();
  }
  ok(route.uncertain(),"unknown retained across actual release");
  ok(route.refreshUnknown(),"exact changed success-after-retire must reconcile by same lease,last generation,op/revision/receipt");
  ok(!route.uncertain()&&route.info().live==2&&route.info().dirty&&route.info().gen==0,"reconciled actual dirty");
  route.foreground(true);
  // Modal consent must be bound to exact foreground epoch and target,
  // not just logically identical CPU state. Native remains dirty.
  var consumed=route.consent(EditableRoute.Command.DISCARD,-1,-1);ok(consumed!=null,"explicit discard modal");
  var canceled=route.prepare(EditableRoute.Command.DISCARD,null,0,-1,-1,consumed);ok(canceled!=null,"ticket consumed when command prepared");route.cancel(canceled);
  ok(route.prepare(EditableRoute.Command.DISCARD,null,0,-1,-1,consumed)==null,"canceled command cannot reuse consumed confirmation");
  var beforeConsent=route.consent(EditableRoute.Command.DISCARD,-1,-1);ok(beforeConsent!=null,"explicit discard modal");
  ok(route.prepare(EditableRoute.Command.DISCARD,null,0,0,-1,beforeConsent)==null,"wrong target modal refuses");
  route.foreground(false);route.foreground(true);
  ok(route.prepare(EditableRoute.Command.DISCARD,null,0,-1,-1,beforeConsent)==null,"old foreground consent refuses");
  ok(route.info().dirty&&Arrays.equals(old,Files.readAllBytes(primary)),"stale consent no disk/world mutation");
  // Native call in progress when UI pauses. A queue timeout is not
  // authority to declare EGL lost or dispatch another owner.
  try(var gl=new Worker(route)){
   gl.draw(0,0);
   CountDownLatch entered=new CountDownLatch(1),allow=new CountDownLatch(1);api.enteredFrame=entered;api.allowFrame=allow;
   Future<Integer> delayed=gl.q.submit(()->route.frame(gl.c,.05f,.1f,.2f,0,0,false,true));ok(entered.await(10,TimeUnit.SECONDS),"actual route frame blocked for test");
   var retiring=route.pause();ok(retiring==gl.c,"route marks old context retired");
   try{
    try{delayed.get(2,TimeUnit.MILLISECONDS);throw new AssertionError("unexpected completion");}catch(TimeoutException expected){checks++;}
    ok(!route.parkWorker()&&!route.canResumeParked(),"timeout cannot retire actual owner or allow new context");
    ok(!route.requestClose(),"dirty cannot close during pause");
   }finally{allow.countDown();}
   eq(delayed.get(10,TimeUnit.SECONDS),SKIP,"completed old frame not shown in new epoch");
   gl.call(()->{ok(route.releaseGl(retiring),"drained actual owner release");ok(destroy(0),"actual EGL context destroyed");return null;});
   route.knownStopped(retiring);ok(route.parkWorker()&&route.canResumeParked(),"known actual inactive parked");
  }
  long[] pausedActual=nativeEditableInfo(s);ok(route.info().samePose(EditableNativeContract.checked(pausedActual,s)),"pose actual after in-flight old frame retained, no rollback claim");
  ok(route.info().dirty&&Arrays.equals(old,Files.readAllBytes(primary)),"no implicit save after queue timeout");
  route.foreground(true);
  long storedPixel;
  try(var gl=new Worker(route)){
   gl.draw(0,0);storedPixel=gl.call(()->pixelDigest());api.loseAfterSave=true;
   var save=gl.act(EditableRoute.Command.SAVE,0,0,0,null);ok(!save.confirmed&&route.uncertain(),"actual native save success missing post report is unknown");
   long[] actual=nativeEditableInfo(s);eq(actual[5],2,"live2");eq(actual[6],2,"native exact saved2");ok(!Arrays.equals(old,Files.readAllBytes(primary)),"actual authoritative bytes changed");
   gl.pause();
  }
  ok(route.refreshUnknown(),"exact changed save-after-retire must reconcile, not stuck unknown");
  ok(!route.info().dirty&&route.info().live==2&&route.info().saved==2&&route.info().gen==0,"exact saved horizon reconciled");
  route.foreground(true);
  try(var gl=new Worker(route)){
   gl.draw(0,0);eq(gl.call(()->pixelDigest()),storedPixel,"exact saved pixel after second recreation");
   ok(route.requestClose(),"strict clean explicit close request");
   gl.pause();
  }
  ok(route.closeWorker()&&route.closed()&&nativeEditableInfo(s)==null,"strict close completes");
  // Recovery confirmation token cannot survive foreground epoch/new
  // generation. Actual residue remains untouched by explicit abandonment.
  API copy=new API(p);EditableRoute recovery=new EditableRoute(copy);eq(recovery.openWorker(false,-1,-1),OK,"recovery fixture reopen");recovery.foreground(true);
  long s2=recovery.session();byte[] saved=Files.readAllBytes(primary);Path pending=primary.resolveSibling(".world.swd1.pending");
  long token;Info stamp;
  try(var gl=new Worker(recovery)){
   gl.draw(0,0);gl.draw(0,.5f);
   var rm=gl.act(EditableRoute.Command.EDIT,REMOVE,0,0,null);ok(rm.confirmed&&rm.status==OK,"actual dirty ray remove");
   Files.write(pending,saved,StandardOpenOption.CREATE_NEW);Files.setPosixFilePermissions(pending,PosixFilePermissions.fromString("rw-------"));
   var fail=gl.act(EditableRoute.Command.SAVE,0,0,0,null);ok(fail.confirmed&&fail.status==RECOVERY&&recovery.info().blocked!=0,"actual blocked write receipt");
   var consent=recovery.consent(EditableRoute.Command.PREPARE_ABANDON,-1,-1);
   var t=gl.act(EditableRoute.Command.PREPARE_ABANDON,0,-1,-1,consent);ok(t.confirmed&&t.status==OK&&t.token>0,"actual recovery token");
   token=t.token;stamp=recovery.info();
   gl.pause(); // clears modal on lost foreground (not confirmed)
  }
  recovery.foreground(true);
  ok(!recovery.confirmAbandon(token,stamp),"old modal/token after exact pause refused");
  try(var gl=new Worker(recovery)){
   ok(!recovery.confirmAbandon(token,stamp),"old modal/token after new renderer refused");
   var consent=recovery.consent(EditableRoute.Command.PREPARE_ABANDON,-1,-1);
   var t=gl.act(EditableRoute.Command.PREPARE_ABANDON,0,-1,-1,consent);ok(t.confirmed&&t.status==OK&&t.token>0&&t.token!=token,"new exact native recovery token");
   ok(recovery.confirmAbandon(t.token,recovery.info()),"explicit fresh token/consent");
   gl.pause();
  }
  ok(recovery.closeWorker()&&recovery.closed()&&nativeEditableInfo(s2)==null,"confirmed recovery closes volatile lease");
  ok(Arrays.equals(saved,Files.readAllBytes(primary))&&Arrays.equals(saved,Files.readAllBytes(pending)),"actual abandonment leaves primary and residue byte-identical");
  eq(nativeEditableOpen(new Context(p.toFile()),false,-1,-1),RECOVERY,"unresolved reopen still refuses");
  // Clean-close itself can detect a newly obstructed authoritative
  // primary under its lease. Actual native refusal keeps clean memory
  // but latches readback blocked; UI must permit explicit recovery
  // instead of permanent authority fault or false closed status.
  Path closeDir=p.resolveSibling(p.getFileName()+"-close");Files.createDirectory(closeDir);Files.setPosixFilePermissions(closeDir,PosixFilePermissions.fromString("rwxrwx--x"));
  API closeApi=new API(closeDir);EditableRoute cleanClose=new EditableRoute(closeApi);eq(cleanClose.openWorker(true,-1,-1),OK,"separate clean original fixture");
  cleanClose.foreground(true);long s3=cleanClose.session();Path cleanPrimary=closeDir.resolve("opencore-swd-private-v1/streaming-world-delta-v1/world.swd1");byte[] clean=Files.readAllBytes(cleanPrimary);
  ok(cleanClose.requestClose(),"clean close requested");Path cleanPending=cleanPrimary.resolveSibling(".world.swd1.pending");
  Files.write(cleanPending,clean,StandardOpenOption.CREATE_NEW);Files.setPosixFilePermissions(cleanPending,PosixFilePermissions.fromString("rw-------"));
  ok(!cleanClose.closeWorker()&&!cleanClose.closed()&&!cleanClose.authorityFault()&&cleanClose.info().blocked==2&&!cleanClose.info().dirty,"actual clean close readback refusal remains recoverable");
  cleanClose.foreground(true);var cleanConsent=cleanClose.consent(EditableRoute.Command.PREPARE_ABANDON,-1,-1);
  var cleanAction=cleanClose.prepare(EditableRoute.Command.PREPARE_ABANDON,null,0,-1,-1,cleanConsent);ok(cleanAction!=null,"explicit inactive recovery consent");
  var cleanToken=cleanClose.execute(cleanAction);ok(cleanToken.confirmed&&cleanToken.status==OK&&cleanToken.token>0,"fresh clean-close recovery token");
  ok(cleanClose.confirmAbandon(cleanToken.token,cleanClose.info())&&cleanClose.closeWorker()&&nativeEditableInfo(s3)==null,"confirmed actual clean-blocked lease abandonment");
  ok(Arrays.equals(clean,Files.readAllBytes(cleanPrimary))&&Arrays.equals(clean,Files.readAllBytes(cleanPending)),"clean-close recovery no disk mutation");
  System.out.println("PASS actual EditableRoute JNI transport/lifecycle fault checks="+checks+" first-open and preattach report retry, paused late/stale attachment refused, missing after-edit/save reports, exact inactive generation reconciliation, stale modal and timeout refusal, blocked clean close recovery, actual recovery no write");
 }
 public static void main(String[] args)throws Exception{mainRun(Path.of(args[0]));}
}
