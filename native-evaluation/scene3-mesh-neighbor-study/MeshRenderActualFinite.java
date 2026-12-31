// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.file.*;
import java.util.*;
import static io.opencore.voxelpreview.Finite3DHostTest.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
import static io.opencore.voxelpreview.BenchActualFinite.*;
/** Actual selected-vs-candidate CPU/wall draw + explicit accepted pbuffer swap.
 * Same profile/scene/actions as actual forwarding trace. Exact all pixels
 * outside timed range. Retained cold-cache stages, JVM warmed separately. */
public final class MeshRenderActualFinite {
 static void frame(long s,long g,int p,String label,boolean report)throws Exception{
  long[] v=info(s);long c0=clock.getCurrentThreadCpuTime(),w0=System.nanoTime();
  int rc=nativeFinite3DDraw(s,g,v[6],v[133],v[135],v[151]);long w1=System.nanoTime(),c1=clock.getCurrentThreadCpuTime();eq(rc,0);
  long[] f=info(s);eq(f[60],p==0?1:2);eq(f[61],18);eq(f[108],1);
  eq(FiniteScene3DHostEgl.inject(s,g,0,false),0);long c2=clock.getCurrentThreadCpuTime(),w2=System.nanoTime();
  rc=nativeFinite3DPresentDefault(s,g,f[6],f[133],f[135],f[151],f[56],f[114],f[130]);long w3=System.nanoTime(),c3=clock.getCurrentThreadCpuTime();eq(rc,0);
  long[] a=info(s);eq(a[152],1);byte[] b=FiniteScene3DHostEgl.snapshot(s,g,0),ref=FiniteScene3DHostEgl.snapshot(s,g,1);eq(b.length,W*H*8);equal(b,ref);equal(Arrays.copyOf(b,W*H*4),FiniteScene3DHostEgl.snapshot(s,g,2));
  if(report){ok(c1>c0&&w1>w0&&c3>c2&&w3>w2);System.out.printf(Locale.ROOT,"FRAME,%d,%s,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%s,%s%n",p,label,c1-c0,w1-w0,c3-c2,w3-w2,c3-c0,w3-w0,f[60],f[61],f[62],f[63],f[64],f[65],hash(b),state(a));}
 }
 static void route(Path root,int p,boolean report)throws Exception{
  Path q=dir(root,"profile-"+p);long s=nativeFinite3DOpen(new Context(q.toFile()),true,41,-1,-2,-1,8.2f,16.001f,12.2f,p);ok(s>0);egl();begin(s,1);
  frame(s,1,p,"cold",report);frame(s,1,p,"stationary1",report);frame(s,1,p,"stationary2",report);aim(s,1);frame(s,1,p,"aim",report);craftCheck(s,1);frame(s,1,p,"crafted",report);
  placeCheck(s,1,-2,15);frame(s,1,p,"placed",report);frame(s,1,p,"edited_stay",report);save(s,1,0);
  stream(s,1,1874999,62,-1874999,19.2f,14.001f,12.2f);frame(s,1,p,"far",report);frame(s,1,p,"far_stay",report);
  stream(s,1,-1,-2,-1,12.2f,17.001f,12.2f);frame(s,1,p,"return",report);retire(s,1);close(s);
 }
 public static void main(String[]args)throws Exception{
  ok(args.length==1);ok(clock.isCurrentThreadCpuTimeSupported());clock.setThreadCpuTimeEnabled(true);Path root=Path.of(args[0]);Path warm=dir(root,"warm"),measured=dir(root,"measured");
  route(warm,0,false);route(warm,1,false);route(measured,0,true);route(measured,1,true);
  System.err.println("PASS 20 measured actual frame/swap, 20 discarded warm frames, exact RGBA+D24/private and default preswap, no physical GPU timing");
 }
}
