// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;
import static io.opencore.voxelpreview.EditableHostEgl.*;
/** Independent host orchestration, NOT Android lifecycle implementation.
 * A trusted context-loss signal only follows successful actual EGL destroy.
 * Never use timeout/queued callback failure as evidence of destruction.
 */
public final class LifecycleStress {
 static int checks;static synchronized void ok(boolean v,String s){checks++;if(!v)throw new AssertionError(s);}
 static void eq(long a,long b,String s){ok(a==b,s+" actual="+a+" expected="+b);}
 static long[] info(long s){
  long[] x=nativeEditableInfo(s);ok(x!=null&&x.length==64&&x[0]==1&&x[1]==s,"report lease");
  ok(x[2]>=0&&x[3]>=x[2]&&x[4]>0&&x[5]>=x[6]&&x[6]>=1&&x[7]>=1,"report horizon");
  ok(x[8]>=0&&x[8]<=16384&&x[9]>=0&&x[9]<=3&&x[10]>=0,"report durable bounds");
  ok(x[25]==(x[5]==x[6]?0:1)&&x[26]>=0,"report dirty");
  if(x[27]==0)for(int i=28;i<40;i++)eq(x[i],0,"invalid metrics zero");
  return x;
 }
 static byte[] dig(long[]v){var b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=11;i<15;i++)b.putLong(v[i]);return b.array();}
 static int save(long s,long g,long[] v){return nativeEditableSave(s,g,v[5],v[4],dig(v));}
 static int edit(long s,long g,long[] v,int action){return nativeEditableEdit(s,g,v[5],v[4],v[23],action);}
 static int move(long s,long g,long[] v,int x,int z,int mode){return nativeEditableMove(s,g,v[5],v[4],v[23],x,z,mode);}
 static int frame(long s,long g,float dt,float x,float z,float yaw,float pitch){return nativeEditableFrame(s,g,dt,x,z,yaw,pitch,false,160,120);}
 static int close(long s,long[]v){return nativeEditableClose(s,v[5],v[4]);}
 static long[] logical(long[] v){int[] ix={1,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,48,49,50,51,52,53};long[] a=new long[ix.length];for(int k=0;k<ix.length;k++)a[k]=v[ix[k]];return a;}
 static void sameLogical(long[]a,long[]b,String s){ok(Arrays.equals(logical(a),logical(b)),s);}
 static Path primary(Path p){return p.resolve("opencore-swd-private-v1/streaming-world-delta-v1/world.swd1");}
 static Path pending(Path p){return primary(p).resolveSibling(".world.swd1.pending");}
 static class GlWorker implements AutoCloseable{
  final ExecutorService q=Executors.newSingleThreadExecutor();
  <T>T call(Callable<T> c)throws Exception{return q.submit(c).get(15,TimeUnit.SECONDS);}
  void start(long s,long g)throws Exception{call(()->{ok(create(0),"actual EGL context create");eq(nativeEditableRendererCreate(s,g),0,"owner attach");return null;});}
  void release(long s,long g)throws Exception{call(()->{eq(nativeEditableRelease(s,g),0,"actual owning release");ok(destroy(0),"actual EGL destroy");return null;});}
  void destroyUnreleased()throws Exception{call(()->{ok(destroy(0),"verified actual EGL loss simulation");return null;});}
  long px(long s,long g)throws Exception{return call(()->{eq(frame(s,g,0,0,0,0,0),0,"actual fresh frame");return pixelDigest();});}
  public void close()throws Exception{q.shutdown();ok(q.awaitTermination(15,TimeUnit.SECONDS),"GL worker exit");}
 }
 static void haltDirty(Path p)throws Exception{
  long s=nativeEditableOpen(new Context(p.toFile()),false,-1,-1);ok(s>0,"fresh child open");
  ok(create(0),"child EGL");eq(nativeEditableRendererCreate(s,1),0,"child owner");
  eq(frame(s,1,0,0,0,0,.5f),0,"child aim");long[] t=info(s);
  // Saved prior already has placed block; remove it but don't save.
  eq(edit(s,1,t,1),0,"child unsaved actual remove");
  ok(info(s)[25]==1,"child dirty");System.out.println("child actual dirty mutation; intentional host JVM abrupt exit without native close/save");System.out.flush();
  Runtime.getRuntime().halt(0);
 }
 static void child(Path p)throws Exception{
  Process q=new ProcessBuilder(System.getProperty("java.home")+"/bin/java","-Xcheck:jni","-Djava.library.path="+System.getProperty("java.library.path"),"-cp",System.getProperty("java.class.path"),LifecycleStress.class.getName(),"child",p.toString()).inheritIO().start();
  ok(q.waitFor(30,TimeUnit.SECONDS),"child exit");eq(q.exitValue(),0,"child abrupt exit");
 }
 public static void main(String[] args)throws Exception{
  Path p=Path.of(args[1]);if(args[0].equals("child")){haltDirty(p);return;}
  Files.createDirectories(p);Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxrwx--x"));
  Context c=new Context(p.toFile());long s=nativeEditableOpen(c,true,-1,-1);ok(s>0,"explicit create");
  byte[] original=Files.readAllBytes(primary(p));
  long current=1;long pixel;long[] dirty;
  try(var gl=new GlWorker()){
   gl.start(s,current);
   gl.call(()->{eq(frame(s,1,0,0,0,0,.5f),0,"aim");eq(nativeEditableSelect(s,1,7),0,"select amber");eq(edit(s,1,info(s),2),0,"actual deliberate place");return null;});
   pixel=gl.px(s,current);dirty=info(s);ok(dirty[5]==2&&dirty[6]==1&&dirty[25]==1,"dirty revision retained");
   gl.release(s,current);
  }
  AtomicBoolean running=new AtomicBoolean(true);AtomicReference<Throwable> pollError=new AtomicReference<>();AtomicInteger samples=new AtomicInteger();
  Thread poll=new Thread(()->{try{while(running.get()&&samples.get()<20000){info(s);samples.incrementAndGet();if((samples.get()&31)==0)Thread.yield();}}catch(Throwable t){pollError.set(t);}});
  poll.start();
  int exactRelease=0,knownLoss=0,cleanupFailures=0,timeoutCases=0;
  // Repeated "resume" with fresh actual GL worker, dirty live CPU stable.
  // No writes/persistence reload during context recreation.
  for(int i=0;i<48;i++){
   final long gen=++current;final long stale=gen-1;
   long[] paused=info(s);eq(paused[2],0,"paused no GL");sameLogical(dirty,paused,"paused dirty exact");
   eq(close(s,paused),-9,"dirty close refusal exact lease");
   try(var gl=new GlWorker()){
    gl.start(s,gen);
    long[] live=info(s);eq(live[2],gen,"active gen");
    sameLogical(dirty,live,"resume CPU exact");
    eq(gl.px(s,gen),pixel,"dirty pixel exact after actual recreate");
    eq(nativeEditableSelect(s,stale,2),-4,"stale selection");
    eq(edit(s,stale,live,1),-4,"stale ray command");
    eq(move(s,stale,live,0,-1,1),-4,"stale window command");
    eq(save(s,0,live),-4,"paused-worker save blocked while active");
    eq(nativeEditableRelease(s,stale),-4,"stale release");
    eq(nativeEditableContextLost(s,stale),-4,"stale context loss");
    eq(close(s,live),-4,"active close blocked");
    sameLogical(dirty,info(s),"stale calls do not mutate");
    // A queue timeout is NOT EGL loss. Delay one accepted zero-motion
    // callback, verify native active, do not retire or close, drain then
    // successfully retire with actual owning release.
    if(i%12==0){
     CountDownLatch entered=new CountDownLatch(1),allow=new CountDownLatch(1);
     Future<Integer> f=gl.q.submit(()->{entered.countDown();if(!allow.await(10,TimeUnit.SECONDS))throw new AssertionError("test gate timed out");return frame(s,gen,0,0,0,0,0);});
     ok(entered.await(10,TimeUnit.SECONDS),"GL queued operation entered");
     try{
      try{f.get(2,TimeUnit.MILLISECONDS);throw new AssertionError("unexpected queue completion");}catch(TimeoutException expected){timeoutCases++;}
      eq(info(s)[2],gen,"timeout does not retire");
      eq(close(s,info(s)),-4,"timeout cannot close");
      eq(save(s,0,info(s)),-4,"timeout cannot disk dispatch from wrong owner");
      try(var other=new GlWorker()){
       other.call(()->{ok(create(0),"foreign context during old queue");eq(nativeEditableRendererCreate(s,gen+1),-4,"no takeover on timeout");ok(destroy(0),"foreign teardown");return null;});
      }
     }finally{allow.countDown();}
     eq(f.get(10,TimeUnit.SECONDS),0,"drain actual queued callback");gl.release(s,gen);exactRelease++;
    }else if(i%12==1){
     // Force real GL error during cleanup, cannot retire on false retry.
     gl.call(()->{injectError();eq(nativeEditableRelease(s,gen),-6,"actual cleanup failure");eq(nativeEditableRelease(s,gen),-4,"no second false retirement");return null;});
     eq(info(s)[2],gen,"cleanup failed still active");eq(close(s,info(s)),-4,"cleanup failure cannot close");
     gl.destroyUnreleased();eq(nativeEditableContextLost(s,gen),0,"trusted after actual destroy");cleanupFailures++;
    }else if((i&1)==0){
     gl.destroyUnreleased();eq(nativeEditableContextLost(s,gen),0,"known context loss after actual destroy");knownLoss++;
    }else{gl.release(s,gen);exactRelease++;}
   }
   sameLogical(dirty,info(s),"CPU unchanged after retired GL");
   ok(Arrays.equals(Files.readAllBytes(primary(p)),original),"no implicit save or reload during lifecycle");
  }
  running.set(false);poll.join(15000);ok(!poll.isAlive()&&pollError.get()==null,"concurrent coherent info reader");
  long[] held=info(s);eq(held[2],0,"all retired");
  eq(save(s,0,held),0,"explicit worker save after retirement");
  long[] saved=info(s);eq(saved[5],2,"committed revision");eq(saved[6],2,"saved verified");
  byte[] savedWire=Files.readAllBytes(primary(p));ok(!Arrays.equals(savedWire,original),"actual save changed precisely once");
  eq(save(s,0,held),-11,"stale previous op/digest after saved");
  eq(close(s,saved),0,"strict worker close");ok(nativeEditableInfo(s)==null,"closed lease invalid");
  // Actual process death is not lifecycle callback and cannot auto-save.
  child(p);ok(Arrays.equals(Files.readAllBytes(primary(p)),savedWire),"forced child dirty exit leaves authoritative bytes");
  long next=nativeEditableOpen(c,false,-1,-1);ok(next>0&&next!=s,"explicit new process-local lease");
  eq(info(next)[5],2,"reopen saved not unsaved child");
  long token;
  // A deliberately injected test-only pending file models interrupted
  // prepublication residue; actual store refusal and subsequent native
  // token/unresolved gate verified, no automatic cleanup or retry.
  try(var gl=new GlWorker()){
   gl.start(next,1);
   gl.call(()->{eq(frame(next,1,0,0,0,0,.5f),0,"fresh aim");eq(pixelDigest(),pixel,"actual saved pixel survives abrupt child loss");
    eq(edit(next,1,info(next),1),0,"dirty remove for recovery");return null;});
   Files.write(pending(p),savedWire,StandardOpenOption.CREATE_NEW);Files.setPosixFilePermissions(pending(p),PosixFilePermissions.fromString("rw-------"));
   gl.call(()->{eq(save(next,1,info(next)),-13,"actual store blocked residue");return null;});
   long[] b=info(next);ok(b[9]!=0&&b[10]==b[5]&&b[25]==1,"blocked pending exact report");
   token=nativeEditablePrepareAbandon(next,b[5],b[4]);ok(token>0,"prepare recovery token");
   eq(nativeEditableAbandon(next,token,true),-4,"no abandon active GL");
   gl.release(next,1);
  }
  // New rendering generation invalidates previous confirmation token
  // even when durable state remains exact, then new explicit token needed.
  try(var gl=new GlWorker()){
   gl.start(next,2);eq(nativeEditableAbandon(next,token,true),-11,"prior generation token stale");
   gl.release(next,2);
  }
  long[] b=info(next);long t=nativeEditablePrepareAbandon(next,b[5],b[4]);ok(t>0,"fresh token");
  eq(nativeEditableReconcile(next,0,b[5],b[4]),-13,"explicit unresolved reconcile refuses");
  eq(nativeEditableAbandon(next,t,true),-11,"reconcile op invalidates old abandonment");
  b=info(next);t=nativeEditablePrepareAbandon(next,b[5],b[4]);ok(t>0,"fresh current token");
  eq(nativeEditableAbandon(next,t,false),-17,"explicit confirmation required");
  eq(nativeEditableAbandon(next,t,true),0,"explicit volatile discard after teardown");
  ok(Arrays.equals(Files.readAllBytes(primary(p)),savedWire)&&Arrays.equals(Files.readAllBytes(pending(p)),savedWire),"abandon no disk write/delete/fallback");
  eq(nativeEditableOpen(c,false,-1,-1),-13,"unresolved reopen refused");
  System.out.println("PASS independent actual host JNI/EGL lifecycle stress checks="+checks+" cycles=48 exactOwnerRelease="+exactRelease+" knownLoss="+knownLoss+" cleanupFailure="+cleanupFailures+" queueTimeout="+timeoutCases+" coherentPolls="+samples.get()+" exact dirty pixels="+pixel+" explicit save and abrupt JVM dirty exit preserve authoritative bytes, stale recovery tokens refuse");
 }
}
