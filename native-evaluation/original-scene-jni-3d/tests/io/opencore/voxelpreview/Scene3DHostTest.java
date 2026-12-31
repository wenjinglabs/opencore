// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.*;
import java.util.concurrent.atomic.AtomicReference;
import java.util.concurrent.CountDownLatch;import java.util.concurrent.TimeUnit;
import static io.opencore.voxelpreview.OriginalScene3DPreview.*;
import static io.opencore.voxelpreview.Scene3DHostEgl.*;
/** Actual host JDK/EGL original multi-Y read-only scene. Host-only oracle
 * reads exact complete original offscreen front and quantized D24. */
public final class Scene3DHostTest {
 static int checks,frames,copies;static synchronized void ok(boolean b,String s){checks++;if(!b)throw new AssertionError(s);}
 static void eq(long a,long b,String s){ok(a==b,s+" actual="+a+" expected="+b);}
 static long[] info(long s){
  long[] v=nativeSceneInfo(s);ok(v!=null&&v.length==112&&v[0]==1&&v[1]==s,"immutable report");
  ok(v[2]>=0&&v[3]>=v[2]&&v[4]>0&&v[5]>0&&v[6]>0,"generation/owner/scene");
  ok(v[7]==0||v[7]==1,"phase");
  ok(v[8]>=0&&v[9]>=v[8]&&v[9]<=18&&(v[7]==0?(v[8]==0&&v[9]==0&&v[10]==0):v[10]>0),"pending scope");
  ok(Math.abs(v[11])<=1874999&&v[12]>=-64&&v[12]<=62&&Math.abs(v[13])<=1874999&&v[14]==1&&v[15]==2,"bounded signed center");
  eq(v[16],(v[11]-1)*16,"min anchor X");eq(v[17],v[12]*16,"min anchor Y");eq(v[18],(v[13]-1)*16,"min anchor Z");
  for(int i=19;i<22;i++)ok(Double.isFinite(Double.longBitsToDouble(v[i])),"finite global");
  for(int i=22;i<28;i++)ok(v[i]>=0&&v[i]<=0xffffffffL&&Float.isFinite(Float.intBitsToFloat((int)v[i])),"finite local pose");
  ok(v[31]>=0&&v[31]<=2&&v[32]<=v[38]&&v[35]<=v[38]&&v[33]<=v[39]&&v[36]<=v[39]&&v[34]<=v[40]&&v[37]<=v[40],"actual bounded budget");
  eq(v[41],18,"resident payloads");eq(v[43],18*8192,"actual resident bytes");ok(v[42]>=0&&v[42]<=18&&v[44]==v[42]*8192,"staged payload bytes");
  ok(v[53]>=0&&v[53]<=2&&(v[54]==0||v[54]==1)&&(v[55]==0||v[55]==1),"fault/front flags");
  if(v[54]==0){for(int i=55;i<66;i++)eq(v[i],0,"absent front zero");}
  else{ok(v[2]>0&&v[56]>0&&v[57]==v[4]&&v[58]<=v[5]&&v[59]<=v[6]&&(v[60]==1||v[60]==2)&&v[61]==18&&v[62]>=0&&v[62]<=18,"complete offscreen receipt");
    eq(v[55],v[58]==v[5]&&v[59]==v[6]?1:0,"current vs stale exact");}
  if(v[2]==0){for(int i=50;i<83;i++)eq(v[i],0,"inactive no GL report");}
  for(int i=93;i<96;i++)eq(v[i],0,"reserved");
  ok(v[96]==0||v[96]==1,"copy target presence");
  if(v[96]==0){for(int i=97;i<108;i++)eq(v[i],0,"absent copy target zero");}
  else{ok(v[2]>0&&v[97]>0&&v[98]==v[50]*v[51]*8&&v[99]==v[98]*2&&(v[100]==0||v[100]==1),"copy target named bound");
   if(v[100]==0){for(int i=101;i<108;i++)eq(v[i],0,"absent copy receipt zero");}
   else {ok(v[102]>0&&v[105]>0&&v[106]>0&&v[107]==v[4],"actual copy source receipt");if(v[101]==1)ok(v[108]==1&&v[102]==v[56]&&v[103]==v[5]&&v[104]==v[6],"copy exact current");}
  }
  ok(v[108]==0||v[108]==1,"copy eligibility");
  if(v[2]==0)for(int i=96;i<109;i++)eq(v[i],0,"inactive copy zero");
  for(int i=109;i<112;i++)eq(v[i],0,"copy reserved");
  return v;
 }
 static void sameCommitted(long[]a,long[]b,String label){for(int i:new int[]{4,5,6,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,41,43})eq(b[i],a[i],label+" field"+i);}
 static void samePose(long[]a,long[]b,String l){for(int i=19;i<=21;i++)eq(a[i],b[i],l+" global "+i);for(int i=25;i<=27;i++)eq(a[i],b[i],l+" camera "+i);}
 static byte[] front(long s,long g){byte[] b=snapshot(s,g,false);ok(b!=null&&b.length==160*120*8,"actual complete front bytes");return b;}
 static byte[] draw(long s,long g){long[] a=info(s);eq(nativeSceneDraw(s,g,a[6]),0,"actual complete offscreen draw");long[] b=info(s);eq(b[55],1,"front current");eq(b[56],a[56]+1,"new actual complete sequence");
  byte[] p=front(s,g),ref=snapshot(s,g,true);ok(Arrays.equals(p,ref),"actual exact RGBA8+D24 independent flat");
  boolean any=false;for(int i=160*120*4;i<p.length;i+=4){if((p[i]&255)!=255||(p[i+1]&255)!=255||(p[i+2]&255)!=255){any=true;break;}}ok(any,"nontrivial real depth");frames++;return p;}
 static byte[] copy(long s,long g,long target){
  long[] old=info(s);eq(nativeSceneCopyCurrent(s,g,old[6],old[56],target),0,"explicit complete current same-size private copy");
  long[] a=info(s);ok(a[100]==1&&a[101]==1&&a[102]==a[56]&&a[106]==old[106]+1,"fresh copy receipt");
  byte[] p=snapshotCopy(s,g);ok(p!=null&&Arrays.equals(p,front(s,g)),"actual copied RGBA+D24 identical to source");copies++;return p;
 }
 static int ctrl(long s,long g,int kind,float dt,float x,float z,float yaw,float pitch){return nativeSceneControl(s,g,info(s)[6],kind,dt,x,z,yaw,pitch);}
 static long shift(long s,long g,int x,int y,int z){return nativeSceneBeginShift(s,g,info(s)[6],x,y,z);}
 static long teleport(long s,long g,int x,int y,int z,float fx,float fy,float fz){return nativeSceneBeginTeleport(s,g,info(s)[6],x,y,z,fx,fy,fz);}
 static int close(long s){return nativeSceneClose(s,info(s)[6]);}
 static void fill(long s,long g,long t){
  long[] before=info(s);int count=0;for(;;){int r=nativeSceneStage(s,g,t);if(r==1)break;eq(r,0,"actual bounded one-section stage");count++;ok(count<=18,"bounded staging");sameCommitted(before,info(s),"staged old committed stable");}
  long[] after=info(s);eq(after[8],after[9],"all staged");eq(after[8]-before[8],count,"exact staged count");
 }
 static float[] spawn(int layer,int z){float y=(float)Math.floorMod(14-Math.floorMod(layer*16,32),32)+.001f;float q=(float)Math.floorMod(12-Math.floorMod((z-1)*16,32),32);return new float[]{19.2f,y,q};}
 static long open(int profile){return nativeSceneOpen(41,0,0,0,19.2f,14.001f,28f,profile);}
 static void release(long s,long g){eq(nativeSceneRelease(s,g),0,"owning renderer release");ok(destroy(0),"actual EGL destroy");}
 public static void main(String[] args)throws Exception{
  eq(nativeSceneOpen(41,1875000,0,0,19.2f,14.001f,28,0),-1,"signed bound invalid");
  eq(nativeSceneOpen(41,0,63,0,19.2f,14.001f,28,0),-1,"height2 limit layer63 invalid");
  eq(nativeSceneOpen(41,0,0,0,19.2f,Float.NaN,28,0),-1,"nonfinite pose");
  eq(nativeSceneOpen(41,0,0,0,8.5f,2.5f,8.5f,0),-9,"blocked explicit initial body");
  long s=open(0);ok(s>0,"one CPU lease");
  eq(open(0),-3,"one active CPU");long[] start=info(s);eq(start[6],1,"initial revision");eq(ctrl(s,1,0,.016f,1,0,0,0),-4,"no owner movement");
  eq(nativeSceneRendererCreate(s,1,160,120),-4,"no current EGL");
  ok(create(0),"actual EGL pbuffer");eq(nativeSceneRendererCreate(s,1,513,120),-1,"explicit surface cap not hidden resize");
  eq(nativeSceneRendererCreate(s,1,160,120),0,"exact surface");
  eq(nativeSceneContextLost(s,1),-4,"own current live context cannot be declared lost");
  eq(nativeSceneRendererCreate(s,2,160,120),-4,"no implicit takeover");
  eq(nativeSceneCopyTargetCreate(s,1,161,120,200000),-1,"different-size target refused");
  eq(nativeSceneCopyTargetCreate(s,1,160,120,153599),-10,"budget one byte too small");
  long target=nativeSceneCopyTargetCreate(s,1,160,120,153600);ok(target>0,"explicit same-size offscreen target");
  eq(nativeSceneCopyTargetCreate(s,1,160,120,153600),-3,"no duplicate target memory");
  eq(nativeSceneCopyCurrent(s,1,info(s)[6],0,target),-15,"no complete front to copy");
  byte[] initial=draw(s,1);ok(Arrays.equals(initial,copy(s,1,target)),"first exact copy");
  ok(Arrays.equals(initial,copy(s,1,target)),"second copy current same front");
  long rev=info(s)[6];
  eq(nativeSceneControl(s,1,rev-1,0,.016f,1,0,0,0),-5,"stale revision movement");
  eq(nativeSceneControl(s,1,rev,0,Float.NaN,1,0,0,0),-1,"bad control");
  int walked=0;double maxY=Double.longBitsToDouble(info(s)[20]);
  for(int n=0;n<900;n++){
   eq(ctrl(s,1,n%36==0?2:0,.016f,1,0,0,0),0,"actual stair shared controller");
   walked++;long[] v=info(s);maxY=Math.max(maxY,Double.longBitsToDouble(v[20]));
   if(Double.longBitsToDouble(v[19])>=12.25)break;
  }
  for(int n=0;n<90;n++){eq(ctrl(s,1,0,.016f,0,0,0,0),0,"stair settle");walked++;maxY=Math.max(maxY,Double.longBitsToDouble(info(s)[20]));}
  long[] walk=info(s);ok(Double.longBitsToDouble(walk[19])>=12.25&&Double.longBitsToDouble(walk[20])>16.5&&maxY>16,"actual physical vertical stairs cross Y16");
  eq(walk[55],0,"old initial front stale");ok(Arrays.equals(initial,front(s,1)),"movement cannot mutate old front");
  eq(nativeSceneCopyCurrent(s,1,walk[6],walk[56],target),-5,"stale front cannot copy after movement");
  ok(Arrays.equals(initial,snapshotCopy(s,1)),"stale copy refusal leaves destination unchanged");
  byte[] stair=draw(s,1);
  ok(Arrays.equals(stair,copy(s,1,target)),"new current stair copied");
  for(int[] dir:new int[][]{{1,0,0},{0,1,0}}){
   long[] before=info(s);long t=shift(s,1,dir[0],dir[1],dir[2]);ok(t>0,"explicit overlap shift");
   eq(nativeSceneCommit(s,1,t),-8,"incomplete commit refuses");
   eq(ctrl(s,1,0,.1f,1,1,0,0),-6,"pending freezes motion");
   eq(nativeSceneStage(s,1,t+100),-7,"stale ticket rejects");
   fill(s,1,t);sameCommitted(before,info(s),"before commit");
   byte[] old=front(s,1);ok(Arrays.equals(old,draw(s,1)),"draw pending old committed scene");
   eq(nativeSceneCommit(s,1,t),0,"atomic validated commit");
   long[] after=info(s);samePose(before,after,"exact min-anchor rebase");eq(after[6],before[6]+1,"commit revision");ok(after[5]>before[5]&&after[55]==0,"owner changed front stale");
   ok(Arrays.equals(old,front(s,1)),"commit old front exact");
   eq(inject(s,1,1),0,"real pre-draw GL error fault injection");
   eq(nativeSceneDraw(s,1,after[6]),-11,"fresh actual GL pre-error");
   ok(Arrays.equals(old,front(s,1)),"failed frame old front remains");
   eq(info(s)[53],1,"recoverable fault latch");
   eq(nativeSceneDraw(s,1,after[6]),-12,"no implicit retry");
   eq(nativeSceneReset(s,1),0,"explicit tracked owner reset");
   eq(nativeSceneCopyCurrent(s,1,info(s)[6],info(s)[56],target),-5,"old front after reset not copyable");
   draw(s,1);copy(s,1,target);
  }
  long[] before=info(s);eq(shift(s,1,2,0,0),-1,"shift max1 each axis");eq(shift(s,1,0,0,0),-1,"no no-op target");sameCommitted(before,info(s),"invalid shifts");
  int farX=1874999,farY=-64,farZ=-1874999;float[] fp=spawn(farY,farZ);
  byte[] old=front(s,1);long t=teleport(s,1,farX,farY,farZ,fp[0],fp[1],fp[2]);ok(t>0,"explicit extreme target");
  fill(s,1,t);eq(nativeSceneCommit(s,1,t),0,"far commit");long[] far=info(s);eq(far[11],farX,"far centerX");eq(far[12],farY,"far layer");eq(far[13],farZ,"far centerZ");
  ok(Math.abs(Double.longBitsToDouble(far[19]))>29999900&&Math.abs(Double.longBitsToDouble(far[21]))>29999900,"exact signed large coords");
  ok(Arrays.equals(old,front(s,1))&&far[55]==0,"far old front stale but exact");byte[] farPixels=draw(s,1);copy(s,1,target);
  // Actual local pose refuses blocked region, no fake fallback.
  long[] stable=info(s);eq(nativeSceneTeleportCurrent(s,1,stable[6],8.5f,2.5f,8.5f),-9,"blocked local teleport");sameCommitted(stable,info(s),"blocked local pose");
  // Interruption with incomplete private staged candidate and actual
  // corrupt encoded job: no visual/current committed state mutation.
  long bad=teleport(s,1,0,0,0,8.5f,2.5f,8.5f);ok(bad>0,"blocked target transaction begin");fill(s,1,bad);
  eq(nativeSceneCommit(s,1,bad),-9,"blocked target commit");sameCommitted(stable,info(s),"blocked attempt retains committed");
  eq(nativeSceneCancel(s,1,bad),0,"explicit cancel");
  long pending=teleport(s,1,0,0,0,19.2f,14.001f,28f);ok(pending>0,"fresh transaction");
  eq(corruptStage(s,1,pending),-10,"actual CRC corrupt stage refusal");
  eq(info(s)[8],0,"corrupt stage private");eq(nativeSceneStage(s,1,pending),0,"actual staged one");
  byte[] savedFarFront=front(s,1);ok(Arrays.equals(farPixels,savedFarFront),"pending retains far front");
  release(s,1);long[] paused=info(s);sameCommitted(stable,paused,"retired EGL CPU stable");
  ok(paused[7]==1&&paused[10]==pending&&paused[8]==1,"retain pending across actual EGL retirement");
  eq(close(s),-6,"pending close refusal");
  ok(create(0),"new unshared actual EGL");eq(nativeSceneRendererCreate(s,1,160,120),-4,"monotonic generation");
  eq(nativeSceneRendererCreate(s,2,160,120),0,"new gen2");
  eq(nativeSceneStage(s,1,pending),-4,"old gen cannot stage");
  eq(nativeSceneCancel(s,2,pending),0,"new exact owner can explicitly cancel");
  eq(nativeSceneCommit(s,2,pending),-7,"stale committed ticket");
  ok(Arrays.equals(farPixels,draw(s,2)),"new EGL exact same far pixels");
  long target2=nativeSceneCopyTargetCreate(s,2,160,120,153600);ok(target2>0&&target2!=target,"fresh explicit target identity");
  eq(nativeSceneCopyCurrent(s,2,info(s)[6],info(s)[56],target),-7,"stale old target token");
  copy(s,2,target2);eq(nativeSceneCopyTargetClose(s,2,target2),0,"explicit target close");
  eq(nativeSceneCopyTargetClose(s,2,target2),-7,"stale target close");
  long target3=nativeSceneCopyTargetCreate(s,2,160,120,153600);ok(target3>0&&target3!=target2,"new target exact token");copy(s,2,target3);
  // Foreign actual EGL context while original still alive.
  ok(create(1),"foreign EGL");long[] wrong=info(s);
  eq(ctrl(s,2,0,.016f,1,0,0,0),-4,"foreign control refusal");
  eq(nativeSceneDraw(s,2,wrong[6]),-4,"foreign draw refusal");
  eq(nativeSceneRelease(s,2),-4,"foreign release refusal");
  eq(nativeSceneCopyCurrent(s,2,wrong[6],wrong[56],target3),-4,"foreign copy refusal");sameCommitted(wrong,info(s),"foreign committed");
  ok(makeCurrent(0)&&destroy(1),"restore actual owner");
  // Actual ambiguous renderer error: last verified complete front
  // remains exact, same-context retire/reset cannot pretend success.
  byte[] known=front(s,2);eq(inject(s,2,2),0,"actual during draw GL injection");
  eq(nativeSceneDraw(s,2,info(s)[6]),-13,"retirement uncertain latch");
  ok(Arrays.equals(known,front(s,2)),"ambiguous failed draw old complete front");
  eq(nativeSceneCopyCurrent(s,2,info(s)[6],info(s)[56],target3),-13,"ambiguous cannot copy historic source");
  eq(nativeSceneReset(s,2),-13,"no false same-context reset");
  eq(nativeSceneRelease(s,2),-13,"no false same-context close");
  eq(nativeSceneRelease(s,2),-13,"repeat cannot claim retirement");
  eq(close(s),-4,"active failed renderer cannot CPU close");
  ok(destroy(0),"actual failed context destroyed");eq(nativeSceneContextLost(s,2),0,"trusted actual context retirement");
  eq(nativeSceneContextLost(s,2),-4,"stale retire rejected");
  ok(create(0),"new exact gen3 actual EGL");eq(nativeSceneRendererCreate(s,3,160,120),0,"attach new generation after actual loss");
  ok(Arrays.equals(known,draw(s,3)),"fresh actual renderer exact same scene");
  long target4=nativeSceneCopyTargetCreate(s,3,160,120,153600);ok(target4>0,"fresh copy target after actual retire");
  copy(s,3,target4);eq(inject(s,3,3),0,"actual transfer GL error hook");
  eq(nativeSceneCopyCurrent(s,3,info(s)[6],info(s)[56],target4),-13,"actual post-copy error uncertainty");
  ok(Arrays.equals(known,front(s,3))&&snapshotCopy(s,3)==null&&info(s)[100]==0,"source complete unchanged, destination receipt invalid");
  eq(nativeSceneCopyTargetClose(s,3,target4),-13,"uncertain copy target cannot claim close");
  eq(nativeSceneRelease(s,3),-13,"copy ambiguity requires actual EGL retirement");
  ok(destroy(0),"actual copy-fault context destroyed");eq(nativeSceneContextLost(s,3),0,"known retirement after copy fault");
  ok(create(0),"post-copy fault new actual EGL");eq(nativeSceneRendererCreate(s,4,160,120),0,"fresh generation");
  ok(Arrays.equals(known,draw(s,4)),"new healthy renderer exact scene");
  // Concurrent immutable reports (no GL names returned to foreign thread).
  AtomicReference<Throwable> fail=new AtomicReference<>();Thread reader=new Thread(()->{try{for(int i=0;i<1000;i++)info(s);}catch(Throwable e){fail.set(e);}});reader.start();
  for(int i=0;i<4;i++)draw(s,4);reader.join(15000);ok(!reader.isAlive()&&fail.get()==null,"concurrent immutable info");
  release(s,4);
  // Actual failed construction after GL error: bridge conservatively
  // marks generation retirement uncertain, no false no-op cleanup.
  ok(create(0),"actual failed-construction context");rawError();
  eq(nativeSceneRendererCreate(s,5,160,120),-13,"actual construction failure marks uncertain generation");
  eq(info(s)[2],5,"failed construction owns retirement");
  eq(nativeSceneRelease(s,5),-13,"failure cannot claim cleanup");eq(close(s),-4,"active failed construction protects CPU");
  ok(destroy(0),"actual failed context destroyed");eq(nativeSceneContextLost(s,5),0,"known retirement after failure");
  // Actual separate old GL thread destroys its owned context and waits.
  // Main only then retires generation; old TLS with a different actual
  // context cannot act even while next generation is active.
  CountDownLatch gone=new CountDownLatch(1),proceed=new CountDownLatch(1);
  AtomicReference<Throwable> threadError=new AtomicReference<>();
  Thread oldThread=new Thread(()->{try{
    ok(create(0),"old worker EGL");eq(nativeSceneRendererCreate(s,6,160,120),0,"old worker native attach");
    ok(Arrays.equals(known,draw(s,6)),"old thread exact front");
    ok(destroy(0),"old worker actual context destroyed");gone.countDown();
    ok(proceed.await(15,TimeUnit.SECONDS),"new owner ready");
    ok(create(0),"old worker unrelated EGL");long[] stale=info(s);
    eq(nativeSceneControl(s,6,stale[6],0,0,0,0,0,0),-4,"stale old-thread controls");
    eq(nativeSceneDraw(s,6,stale[6]),-4,"stale old-thread draw");eq(nativeSceneRelease(s,6),-4,"stale old-thread release");
    ok(destroy(0),"old worker unrelated EGL teardown");
  }catch(Throwable e){threadError.set(e);gone.countDown();}});
  oldThread.start();ok(gone.await(15,TimeUnit.SECONDS)&&threadError.get()==null,"actual old context retired");
  eq(nativeSceneContextLost(s,6),0,"trust after actual old thread destroy");
  ok(create(0),"new GL owner context");eq(nativeSceneRendererCreate(s,7,160,120),0,"new native generation");
  ok(Arrays.equals(known,draw(s,7)),"new worker exact front");long[] newer=info(s);
  proceed.countDown();oldThread.join(15000);ok(!oldThread.isAlive()&&threadError.get()==null,"stale owner completed");
  sameCommitted(newer,info(s),"old thread could not mutate current CPU");release(s,7);
  eq(close(s),0,"strict Ready CPU close");ok(nativeSceneInfo(s)==null,"stale lease info null");
  // Exact low-cache diagnostic policy, same initial pixels independent
  // of available cache and explicit declared profile.
  long low=open(1);ok(low>0&&low!=s,"new diagnostic profile");ok(create(0),"low actual EGL");
  eq(nativeSceneRendererCreate(low,1,160,120),0,"low renderer");ok(Arrays.equals(initial,draw(low,1)),"same initial exact pixels low cap");
  eq(info(low)[60],2,"bounded diagnostic mode");release(low,1);eq(close(low),0,"low close");
  // Explicit too-small payload profile: bounded refusal, no automatic
  // cap increase, no staged/committed data leak.
  long small=open(2);ok(small>0,"small profile actual initial");
  ok(create(0),"small EGL");eq(nativeSceneRendererCreate(small,1,160,120),0,"small renderer");
  long[] smallOld=info(small);long smallT=teleport(small,1,farX,farY,farZ,fp[0],fp[1],fp[2]);
  if(smallT>0){eq(nativeSceneStage(small,1,smallT),-10,"tiny payload stage budget refusal");eq(nativeSceneCancel(small,1,smallT),0,"small explicit cancel");}
  else eq(smallT,-10,"tiny payload preflight budget refusal");
  sameCommitted(smallOld,info(small),"small exact prior committed");draw(small,1);
  release(small,1);eq(close(small),0,"small close");
  System.out.println("PASS actual 3D scene JNI/EGL checks="+checks+" frames="+frames+" rgbaD24pixels="+(frames*160*120)+" actualCopies="+copies+" physicalStairSteps="+walked+" maxGlobalY="+maxY+" exact min-anchor pose, staged/fault/stale fronts, cache/diagnostic, explicit context retirement and bounded budget");
 }
}
