// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.OriginalScene3DPreview.*;
import static io.opencore.voxelpreview.Scene3DPresentHostEgl.*;
/** Independent actual host JNI-owned pbuffer lifetime stress; no Android screen. */
public final class PresentLifecycleQA {
 static final int N=3600,SEG=600;static final float DT=1f/60;
 static final int[][] CENTERS={{0,0,0},{-101,2,99},{1874998,-64,-1874998},{-1874998,60,1874997},{101,-4,-99},{0,0,0}};
 static final int[][] SIZES={{160,120},{127,95},{160,120},{64,64},{160,120},{256,128}};
 static final int[] COMMITTED={4,5,6,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,41,43};
 static final int[] TRACE={5,6,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27};
 static long checks;
 static synchronized void ok(boolean b,String m){checks++;if(!b)throw new AssertionError(m);}
 static void eq(long a,long b,String m){ok(a==b,m+" actual="+a+" expected="+b);}
 static void exact(long[]a,long[]b,String m){ok(Arrays.equals(a,b),m);}
 static void committed(long[]a,long[]b,String m){for(int i:COMMITTED)eq(a[i],b[i],m+" index"+i);}
 static void pending(long[]a,long[]b,String m){for(int i:new int[]{7,8,9,10,28,29,30,32,33,34,42,44})eq(a[i],b[i],m+" index"+i);}
 static long[] trace(long[]v){long[] out=new long[TRACE.length];for(int i=0;i<out.length;i++)out[i]=v[TRACE[i]];return out;}
 static float lf(long v){return Float.intBitsToFloat((int)v);}
 static double gd(long v){return Double.longBitsToDouble(v);}
 static float[] spawn(int[]c){return new float[]{19.2f,Math.floorMod(14-Math.floorMod(c[1]*16,32),32)+.001f,Math.floorMod(12-Math.floorMod((c[2]-1)*16,32),32)};}
 static long[] report(long s){
  long[]v=nativeScenePresentInfo(s);ok(v!=null&&v.length==132&&v[0]==1&&v[112]==1&&v[1]==s,"exact132 native report");
  // Single caller quiescent when comparing separately obtained 112 prefix.
  ok(Arrays.equals(Arrays.copyOf(v,112),nativeSceneInfo(s)),"exact legacy prefix");
  ok(v[2]>=0&&v[3]>=v[2]&&v[4]>0&&v[5]>0&&v[6]>0,"owner horizon");
  ok((v[7]==0&&v[8]==0&&v[9]==0&&v[10]==0)||(v[7]==1&&v[10]>0&&v[8]>=0&&v[8]<=v[9]&&v[9]<=18),"phase");
  ok(Math.abs(v[11])<=1874999&&v[12]>=-64&&v[12]<=62&&Math.abs(v[13])<=1874999,"signed bounds");
  eq(v[14],1,"radius");eq(v[15],2,"height");eq(v[16],(v[11]-1)*16,"anchor x");eq(v[17],v[12]*16,"anchor y");eq(v[18],(v[13]-1)*16,"anchor z");
  for(int i=0;i<3;i++){ok(Float.isFinite(lf(v[22+i]))&&Double.isFinite(gd(v[19+i])),"finite feet");eq(v[19+i],Double.doubleToRawLongBits(v[16+i]+(double)lf(v[22+i])),"exact global/local anchor");}
  for(int i=25;i<28;i++)ok(Float.isFinite(lf(v[i])),"finite camera");
  eq(v[41],18,"committed sections");eq(v[43],147456,"committed bytes");eq(v[44],v[42]*8192,"staged bytes");
  ok(v[32]<=v[38]&&v[35]<=v[38]&&v[33]<=v[39]&&v[36]<=v[39]&&v[34]<=v[40]&&v[37]<=v[40],"reservation caps");
  if(v[7]==0){eq(v[32],147456,"ready reserved bytes");eq(v[33],18,"ready slots");eq(v[34],0,"ready jobs");eq(v[42],0,"ready staged");}
  if(v[2]==0){for(int i=50;i<83;i++)eq(v[i],0,"no active GL state");for(int i=96;i<112;i++)eq(v[i],0,"no active copy state");}
  else if(v[53]==0){
   eq(v[73],v[50]*v[51]*16,"double target logical bytes");ok(v[74]<=393216&&v[75]<=8104&&v[77]<=v[78]&&v[79]<=524288&&v[80]<=(v[31]==1?0:2097152)&&v[81]<=393216&&v[82]<=786432,"separate named renderer caps "+Arrays.toString(Arrays.copyOfRange(v,73,83))+" profile="+v[31]);
  }
  if(v[54]==0){for(int i=55;i<66;i++)eq(v[i],0,"absent front");}
  else{ok(v[56]>0&&v[57]==v[4]&&v[58]<=v[5]&&v[59]<=v[6]&&v[61]==18,"complete front horizon");eq(v[55],v[58]==v[5]&&v[59]==v[6]?1:0,"front CPU current");}
  eq(v[96],0,"no optional private copy target");for(int i=97;i<108;i++)eq(v[i],0,"copy zero");for(int i=109;i<112;i++)eq(v[i],0,"reserved zero");
  if(v[113]==0){for(int i=114;i<132;i++)eq(v[i],0,"no default route");}
  else{
   ok(v[114]>0&&v[115]==v[50]&&v[116]==v[51]&&v[117]>0,"default route actual dimensions");
   ok(v[127]>=v[128]&&v[128]>=v[129]&&v[129]>=v[130]&&v[127]==v[130]+v[131],"swap attempt horizon");
   if(v[118]==0){for(int i=119;i<127;i++)eq(v[i],0,"no accepted receipt");}
   else{ok(v[120]==v[130]&&v[120]>0&&v[121]>0&&v[122]>0&&v[123]==v[4]&&v[124]<=v[5]&&v[125]<=v[6],"accepted swap exact horizon");eq(v[126],v[50]*v[51]*8,"logical default RGBA read+write");if(v[119]==1)ok(v[108]==1&&v[56]==v[122]&&v[5]==v[124]&&v[6]==v[125]&&v[53]==0,"current swap CPU/source only");}
  }
  return v;
 }
 static void surface(long[]v,int w,int h,boolean same){
  int[]q=SurfaceProbe.query();ok(q!=null&&q.length==19,"actual independent EGL query");
  eq(q[0],same?1:0,"actual draw/read match");eq(q[1],w,"draw EGL width");eq(q[2],h,"draw EGL height");eq(q[5],w,"read EGL width");eq(q[6],h,"read EGL height");
  eq(q[3],q[7],"same EGL config");eq(q[3],q[9],"context config");eq(q[4],0x3084,"EGL back buffer");eq(q[8],0x3084,"read back buffer");
  if(v[113]==1)eq(q[3],v[117],"independent actual config ID");
  for(int i=10;i<14;i++)eq(q[i],8,"RGBA8 exact");for(int i=14;i<18;i++)eq(q[i],0,"no depth/stencil/multisample");eq(q[18],0x308e,"EGL_RGB_BUFFER");
 }
 static final class Stats{
  long l,gen,route,lastRoute;int w,h,profile,steps,turns,jumps,climbs,shifts,teleports,generations,resizes,pendingResizes,draws,swaps,exactFrames,stale,invalid,foreign,cache,diagnostic;
  long pixels,allColorPositions,rgbaTraffic,drawNs,swapNs,resizeNs,peakOwner,peakMeta,peakProof,peakCpu,peakCache,peakDiag,peakDiagGpu,peakAttach;
  final ArrayList<String> generationRows=new ArrayList<>();
  Stats(int p){profile=p;l=nativeSceneOpen(41,0,0,0,19.2f,14.001f,28,p);ok(l>0,"one CPU lease");}
  long[] info(){long[]v=report(l);peakOwner=Math.max(peakOwner,v[35]);peakMeta=Math.max(peakMeta,v[49]);peakProof=Math.max(peakProof,v[74]);peakCpu=Math.max(peakCpu,v[79]);peakCache=Math.max(peakCache,v[80]);peakDiag=Math.max(peakDiag,v[81]);peakDiagGpu=Math.max(peakDiagGpu,v[82]);peakAttach=Math.max(peakAttach,v[73]);return v;}
  void createNext(int width,int height){
   gen++;w=width;h=height;ok(create(false,w,h),"actual owned pbuffer create");surface(info(),w,h,true);
   eq(nativeSceneRendererCreate(l,gen,w,h),0,"actual new monotonic generation");generations++;
   long[]before=info();
   eq(nativeSceneDefaultAcquire(l,gen,w==512?w-1:w+1,h),-1,"same dimension no implicit resize");exact(before,info(),"wrong size leaves actual scene");
   route=nativeSceneDefaultAcquire(l,gen,w,h);ok(route>lastRoute,"monotonic opaque route");lastRoute=route;surface(info(),w,h,true);
   before=info();eq(nativeSceneDefaultAcquire(l,gen,w,h),-3,"no second route");eq(nativeSceneRendererCreate(l,gen+1,w,h),-4,"no active generation takeover");exact(before,info(),"duplicate attempts unchanged");
  }
  void createNext(){int[]sz=SIZES[(int)(gen%SIZES.length)];createNext(sz[0],sz[1]);}
  void closeGl(){
   long[]old=info();
   // Route counters are direct native evidence. The long route only
   // performs one accepted explicit swap for each successful draw;
   // actual foreign draw/read surface refusals never reach blit.
   eq(old[130],old[67],"generation accepted vs complete");eq(old[128],old[130],"generation successful blits");eq(old[129],old[130],"generation successful EGL attempts");
   generationRows.add(String.format(Locale.ROOT,"{\"type\":\"generation\",\"profile\":%d,\"generation\":%d,\"width\":%d,\"height\":%d,\"complete_draws\":%d,\"accepted_swaps\":%d,\"requests\":%d,\"blit_attempts\":%d,\"swap_attempts\":%d,\"refused\":%d,\"cache_draws\":%d,\"diagnostic_draws\":%d,\"pending\":%d,\"staged\":%d,\"total\":%d,\"owner_reserved_peak\":%d,\"owner_metadata_peak\":%d,\"proof_peak\":%d,\"cache_cpu_peak\":%d,\"cache_gpu_peak\":%d,\"diagnostic_cpu_peak\":%d,\"diagnostic_gpu_peak\":%d,\"attachment_bytes\":%d}",profile,gen,w,h,old[67],old[130],old[127],old[128],old[129],old[131],old[70],old[71],old[7],old[8],old[9],old[35],old[49],old[74],old[79],old[80],old[81],old[82],old[73]));
   eq(nativeSceneRelease(l,gen),-3,"retire default before release");exact(old,info(),"early release unchanged");
   eq(nativeSceneDefaultRetire(l,gen,route),0,"exact route retire");long[]p=info();committed(old,p,"route retirement CPU");pending(old,p,"route retirement pending");
   eq(nativeSceneRelease(l,gen),0,"exact renderer release");p=info();committed(old,p,"renderer retirement CPU");pending(old,p,"renderer retirement pending");eq(p[2],0,"inactive metadata");
   ok(destroy(),"actual owned EGL destroy");ok(SurfaceProbe.query()==null,"no actual current surface after destroy");
  }
  void resize(){
   long start=System.nanoTime();long[]old=info();long oldg=gen,oldr=route;boolean pend=old[7]==1;
   closeGl();createNext();resizes++;if(pend)pendingResizes++;
   long[]v=info();committed(old,v,"resize preserves CPU");pending(old,v,"resize preserves pending");
   eq(nativeSceneDraw(l,oldg,v[6]),-4,"late old generation draw");
   eq(nativeScenePresentDefault(l,oldg,v[6],old[56],oldr,old[130]),-4,"late old generation swap");
   eq(nativeSceneDefaultRetire(l,oldg,oldr),-4,"late old route retirement");
   eq(nativeSceneControl(l,oldg,v[6],0,0,0,0,0,0),-4,"late old CPU callback");
   eq(nativeSceneContextLost(l,oldg),-4,"late prior-gen teardown callback");
   eq(nativeScenePresentDefault(l,gen,v[6],v[56],oldr,v[130]),-7,"old route serial cannot alias new generation");
   eq(nativeSceneDefaultRetire(l,gen,oldr),-7,"old route cannot retire new generation");
   if(pend){eq(nativeSceneStage(l,oldg,old[10]),-4,"late old staged callback");stale++;}
   stale+=7;exact(v,info(),"all prior-generation callbacks unchanged");
   resizeNs+=System.nanoTime()-start;
   drawPresent(); // actual current old or ready scene after recreation
  }
  void ctrl(int kind,float dt,float x,float z,float yaw,float pitch){
   long[]a=info();eq(nativeSceneControl(l,gen,a[6],kind,dt,x,z,yaw,pitch),0,"actual controller");long[]b=info();eq(b[6],a[6]+1,"movement revision");
   if(kind==1)turns++;else {steps++;if(kind==2)jumps++;}
  }
  void normalize(){long[]v=info();float yaw=lf(v[25]);float d=yaw>(float)Math.PI?(float)(2*Math.PI)-yaw:-yaw;ctrl(1,0,0,0,d,lf(v[26]));v=info();ok(lf(v[25])==0f&&lf(v[26])==0f,"exact normalized look");}
  void drawPresent(){
   long[]a=info();long t=System.nanoTime();eq(nativeSceneDraw(l,gen,a[6]),0,"complete offscreen draw");drawNs+=System.nanoTime()-t;long[]b=info();
   eq(b[56],a[56]+1,"one new complete sequence");eq(b[55],1,"current complete front");eq(b[108],1,"eligible after actual draw");
   draws++;if(b[60]==1)cache++;else {eq(b[60],2,"diagnostic");diagnostic++;}if(profile==1)eq(b[60],2,"diagnostic profile unchanged");
   byte[] color=null;
   if(w==160&&h==120){byte[]p=Scene3DHostEgl.snapshot(l,gen,false),ref=Scene3DHostEgl.snapshot(l,gen,true);ok(p!=null&&p.length==w*h*8&&Arrays.equals(p,ref),"actual independent RGBA8+D24 exact");color=Arrays.copyOf(p,w*h*4);pixels+=(long)w*h;exactFrames++;}
   presentCurrent(color);
  }
  void presentCurrent(byte[]color){
   long[]a=info();surface(a,w,h,true);ok(a[113]==1&&a[114]==route&&a[108]==1,"current source and exact route");
   if(color!=null)eq(inject(l,gen,route,0),0,"capture actual pre-swap");
   long t=System.nanoTime();eq(nativeScenePresentDefault(l,gen,a[6],a[56],route,a[130]),0,"explicit actual eglSwapBuffers accepted");swapNs+=System.nanoTime()-t;
   long[]b=info();surface(b,w,h,true);
   for(int i=127;i<=130;i++)eq(b[i],a[i]+1,"one actual default swap step");eq(b[131],a[131],"no refused increment");eq(b[119],1,"accepted receipt exact CPU horizon");eq(b[122],b[56],"exact source front seq");eq(b[124],b[5],"actual owner epoch");eq(b[125],b[6],"actual scene revision");
   if(color!=null){byte[]p=color(l,gen,route);ok(Arrays.equals(p,color),"actual pre-swap default color equals private source");ok(color(l,gen,route)==null,"single-use test capture");}
   rgbaTraffic+=b[126];allColorPositions+=(long)w*h;swaps++;
  }
  void fill(long token){
   long[]old=info();int n=0;for(;;){int r=nativeSceneStage(l,gen,token);if(r==1)break;eq(r,0,"actual bounded stage");ok(++n<=18,"staged section cap");committed(old,info(),"stage private only");}
   long[]v=info();eq(v[8],v[9],"all actual staged");eq(v[8]-old[8],n,"stage count");
  }
  void transition(int[] target,int[] dir,boolean retirement){
   long[]a=info();long token;
   if(target!=null){float[]p=spawn(target);token=nativeSceneBeginTeleport(l,gen,a[6],target[0],target[1],target[2],p[0],p[1],p[2]);}
   else token=nativeSceneBeginShift(l,gen,a[6],dir[0],dir[1],dir[2]);
   ok(token>0,"exact transition ticket");eq(nativeSceneCommit(l,gen,token),-8,"incomplete transaction");invalid++;
   if(retirement){eq(nativeSceneStage(l,gen,token),0,"one staged before lifetime retirement");long[]old=info();eq(old[8],1,"actual one staged");resize();long[]p=info();pending(old,p,"retained exact staged token");}
   fill(token);committed(a,info(),"no staged owner publication");eq(nativeSceneCommit(l,gen,token),0,"atomic actual commit");long[]b=info();
   eq(b[5],a[5]+1,"owner epoch");eq(b[6],a[6]+1,"commit revision");
   if(target!=null){float[]p=spawn(target);for(int i=0;i<3;i++){eq(b[11+i],target[i],"teleport center");eq(b[22+i],Integer.toUnsignedLong(Float.floatToRawIntBits(p[i])),"exact chosen pose");}ok(lf(b[27])==0,"teleport reset vertical");teleports++;}
   else{for(int i=19;i<=21;i++)eq(b[i],a[i],"exact keep pose global");for(int i=25;i<=27;i++)eq(b[i],a[i],"exact keep pose camera velocity");for(int i=0;i<3;i++)eq(b[11+i],a[11+i]+dir[i],"exact shifted center");shifts++;}
   eq(b[25],a[25],"yaw kept");eq(b[26],a[26],"pitch kept");if(b[54]==1)eq(b[55],0,"old front stale after commit");if(b[118]==1)eq(b[119],0,"old swap historical");
  }
  void hostile(){
   long[]a=info();eq(nativeScenePresentDefault(l,gen,a[6],a[56],route,a[130]-1),-7,"completed CAS replay");eq(nativeScenePresentDefault(l,gen,a[6],a[56]+1,route,a[130]),-5,"wrong front seq");
   eq(nativeScenePresentDefault(l,gen,a[6]-1,a[56],route,a[130]),-5,"old scene revision");eq(nativeScenePresentDefault(l,gen,a[6],a[56],route+1,a[130]),-7,"wrong route serial");exact(a,info(),"preflight stale attempts no side effects");invalid+=4;
   eq(nativeSceneBeginShift(l,gen,a[6],2,0,0),-1,"outside shift");eq(nativeSceneControl(l,gen,a[6],0,Float.NaN,0,0,0,0),-1,"invalid step");committed(a,info(),"invalid CPU no mutation");invalid+=2;
   for(int[]p:new int[][]{{1,0},{0,1},{1,1}}){ok(bind(p[0],p[1]),"actual foreign EGL surface");long[]before=info();surface(before,w,h,p[0]==p[1]);eq(nativeScenePresentDefault(l,gen,before[6],before[56],route,before[130]),-16,"foreign actual surface reject");long[]b=info();eq(b[129],before[129],"no foreign swap attempt");eq(b[130],before[130],"no foreign acceptance");eq(b[119],0,"no current receipt foreign surface");committed(a,b,"foreign surface CPU unchanged");foreign++;}
   ok(bind(0,0),"actual exact leased surface restored");drawPresent();
  }
  void end(){long[]before=info();eq(before[7],0,"ready close");closeGl();eq(nativeSceneClose(l,info()[6]),0,"explicit CPU close");ok(nativeScenePresentInfo(l)==null&&nativeSceneInfo(l)==null,"stale lease no report");}
  String json(){
   return String.format(Locale.ROOT,"{\"type\":\"route\",\"profile\":%d,\"logical_ticks\":%d,\"turns\":%d,\"jumps\":%d,\"climbs\":%d,\"shifts\":%d,\"teleports\":%d,\"generations\":%d,\"resizes\":%d,\"pending_resizes\":%d,\"draws\":%d,\"swaps\":%d,\"exact_color_depth_frames\":%d,\"exact_pixel_positions\":%d,\"accepted_surface_pixel_positions\":%d,\"logical_rgba_read_write_bytes\":%d,\"stale_callbacks\":%d,\"invalid_refusals\":%d,\"foreign_surface_refusals\":%d,\"cache_draws\":%d,\"diagnostic_draws\":%d,\"owner_reserved_peak\":%d,\"owner_metadata_peak\":%d,\"proof_peak\":%d,\"cache_cpu_peak\":%d,\"cache_gpu_peak\":%d,\"diagnostic_cpu_peak\":%d,\"diagnostic_gpu_peak\":%d,\"attachment_peak\":%d,\"draw_wall_ns\":%d,\"swap_wall_ns\":%d,\"resize_wall_ns\":%d}",profile,steps,turns,jumps,climbs,shifts,teleports,generations,resizes,pendingResizes,draws,swaps,exactFrames,pixels,allColorPositions,rgbaTraffic,stale,invalid,foreign,cache,diagnostic,peakOwner,peakMeta,peakProof,peakCpu,peakCache,peakDiag,peakDiagGpu,peakAttach,drawNs,swapNs,resizeNs);
  }
 }
 static Stats route(int profile,List<long[]>expected,List<long[]>out){
  Stats s=new Stats(profile);s.createNext();s.drawPresent();boolean climbed=false;
  for(int tick=1;tick<=N;tick++){
   int seg=(tick-1)/SEG,k=(tick-1)%SEG;
   if(k==0){if(seg>0)s.transition(CENTERS[seg],null,true);s.normalize();climbed=false;}
   else if(k%120==0)s.resize();
   float x=0,z=0;boolean jump=false;
   if(k<330&&!climbed){x=1;jump=k%36==0;if(gd(s.info()[19])>=CENTERS[seg][0]*16.0+12.25){climbed=true;x=0;jump=false;}}
   if(k==330){ok(climbed&&gd(s.info()[20])>=CENTERS[seg][1]*16.0+16.5,"actual stair crossing signed section");s.climbs++;}
   if(k==340||k==360||k==380||k==400){
    int zz=lf(s.info()[24])>=16?1:-1;int[]d=k==340?new int[]{1,1,zz}:k==360?new int[]{1,0,0}:k==380?new int[]{0,1,0}:new int[]{0,0,zz};
    s.transition(null,d,false);s.drawPresent();s.transition(null,new int[]{-d[0],-d[1],-d[2]},false);s.drawPresent();
   }
   if(k>=420){if(k%30==0)s.ctrl(1,0,0,0,k%60==0?.42f:-.19f,k%60==0?-.17f:.11f);
    switch(k/30%4){case 0:x=.4f;z=.6f;break;case 1:x=-.4f;z=.6f;break;case 2:x=0;z=-.7f;break;default:x=.6f;z=0;}jump=k%43==0;
   }
   s.ctrl(jump?2:0,DT,x,z,0,0);long[]v=trace(s.info());if(expected!=null)exact(expected.get(tick-1),v,"profile exact tick "+tick);else out.add(v);
   if(tick%30==0){s.drawPresent();if(k==SEG-1)s.hostile();}
  }
  eq(s.steps,N,"full fixed ticks");eq(s.climbs,6,"six actual stairs");eq(s.shifts,48,"exact overlap shifts");eq(s.teleports,5,"explicit far teleport transitions");
  eq(s.pendingResizes,5,"five exact pending resizes");eq(s.generations,s.resizes+1,"actual explicit generations");s.end();eq(s.generationRows.size(),s.generations,"actual generation raw rows");return s;
 }
 static int actualFailure(int kind){
  Stats s=new Stats(0);s.createNext(160,120);s.drawPresent();long token=nativeSceneBeginShift(s.l,s.gen,s.info()[6],1,0,0);ok(token>0,"pending before failure");eq(nativeSceneStage(s.l,s.gen,token),0,"stage before actual error");
  long[]a=s.info();byte[]p=Scene3DHostEgl.snapshot(s.l,s.gen,false);eq(inject(s.l,s.gen,s.route,kind),0,"actual transfer fault hook");eq(nativeScenePresentDefault(s.l,s.gen,a[6],a[56],s.route,a[130]),-13,"ambiguous actual transfer failed");long[]b=s.info();
  eq(b[128],a[128]+1,"attempted color blit");eq(b[129],a[129]+(kind==2?1:0),"actual swap call only on EGL error");eq(b[130],a[130],"no accepted swap");eq(b[118],0,"receipt cleared");eq(b[53],2,"uncertain latch");committed(a,b,"failure CPU");pending(a,b,"failure pending");ok(Arrays.equals(p,Scene3DHostEgl.snapshot(s.l,s.gen,false)),"old private front exact after error");
  eq(nativeSceneDefaultRetire(s.l,s.gen,s.route),-13,"no uncertain retire");eq(nativeSceneRelease(s.l,s.gen),-13,"no uncertain release");eq(nativeSceneRendererCreate(s.l,s.gen+1,160,120),-4,"no uncertain takeover");eq(nativeSceneContextLost(s.l,s.gen),-4,"current context cannot be known lost");
  long old=s.gen;ok(destroy(),"actual failed context destruction");ok(SurfaceProbe.query()==null,"actual no current surface");eq(nativeSceneContextLost(s.l,old),0,"trusted only after actual destroy");
  b=s.info();committed(a,b,"actual loss CPU retained");pending(a,b,"actual loss pending retained");
  s.createNext(160,120);eq(nativeSceneStage(s.l,old,token),-4,"old gen stage denied");s.fill(token);if(kind==1)eq(nativeSceneCommit(s.l,s.gen,token),0,"new gen explicit resume commit");else eq(nativeSceneCancel(s.l,s.gen,token),0,"new gen explicit cancel");s.drawPresent();s.end();return 1;
 }
 static int timeoutContract()throws Exception{
  long l=nativeSceneOpen(41,0,0,0,19.2f,14.001f,28,0);ok(l>0,"timeout CPU lease");CountDownLatch ready=new CountDownLatch(1),allow=new CountDownLatch(1),retired=new CountDownLatch(1),newOwner=new CountDownLatch(1);
  AtomicReference<Throwable> error=new AtomicReference<>();long[] ids=new long[2];CompletableFuture<Integer> result=new CompletableFuture<>();
  Thread owner=new Thread(()->{try{
   ok(create(false,160,120),"old actual owned context");eq(nativeSceneRendererCreate(l,1,160,120),0,"old native generation");ids[0]=nativeSceneDefaultAcquire(l,1,160,120);ok(ids[0]>0,"old default route");
   eq(nativeSceneDraw(l,1,report(l)[6]),0,"old actual front");long[]a=report(l);int rc=nativeScenePresentDefault(l,1,a[6],a[56],ids[0],a[130]);eq(rc,0,"actual accepted swap but reply held");ids[1]=a[130];ready.countDown();
   ok(allow.await(15,TimeUnit.SECONDS),"owner allowed to finish");a=report(l);eq(nativeScenePresentDefault(l,1,a[6],a[56],ids[0],ids[1]),-7,"lost-result exact CAS replay");
   eq(nativeSceneDefaultRetire(l,1,ids[0]),0,"owner explicit route retired");eq(nativeSceneRelease(l,1),0,"owner explicit renderer release");ok(destroy(),"owner actual teardown");retired.countDown();result.complete(rc);
   ok(newOwner.await(15,TimeUnit.SECONDS),"new actual owner ready");
   ok(create(false,160,120),"old thread unrelated current EGL");a=report(l);eq(nativeSceneDraw(l,1,a[6]),-4,"old callback no new authority");eq(nativeScenePresentDefault(l,1,a[6],a[56],ids[0],a[130]),-4,"old swap no new authority");ok(destroy(),"old unrelated destroyed");
  }catch(Throwable e){error.set(e);ready.countDown();retired.countDown();result.completeExceptionally(e);}});
  owner.setDaemon(true);owner.start();
  try{
   ok(ready.await(15,TimeUnit.SECONDS)&&error.get()==null,"owner alive and reply withheld");
   try{result.get(40,TimeUnit.MILLISECONDS);throw new AssertionError("expected actual timeout");}catch(TimeoutException expected){checks++;}
   long[]a=report(l);eq(a[130],ids[1]+1,"authoritative actual swap accepted despite held reply");eq(a[119],1,"historical CPU-current report");
   ok(create(false,64,64),"other live context while old owner waits");eq(nativeSceneRendererCreate(l,2,64,64),-4,"timeout no takeover");
   eq(nativeSceneDefaultRetire(l,1,ids[0]),-4,"timeout wrong-thread retire rejected");eq(nativeSceneRelease(l,1),-4,"timeout wrong-thread release rejected");eq(nativeSceneClose(l,a[6]),-4,"timeout CPU close protected");exact(a,report(l),"timeout stale actions leave owner state");
   ok(destroy(),"unrelated context destroyed");allow.countDown();ok(retired.await(15,TimeUnit.SECONDS)&&error.get()==null,"owner explicitly retired actual EGL");eq(result.get(15,TimeUnit.SECONDS),0,"held result now delivered");
   ok(create(false,160,120),"new actual EGL after old teardown");eq(nativeSceneRendererCreate(l,2,160,120),0,"new owner only after verified retirement");long r=nativeSceneDefaultAcquire(l,2,160,120);ok(r>ids[0],"new route serial");eq(nativeSceneDraw(l,2,report(l)[6]),0,"new complete front");
   long[]v=report(l);eq(nativeScenePresentDefault(l,2,v[6],v[56],r,v[130]),0,"new accepted swap");a=report(l);newOwner.countDown();owner.join(15000);ok(!owner.isAlive()&&error.get()==null,"late callback finished");exact(a,report(l),"late callback no new owner mutation");
   eq(nativeSceneDefaultRetire(l,2,r),0,"new route retire");eq(nativeSceneRelease(l,2),0,"new renderer release");ok(destroy(),"new actual teardown");eq(nativeSceneClose(l,report(l)[6]),0,"new explicit CPU close");
  }finally{allow.countDown();newOwner.countDown();}
  return 1;
 }
 public static void main(String[]args)throws Exception{
  System.out.println("{\"type\":\"metadata\",\"schema\":1,\"scope\":\"host_jni_owned_egl_pbuffer_not_display\",\"logical_ticks_per_second\":60,\"same_size_exact_pixel_check\":[160,120]}");
  ArrayList<long[]>trace=new ArrayList<>(N);Stats a=route(0,null,trace),b=route(1,trace,new ArrayList<>());eq(trace.size(),N,"all logical CPU tick parity");
  for(int i:new int[]{a.steps-b.steps,a.turns-b.turns,a.jumps-b.jumps,a.shifts-b.shifts,a.teleports-b.teleports,a.resizes-b.resizes,a.draws-b.draws,a.swaps-b.swaps,a.exactFrames-b.exactFrames})eq(i,0,"same actual logical route work");
  eq(a.rgbaTraffic,b.rgbaTraffic,"same swap traffic");eq(a.pixels,b.pixels,"same exact pixel samples");for(String row:a.generationRows)System.out.println(row);System.out.println(a.json());for(String row:b.generationRows)System.out.println(row);System.out.println(b.json());
  int faults=actualFailure(1)+actualFailure(2);int timeouts=timeoutContract();
  System.out.println("{\"type\":\"end\",\"status\":\"ok\",\"pose_parity_ticks\":"+N+",\"actual_error_retirements\":"+faults+",\"held_reply_timeout_no_takeover\":"+timeouts+",\"checks\":"+checks+"}");
 }
}
