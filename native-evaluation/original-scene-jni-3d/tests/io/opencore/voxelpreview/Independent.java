// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.*;
import static io.opencore.voxelpreview.OriginalScene3DPreview.*;
import static io.opencore.voxelpreview.Scene3DHostEgl.*;
final class Independent{
 static int n;static void ok(boolean v){if(!v)throw new AssertionError("scene independent "+n);n++;}
 static void eq(long a,long b){ok(a==b);}
 static long[] info(long s){long[] v=nativeSceneInfo(s);ok(v!=null&&v.length==112&&v[1]==s);return v;}
 static byte[] image(long s,long g){byte[] a=snapshot(s,g,false);ok(a!=null&&a.length==153600);return a;}
 static void same(byte[] a,byte[] b){ok(Arrays.equals(a,b));}
 static void draw(long s,long g){eq(nativeSceneDraw(s,g,info(s)[6]),0);}
 static void copy(long s,long g,long t){long[] v=info(s);eq(nativeSceneCopyCurrent(s,g,v[6],v[56],t),0);same(image(s,g),snapshotCopy(s,g));}
 static void mainFlow(int profile)throws Exception{
  long s=nativeSceneOpen(41,0,0,0,19.2f,14.001f,28,profile);ok(s>0);ok(create(0));eq(nativeSceneRendererCreate(s,10,160,120),0);
  long t=nativeSceneCopyTargetCreate(s,10,160,120,153600);ok(t>0);draw(s,10);byte[] a=image(s,10);copy(s,10,t);long[] before=info(s);eq(before[106],1);
  long p=nativeSceneBeginTeleport(s,10,before[6],-11,-2,23,19.2f,14.001f,12);ok(p>0);
  eq(nativeSceneStage(s,10,p),0);long[] pending=info(s);eq(pending[6],before[6]);eq(pending[55],1);eq(pending[108],1);copy(s,10,t);same(a,snapshotCopy(s,10));
  eq(nativeSceneCommit(s,10,p),-8);eq(nativeSceneCancel(s,10,p),0);eq(info(s)[6],before[6]);copy(s,10,t);eq(info(s)[106],3);
  eq(nativeSceneCopyTargetClose(s,10,t),0);eq(nativeSceneCopyCurrent(s,10,before[6],before[56],t),-7);ok(snapshotCopy(s,10)==null);
  long t2=nativeSceneCopyTargetCreate(s,10,160,120,153600);ok(t2>t);copy(s,10,t2);eq(info(s)[106],1);
  // No CPU revision change, so historical front remains CPU-current,
  // but last attempted draw failed and cannot authorize a copy.
  eq(inject(s,10,1),0);eq(nativeSceneDraw(s,10,before[6]),-11);long[] error=info(s);eq(error[55],1);eq(error[108],0);eq(error[101],0);same(a,image(s,10));same(a,snapshotCopy(s,10));
  eq(nativeSceneCopyCurrent(s,10,before[6],before[56],t2),-15);eq(nativeSceneReset(s,10),0);eq(info(s)[108],0);eq(nativeSceneCopyCurrent(s,10,before[6],before[56],t2),-15);
  draw(s,10);copy(s,10,t2);eq(info(s)[106],2);same(a,snapshotCopy(s,10));
  // Foreign EGL same thread cannot manipulate target or CPU, retirement only after actual context teardown.
  ok(create(1));ok(makeCurrent(1));long[] old=info(s);eq(nativeSceneCopyTargetClose(s,10,t2),-4);eq(nativeSceneRelease(s,10),-4);ok(Arrays.equals(old,info(s)));ok(makeCurrent(0));ok(destroy(1));
  long pending2=nativeSceneBeginTeleport(s,10,info(s)[6],-9,2,9,19.2f,14.001f,12);ok(pending2>0);eq(nativeSceneStage(s,10,pending2),0);
  eq(nativeSceneContextLost(s,10),-4);ok(destroy(0));eq(nativeSceneContextLost(s,10),0);long[] retired=info(s);eq(retired[2],0);eq(retired[54],0);eq(retired[96],0);eq(retired[108],0);eq(retired[7],1);eq(retired[8],1);
  eq(nativeSceneCancel(s,0,pending2),0);eq(nativeSceneClose(s,retired[6]),0);ok(nativeSceneInfo(s)==null);
 }
 public static void main(String[] args)throws Exception{mainFlow(0);mainFlow(1);System.out.println("PASS "+n+" independent real 3D JNI pending current-copy/retired cancel, historical front vs eligibility, recreate target serial, same-context foreign EGL and exact retirement guards");}
}
