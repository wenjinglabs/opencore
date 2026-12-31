// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.lang.management.ManagementFactory;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
/** Exact same D224/F256 host JNI route work; no player saves or Android FPS. */
public final class CombinedRouteCpu {
 static final int W=160,H=120;
 static final long G=1;
 static boolean finite;
 static long s;
 static long[] v;
 static long digest=0xcbf29ce484222325L;
 static final java.lang.management.ThreadMXBean cpu=ManagementFactory.getThreadMXBean();
 static void req(boolean x,String label){if(!x)throw new AssertionError(label);}
 static long[] info(){long[] a=finite?FiniteScene3DPreview.nativeFinite3DInfo(s):EditableScene3DPreview.nativeEditable3DInfo(s);
  req(a!=null&&a.length==(finite?256:224)&&a[0]==(finite?3:2)&&a[1]==s&&a[139]==0,"exact typed scope");return a;}
 static void proof(long[] a){for(int i:new int[]{6,11,12,13,19,20,21,22,23,24,25,26,27,32,33,34,43,44,83,84,85,86,87,88,89,90,91,92,133,134,135,138})digest=(digest^a[i])*0x100000001b3L;
  if(finite)for(int i:new int[]{225,226,227,228,229,230})digest=(digest^a[i])*0x100000001b3L;}
 static void move(int i){
  int kind=i%4==0?1:0;
  float dt=kind==0?1f/30f:0f,x=kind==0?((i&8)==0?0.1f:-0.1f):0f,z=kind==0?((i&16)==0?0.08f:-0.08f):0f,yaw=kind==1?((i&4)==0?0.001f:-0.001f):0f;
  int r=finite?FiniteScene3DPreview.nativeFinite3DControl(s,G,v[6],v[133],v[135],kind,dt,x,z,yaw,0):EditableScene3DPreview.nativeEditable3DControl(s,G,v[6],v[133],v[135],kind,dt,x,z,yaw,0);
  req(r==0,"authoritative control "+r);v=info();proof(v);}
 static void teleport(int i){
  boolean far=(i&1)==0;
  int x=far?1874999:-1,y=far?62:-2,z=far?-1874999:-1;
  float fx=far?19.2f:12.2f,fy=far?14.001f:17.001f,fz=12.2f;
  long t=finite?FiniteScene3DPreview.nativeFinite3DBeginTeleport(s,G,v[6],v[133],v[135],x,y,z,fx,fy,fz):EditableScene3DPreview.nativeEditable3DBeginTeleport(s,G,v[6],v[133],v[135],x,y,z,fx,fy,fz);
  req(t>0,"actual begin teleport "+t);
  long[] stage=info();req(stage[7]==1&&stage[9]==18&&stage[10]==t,"exact staged18");
  for(int k=0;k<18;k++){int rc=finite?FiniteScene3DPreview.nativeFinite3DStage(s,G,t,k):EditableScene3DPreview.nativeEditable3DStage(s,G,t,k);req(rc==0,"actual stage "+rc);}
  int c=finite?FiniteScene3DPreview.nativeFinite3DCommit(s,G,t,18):EditableScene3DPreview.nativeEditable3DCommit(s,G,t,18);
  req(c==0,"actual commit "+c);v=info();req(v[7]==0&&v[11]==x&&v[12]==y&&v[13]==z,"exact target");
  proof(v);}
 public static void main(String[] args)throws Exception{
  req(args.length==3,"route workload private-root");finite=args[0].equals("F256");req(finite||args[0].equals("D224"),"route");
  String mode=args[1];req(mode.equals("hot")||mode.equals("cold"),"workload");
  Path p=Path.of(args[2]);Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxrwx--x"));
  Context context=new Context(p.toFile());
  req(cpu.isCurrentThreadCpuTimeSupported(),"thread CPU clock");cpu.setThreadCpuTimeEnabled(true);
  s=finite?FiniteScene3DPreview.nativeFinite3DOpen(context,true,41,-1,-2,-1,8.2f,16.001f,12.2f,0):EditableScene3DPreview.nativeEditable3DOpen(context,true,41,-1,-2,-1,8.2f,16.001f,12.2f,0);req(s>0,"open "+s);
  req(finite?FiniteScene3DHostEgl.create(false,W,H):EditableScene3DHostEgl.create(false,W,H),"real EGL");
  int c=finite?FiniteScene3DPreview.nativeFinite3DRendererCreate(s,G,W,H):EditableScene3DPreview.nativeEditable3DRendererCreate(s,G,W,H);req(c==0,"renderer create");v=info();
  // Deliberate bounded warmup; no save, no matter or inventory mutation.
  int warm=mode.equals("hot")?128:2;
  for(int i=0;i<warm;i++){if(mode.equals("hot"))move(i);else teleport(i);}
  digest=0xcbf29ce484222325L;
  int n=mode.equals("hot")?512:8;
  long c0=cpu.getCurrentThreadCpuTime(),w0=System.nanoTime();
  for(int i=0;i<n;i++){if(mode.equals("hot"))move(i);else teleport(i);}
  long wall=System.nanoTime()-w0,cpuNs=cpu.getCurrentThreadCpuTime()-c0;
  req(cpuNs>0&&wall>0&&v[138]==0,"positive counters no mutation");
  int rel=finite?FiniteScene3DPreview.nativeFinite3DRelease(s,G):EditableScene3DPreview.nativeEditable3DRelease(s,G);
  req(rel==0,"strict GL release");req(finite?FiniteScene3DHostEgl.destroy():EditableScene3DHostEgl.destroy(),"EGL destroy");
  v=info();int close=finite?FiniteScene3DPreview.nativeFinite3DClose(s,v[6],v[133],v[135]):EditableScene3DPreview.nativeEditable3DClose(s,v[6],v[133],v[135]);req(close==0,"clean close");
  System.out.printf("RESULT,%s,%s,%d,%d,%d,%016x%n",args[0],mode,n,cpuNs,wall,digest);
 }
}
