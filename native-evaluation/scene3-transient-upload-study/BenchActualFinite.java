// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.lang.management.*;
import java.nio.*;
import java.nio.file.*;
import java.security.MessageDigest;
import java.util.*;
import static io.opencore.voxelpreview.Finite3DHostTest.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
/** Actual selected-vs-candidate F256 route, CPU/WALL only. No trace hook. */
public final class BenchActualFinite{
 static final ThreadMXBean clock=ManagementFactory.getThreadMXBean();
 static final int COUNT=32,WARM=8;
 static String hash(byte[] p)throws Exception{return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(p));}
 static String state(long[] v)throws Exception{
  ByteBuffer b=ByteBuffer.allocate(8*128).order(ByteOrder.LITTLE_ENDIAN);
  // Actual exact current owner/epoch/revision, local/global pose, renderer
  // receipt/counts/memory, accepted swap and pair/inventory horizons.
  for(int i:new int[]{4,5,6,7,11,12,13,16,17,18,19,20,21,22,23,24,25,26,27,31,32,33,34,41,42,43,44,45,46,47,48,49,50,51,53,54,55,56,57,58,59,60,61,62,63,64,65,66,67,68,69,70,71,72,73,74,75,76,77,78,79,80,81,82,83,84,85,86,87,88,89,90,91,92,108,113,114,118,119,120,122,124,125,126,127,128,129,130,131,133,134,135,138,139,150,151,152,153,225,226,227,228,229,230})b.putLong(v[i]);
  return hash(Arrays.copyOf(b.array(),b.position()));
 }
 static void look(long s,long g,int i){long[]v=info(s);eq(nativeFinite3DControl(s,g,v[6],v[133],v[135],1,0,0,0,(i&1)==0?0.003f:-0.003f,0),0);}
 static void one(long s,long g,int profile,String work,int i,boolean report)throws Exception{
  if(work.equals("look"))look(s,g,i);
  long[] v=info(s);
  long c0=clock.getCurrentThreadCpuTime(),w0=System.nanoTime();
  int rc=nativeFinite3DDraw(s,g,v[6],v[133],v[135],v[151]);
  long w1=System.nanoTime(),c1=clock.getCurrentThreadCpuTime();eq(rc,0);
  long[] f=info(s);eq(f[60],profile==0?1:2);eq(f[61],18);eq(f[108],1);
  eq(FiniteScene3DHostEgl.inject(s,g,0,false),0);
  long c2=clock.getCurrentThreadCpuTime(),w2=System.nanoTime();
  rc=nativeFinite3DPresentDefault(s,g,f[6],f[133],f[135],f[151],f[56],f[114],f[130]);
  long w3=System.nanoTime(),c3=clock.getCurrentThreadCpuTime();eq(rc,0);
  long[] a=info(s);eq(a[152],1);eq(a[138],0);eq(a[229],0);eq(a[230],8);
  // Actual completed private front, independent reference and exact
  // accepted preswap color outside timers, every frame.
  byte[] pixel=FiniteScene3DHostEgl.snapshot(s,g,0),reference=FiniteScene3DHostEgl.snapshot(s,g,1);
  eq(pixel.length,W*H*8);equal(pixel,reference);equal(Arrays.copyOf(pixel,W*H*4),FiniteScene3DHostEgl.snapshot(s,g,2));
  if(report){
   ok(c1>c0&&w1>w0&&c3>c2&&w3>w2);
   System.out.printf(Locale.ROOT,"SAMPLE,%d,%s,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%s,%s%n",profile,work,i,c1-c0,w1-w0,c3-c2,w3-w2,c3-c0,w3-w0,f[60],f[61],f[62],f[63],f[64],hash(pixel),state(a));
  }
 }
 public static void main(String[]args)throws Exception{
  ok(args.length==3);int profile=Integer.parseInt(args[0]);String work=args[1];ok(profile==0||profile==1);ok(work.equals("steady")||work.equals("look"));
  ok(clock.isCurrentThreadCpuTimeSupported());clock.setThreadCpuTimeEnabled(true);
  Path p=dir(Path.of(args[2]),"synthetic");long s=nativeFinite3DOpen(new Context(p.toFile()),true,41,-1,-2,-1,8.2f,16.001f,12.2f,profile);ok(s>0);egl();begin(s,1);
  for(int i=0;i<WARM;i++)one(s,1,profile,work,i,false);
  for(int i=0;i<COUNT;i++)one(s,1,profile,work,i,true);
  retire(s,1);close(s);
  System.err.println("PASS actual exact F256 draw/accepted swap and per-frame RGBA+D24 reference; software host CPU/wall only.");
 }
}
