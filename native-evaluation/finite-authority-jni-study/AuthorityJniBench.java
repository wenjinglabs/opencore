package io.opencore.voxelpreview;
import android.content.Context;
import java.io.*;
import java.lang.management.ManagementFactory;
import java.nio.*;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;

/** Exact selected finite JNI call patterns; host EGL owner, no timed draw/swap. */
public final class AuthorityJniBench {
 static final int W=160,H=120;static final long G=1;
 static final String[] ROUTES={"info_only","info_checked","step_pre","look_pre","mixed_pre","step_post","mixed_checked","stale_pre","stale_cached"};
 static final java.lang.management.ThreadMXBean MX=ManagementFactory.getThreadMXBean();
 static final com.sun.management.ThreadMXBean AMX=MX instanceof com.sun.management.ThreadMXBean ? (com.sun.management.ThreadMXBean)MX:null;
 static void check(boolean x,String m){if(!x)throw new AssertionError(m);}
 static void eq(long x,long y,String m){if(x!=y)throw new AssertionError(m+" "+x+" != "+y);}
 static long mix(long h,long x){return Long.rotateLeft(h,7)*0x9e3779b97f4a7c15L^x;}
 static long cpu(){return MX.getCurrentThreadCpuTime();}
 static long alloc(){return AMX==null?-1:AMX.getThreadAllocatedBytes(Thread.currentThread().threadId());}
 static Path primary(Path p){return p.resolve("opencore-nwp-private-v2-3d/native-inventory-world-pair-v2-3d/world.nwp2");}
 static byte[] prior(long[] v){ByteBuffer b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=142;i<146;i++)b.putLong(v[i]);return b.array();}
 static void removeFixture(Path p)throws IOException{
  // Only fresh host test subtree created by this harness, after exact close.
  try(var walk=Files.walk(p)){for(Path x:walk.sorted(Comparator.reverseOrder()).toList())Files.delete(x);}
 }
 static long[] raw(long s){long[] v=nativeFinite3DInfo(s);check(v!=null&&v.length==256,"F256 report");eq(v[0],3,"schema");eq(v[1],s,"lease");eq(v[132],2,"pair schema");eq(v[224],1,"stock extension");return v;}
 static FiniteScene3DInfo decoded(long[] v,long s){FiniteScene3DInfo a=FiniteScene3DInfo.checked(v,s);check(a!=null,"selected .25 strict info decoder");return a;}
 static long[] normalized(long[] v,long s,long owner){
  eq(v[1],s,"normalized live lease");eq(v[4],owner,"normalized live owner");
  long[] a=v.clone();a[1]=1;a[4]=1;
  // Owner references only, all other fields including actual route/swap
  // metadata left exact; timed no front/route.
  for(int i:new int[]{57,123,177,190})if(a[i]!=0){eq(a[i],owner,"owner reference "+i);a[i]=1;}
  return a;
 }
 static void writeInfo(DataOutputStream o,long[] v,long s,long owner)throws IOException{
  if(o==null)return;o.writeInt(v.length);for(long x:normalized(v,s,owner))o.writeLong(x);
 }
 static long digestInfo(long[] v,long s,long owner){long h=0;for(long x:normalized(v,s,owner))h=mix(h,x);return h;}
 static long observe(long h,long[] v){return mix(mix(mix(mix(mix(mix(h,v[6]),v[133]),v[135]),v[22]),v[25]),v[230]);}
 static long observe(long h,FiniteScene3DInfo v){return mix(mix(mix(mix(mix(mix(h,v.scene()),v.live()),v.operation()),v.at(22)),v.at(25)),v.slate());}
 static final class Fixture {
  final Path dir;final long s,owner;final long[] initial;final byte[] wire;
  Fixture(Path root)throws Exception{
   dir=Files.createTempDirectory(root,"case.");Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwxrwx--x"));
   s=nativeFinite3DOpen(new Context(dir.toFile()),true,41,-1,-2,-1,8.2f,16.001f,12.2f,0);check(s>0,"fresh finite open");
   eq(nativeFinite3DRendererCreate(s,G,W,H),0,"renderer create current context");
   initial=raw(s);owner=initial[4];check(owner>0,"owner id");eq(initial[2],G,"active gen");eq(initial[229],0,"empty amber");eq(initial[230],8,"starter slate");
   eq(initial[54],0,"no front");eq(initial[113],0,"no default route");
   decoded(initial,s);wire=Files.readAllBytes(primary(dir));
  }
  void finish(long[] v,Counts c)throws Exception{
   eq(v[6],initial[6]+c.accept,"scene exact");eq(v[83],initial[83]+c.accept,"steps exact");eq(v[84],initial[84]+c.look,"look exact");eq(v[85],initial[85]+c.jump,"jump exact");
   eq(v[4],owner,"owner unchanged");eq(v[5],initial[5],"epoch unchanged");eq(v[133],initial[133],"pair live unchanged");eq(v[134],initial[134],"saved unchanged");eq(v[135],initial[135],"op unchanged");
   eq(v[225],initial[225],"delta unchanged");eq(v[227],initial[227],"inventory revision unchanged");eq(v[229],0,"amber untouched");eq(v[230],8,"slate untouched");
   eq(v[54],0,"no timed front");eq(v[113],0,"no timed default route");eq(v[66],0,"no draws");eq(v[130],0,"no swaps");eq(v[153],0,"no edit attempts");
   check(Arrays.equals(wire,Files.readAllBytes(primary(dir))),"no implicit save");
   eq(nativeFinite3DRelease(s,G),0,"renderer release");long[] q=raw(s);eq(q[2],0,"released");eq(nativeFinite3DClose(s,q[6],q[133],q[135]),0,"clean close");check(nativeFinite3DInfo(s)==null,"retired lease");
   removeFixture(dir);
  }
 }
 static final class Counts {long info,control,accept,stale,look,jump;}
 static long[] info(Fixture f,Counts c,DataOutputStream capture)throws IOException{c.info++;long[] v=raw(f.s);writeInfo(capture,v,f.s,f.owner);return v;}
 static int kind(String route,int i){
  if(route.equals("look_pre"))return 1;
  if(route.equals("mixed_pre")||route.equals("mixed_checked"))return i%11==0?1:i%23==0?2:0;
  return 0;
 }
 static int control(Fixture q,Counts c,String route,int i,long r,long d,long o,boolean stale,DataOutputStream capture)throws IOException{
  int k=kind(route,i);float dt=k==1?0f:0.016f,x=0f,z=0f,yaw=0f,pitch=0f;
  if(k==1){yaw=i%2==0?.004f:-.003f;pitch=i%3==0?.002f:-.001f;}
  else if(route.equals("mixed_pre")||route.equals("mixed_checked")){
   switch(i&7){case 0:x=1;break;case 1:z=1;break;case 2:x=-1;break;case 3:z=-1;break;case 4:x=1;z=1;break;case 5:x=-1;z=1;break;case 6:break;default:x=1;z=-1;}
  }else{switch((i/128)&3){case 0:x=1;break;case 1:z=1;break;case 2:x=-1;break;default:z=-1;}}
  c.control++;int rc=nativeFinite3DControl(q.s,G,stale?r-1:r,d,o,k,dt,x,z,yaw,pitch);eq(rc,stale?-5:0,"actual control rc");
  if(stale)c.stale++;else{c.accept++;if(k==1)c.look++;if(k==2)c.jump++;}
  if(capture!=null)capture.writeInt(rc);return rc;
 }
 static long loop(Fixture f,String route,int n,Counts c,DataOutputStream capture)throws IOException{
  long h=0;long[] previous=f.initial;
  FiniteScene3DInfo db=route.equals("mixed_checked")?decoded(previous,f.s):null;
  for(int i=0;i<n;i++){
   switch(route){
    case "info_only":h=observe(h,info(f,c,capture));break;
    case "info_checked":h=observe(h,decoded(info(f,c,capture),f.s));break;
    case "step_pre":case "look_pre":case "mixed_pre":case "stale_pre":{
     long[] v=info(f,c,capture);h=observe(h,v);h=mix(h,control(f,c,route,i,v[6],v[133],v[135],route.equals("stale_pre"),capture));break;
    }
    case "step_post":{
     h=mix(h,control(f,c,route,i,previous[6],previous[133],previous[135],false,capture));
     previous=info(f,c,capture);h=observe(h,previous);break;
    }
    case "mixed_checked":{
     h=mix(h,control(f,c,route,i,db.scene(),db.live(),db.operation(),false,capture));
     FiniteScene3DInfo now=decoded(info(f,c,capture),f.s);
     check(db.sameIdentity(now)&&db.sameDurable(now)&&db.sameSelection(now),"checked authority stable");eq(now.scene(),db.scene()+1,"checked next scene");
     db=now;h=observe(h,db);break;
    }
    case "stale_cached":h=mix(h,control(f,c,route,i,previous[6],previous[133],previous[135],true,capture));break;
    default:throw new AssertionError("route");
   }
  }
  long ni=route.equals("stale_cached")?0:n,nc=route.startsWith("info_")?0:n,ns=route.startsWith("stale_")?n:0;
  eq(c.info,ni,"Java info count");eq(c.control,nc,"Java control count");eq(c.stale,ns,"Java stale count");eq(c.accept,nc-ns,"Java accepted count");return h;
 }
 static void bench(Path root,boolean profile)throws Exception{
  check(FiniteScene3DHostEgl.create(false,W,H),"host explicit pbuffer context");
  try(BufferedReader in=new BufferedReader(new InputStreamReader(System.in))){
   for(String line;(line=in.readLine())!=null&&!line.isBlank();){
    String[] a=line.trim().split(" ");check(a.length==2&&Arrays.asList(ROUTES).contains(a[0]),"case");String route=a[0];int n=Integer.parseInt(a[1]);check(n>=1&&n<=32768,"bounded operations");
    Fixture f=new Fixture(root);Counts c=new Counts();if(profile)AuthorityProfile.start();
    long alloc0=alloc(),cpu0=cpu(),wall0=System.nanoTime();long h=loop(f,route,n,c,null);
    long wall=System.nanoTime()-wall0,cp=cpu()-cpu0,ab=alloc()-alloc0;long[] profileCounts=profile?AuthorityProfile.stop():null;
    long[] last=raw(f.s);h=mix(h,digestInfo(last,f.s,f.owner));f.finish(last,c);
    if(profile){check(profileCounts!=null&&profileCounts.length==6,"native source count shape");eq(profileCounts[0],c.info,"native info");eq(profileCounts[1],c.control,"native control");eq(profileCounts[3],profileCounts[4],"owner/key");eq(profileCounts[3],profileCounts[5],"owner/entry");
     System.out.printf(Locale.ROOT,"%s,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%016x%n",route,n,c.info,c.control,c.accept,c.stale,profileCounts[0],profileCounts[1],profileCounts[2],profileCounts[3],profileCounts[4],profileCounts[5],h);
    }else{check(cp>0&&wall>0&&ab>=0,"host thread timing/allocation supported");System.out.printf(Locale.ROOT,"%d,%d,%d,%016x,%d,%d,%d,%d,%d%n",cp,wall,ab,h,n,c.info,c.control,c.accept,c.stale);}
    System.out.flush();
   }
  }finally{check(FiniteScene3DHostEgl.destroy(),"explicit context teardown");}
 }
 static void oracle(Path root,Path output)throws Exception{
  try(DataOutputStream w=new DataOutputStream(new BufferedOutputStream(Files.newOutputStream(output)))){
   check(FiniteScene3DHostEgl.create(false,W,H),"host context oracle");
   for(String route:ROUTES){Fixture f=new Fixture(root);w.writeUTF(route);w.writeInt(256);writeInfo(w,f.initial,f.s,f.owner);Counts c=new Counts();
    long h=loop(f,route,256,c,w);long[] last=raw(f.s);writeInfo(w,last,f.s,f.owner);
    // Strict actual BAD/stale/GL gates: no accepted control, raw state exact.
    int[] refused={
      nativeFinite3DControl(f.s,G,last[6],last[133],last[135],0,Float.NaN,0,0,0,0),
      nativeFinite3DControl(f.s,G,last[6],last[133],last[135],0,0.2f,0,0,0,0),
      nativeFinite3DControl(f.s,G,last[6],last[133],last[135],1,0.01f,0,0,0,0),
      nativeFinite3DControl(f.s,G,last[6],last[133]+1,last[135],0,0.016f,1,0,0,0),
      nativeFinite3DControl(f.s,G,last[6],last[133],last[135]+1,0,0.016f,1,0,0,0),
      nativeFinite3DControl(f.s,G+1,last[6],last[133],last[135],0,0.016f,1,0,0,0)
    };
    int[] expected={-1,-1,-1,-5,-5,-4};check(Arrays.equals(refused,expected),"strict native refusals");
    for(int x:refused)w.writeInt(x);check(Arrays.equals(last,raw(f.s)),"BAD/stale/gen unchanged");
    w.writeLong(h);f.finish(last,c);
   }
   check(FiniteScene3DHostEgl.destroy(),"oracle context teardown");
   // Untimed accepted-swap authority for real craft/place/save and
   // exact reference pixels. These existing fixture helpers invoke
   // same selected JNI; no rendering is used in normal timing.
   Path p=Finite3DHostTest.dir(root,"real-edit-save");long s=Finite3DHostTest.open(p,true);check(s>0,"edit open");long owner=raw(s)[4];
   Finite3DHostTest.egl();Finite3DHostTest.begin(s,G);
   byte[] px=Finite3DHostTest.frame(s,G);w.writeInt(px.length);w.write(px);writeInfo(w,raw(s),s,owner);
   Finite3DHostTest.craftCheck(s,G);Finite3DHostTest.aim(s,G);px=Finite3DHostTest.frame(s,G);w.writeInt(px.length);w.write(px);
   Finite3DHostTest.placeCheck(s,G,-2,15);px=Finite3DHostTest.frame(s,G);w.writeInt(px.length);w.write(px);writeInfo(w,raw(s),s,owner);
   Finite3DHostTest.save(s,G,0);long[] saved=raw(s);writeInfo(w,saved,s,owner);byte[] wire=Files.readAllBytes(primary(p));Finite3DHostTest.wire(wire,3,2,1,0,6,saved);w.writeInt(wire.length);w.write(wire);
   Finite3DHostTest.retire(s,G);Finite3DHostTest.close(s);
   long reopened=Finite3DHostTest.open(p,false);check(reopened>0,"exact reopen");long[] rv=raw(reopened);eq(rv[229],0,"reopened amber");eq(rv[230],6,"no refill");eq(rv[133],3,"reopened gen");check(Arrays.equals(wire,Files.readAllBytes(primary(p))),"reopened exact wire");
   writeInfo(w,rv,reopened,rv[4]);Finite3DHostTest.close(reopened);removeFixture(p);
  }
  System.out.println("PASS 9 actual JNI trajectories x256, full Info256/status exact captures, strict BAD/stale/gen unchanged, real accepted-swap craft/place/save/reopen stock/Wire and RGBA+D24 reference");
 }
 public static void main(String[] args)throws Exception{
  check(args.length>=2,"mode and test-only scratch path");Path root=Path.of(args[1]);check(Files.isDirectory(root),"test root");
  check(MX.isCurrentThreadCpuTimeSupported(),"thread CPU clock");MX.setThreadCpuTimeEnabled(true);check(AMX!=null&&AMX.isThreadAllocatedMemorySupported(),"thread Java alloc supported");AMX.setThreadAllocatedMemoryEnabled(true);
  switch(args[0]){case "oracle":oracle(root,Path.of(args[2]));break;case "bench":bench(root,false);break;case "profile":bench(root,true);break;default:throw new AssertionError("mode");}
 }
}
