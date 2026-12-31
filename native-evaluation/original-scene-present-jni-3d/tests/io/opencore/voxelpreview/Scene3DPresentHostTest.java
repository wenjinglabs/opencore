// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.*;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.OriginalScene3DPreview.*;
import static io.opencore.voxelpreview.Scene3DPresentHostEgl.*;
/** Actual default pbuffer color, successful explicit EGL swap acceptance,
 * exact immutable counters/receipt; never claims a displayed frame. */
public final class Scene3DPresentHostTest {
 static int checks,swaps,pixels;static synchronized void ok(boolean v,String l){checks++;if(!v)throw new AssertionError(l);}
 static void eq(long a,long b,String l){ok(a==b,l+" got="+a+" want="+b);}
 static long[] info(long s){
  long[] v=nativeScenePresentInfo(s);ok(v!=null&&v.length==132&&v[1]==s&&v[112]==1,"extended atomic report");
  ok(Arrays.equals(Arrays.copyOf(v,112),nativeSceneInfo(s)),"exact old112 prefix");
  if(v[113]==0){for(int i=114;i<132;i++)eq(v[i],0,"no route zeros");}
  else{ok(v[2]>0&&v[114]>0&&v[115]==v[50]&&v[116]==v[51]&&v[117]>0,"actual exact config/route");
   ok(v[127]>=v[128]&&v[128]>=v[129]&&v[129]>=v[130]&&v[127]==v[130]+v[131],"exact attempt horizon");
   if(v[118]==0){for(int i=119;i<127;i++)eq(v[i],0,"no accepted swap receipt zeros");}
   else{ok(v[120]==v[130]&&v[120]>0&&v[121]>0&&v[122]>0&&v[123]==v[4]&&v[124]<=v[5]&&v[125]<=v[6]&&v[126]==v[50]*v[51]*8,"exact accepted historical swap");
    if(v[119]==1)ok(v[108]==1&&v[56]==v[122]&&v[5]==v[124]&&v[6]==v[125]&&v[53]==0,"CPU-current only");}
  }return v;
 }
 static long open(){return nativeSceneOpen(41,0,0,0,19.2f,14.001f,28,0);}
 static int present(long s,long g,long route){long[]v=info(s);return nativeScenePresentDefault(s,g,v[6],v[56],route,v[130]);}
 static byte[] offscreen(long s,long g){byte[] b=Scene3DHostEgl.snapshot(s,g,false);ok(b!=null&&b.length==160*120*8,"actual complete source");return Arrays.copyOf(b,160*120*4);}
 static byte[] draw(long s,long g){eq(nativeSceneDraw(s,g,info(s)[6]),0,"actual complete private front");return offscreen(s,g);}
 static void swap(long s,long g,long route,byte[]expected){
  long[]a=info(s);eq(inject(s,g,route,0),0,"capture real pre-swap default color");
  eq(present(s,g,route),0,"actual explicit eglSwapBuffers accepted");long[]b=info(s);
  for(int i:new int[]{127,128,129,130})eq(b[i],a[i]+1,"one actual attempt/swap counter");eq(b[131],a[131],"no refusal");
  eq(b[119],1,"historical accepted receipt matches eligible CPU source");eq(b[120],b[130],"exact completed");
  byte[] color=color(s,g,route);ok(Arrays.equals(color,expected),"default color byte exact pre-swap source");
  ok(color(s,g,route)==null,"one owned capture");pixels+=color.length/4;swaps++;
 }
 static void same(long[]a,long[]b,String l){ok(Arrays.equals(a,b),l);}
 public static void main(String[]args)throws Exception{
  long s=open();ok(s>0,"one CPU");eq(nativeSceneDefaultAcquire(s,1,160,120),-4,"no EGL");
  ok(create(true,160,120),"actual pbuffer with depth24");eq(nativeSceneRendererCreate(s,1,160,120),0,"actual private scene config independent");
  long[]before=info(s);eq(nativeSceneDefaultAcquire(s,1,160,120),-17,"unsupported default depth config");same(before,info(s),"config reject unchanged");
  eq(nativeSceneRelease(s,1),0,"no route release");ok(destroy(),"actual EGL retire");
  ok(create(false,161,120),"actual wrong width pbuffer");eq(nativeSceneRendererCreate(s,2,160,120),0,"private scene 160");
  before=info(s);eq(nativeSceneDefaultAcquire(s,2,160,120),-1,"actual default surface bad width");same(before,info(s),"size reject stable");
  eq(nativeSceneRelease(s,2),0,"release wrong-size context");ok(destroy(),"actual retire");
  ok(create(false,160,120),"actual strict color-only pbuffer");long g=3;eq(nativeSceneRendererCreate(s,g,160,120),0,"private source");
  long d=nativeSceneDefaultAcquire(s,g,160,120);ok(d>0,"strict default lease");eq(nativeSceneDefaultAcquire(s,g,160,120),-3,"no duplicate route");
  eq(nativeSceneRelease(s,g),-3,"explicit default retire first");
  eq(nativeSceneContextLost(s,g),-4,"no false current loss");eq(present(s,g,d),-15,"no eligible private front");
  byte[]p=draw(s,g);swap(s,g,d,p);before=info(s);eq(nativeScenePresentDefault(s,g,before[6],before[56],d,0),-7,"CAS replay refused");same(before,info(s),"stale CAS no side effect");
  eq(nativeScenePresentDefault(s,g,before[6]-1,before[56],d,before[130]),-5,"stale scene");same(before,info(s),"stale scene no side effect");
  eq(nativeScenePresentDefault(s,g,before[6],before[56]+1,d,before[130]),-5,"wrong front seq");same(before,info(s),"wrong seq no side effect");
  eq(nativeScenePresentDefault(s,g,before[6],before[56],d+1,before[130]),-7,"wrong lease");same(before,info(s),"wrong lease no side effect");
  eq(nativeScenePresentDefault(s,g-1,before[6],before[56],d,before[130]),-4,"wrong gen");same(before,info(s),"wrong gen no side effect");
  // Actual same-context different read/draw surfaces, not just a scalar ID.
  ok(bind(1,0),"different actual draw");eq(present(s,g,d),-16,"different actual surface refused");
  long[]a=info(s);eq(a[129],before[129],"no swap under wrong draw");eq(a[130],before[130],"no completion");eq(a[119],0,"no current receipt after foreign surface");
  ok(bind(0,1),"different actual read");eq(present(s,g,d),-16,"different read refused");eq(info(s)[129],before[129],"no swap under wrong read");
  ok(bind(1,1),"same dimensions foreign surface");eq(present(s,g,d),-16,"same-size foreign pair refused");eq(info(s)[129],before[129],"no swap foreign pair");
  ok(bind(0,0),"restore exact leased pair");swap(s,g,d,p);
  long copy=nativeSceneCopyTargetCreate(s,g,160,120,153600);ok(copy>0,"existing private D24 copy independent");
  a=info(s);eq(nativeSceneCopyCurrent(s,g,a[6],a[56],copy),0,"private target still works");ok(Arrays.equals(Scene3DHostEgl.snapshotCopy(s,g),Scene3DHostEgl.snapshot(s,g,false)),"exact private RGBA+D24");
  eq(nativeSceneCopyTargetClose(s,g,copy),0,"close private target while surface lease");
  eq(nativeSceneControl(s,g,info(s)[6],1,0,0,0,.06f,0),0,"advance actual pose");
  a=info(s);eq(a[119],0,"old swap receipt historical after pose move");eq(present(s,g,d),-5,"old front stale");
  p=draw(s,g);swap(s,g,d,p);
  long token=nativeSceneBeginShift(s,g,info(s)[6],1,0,0);ok(token>0,"pending stage");
  swap(s,g,d,p);eq(nativeSceneCancel(s,g,token),0,"cancel explicit no implicit commit");
  // Concurrent info sees one lock snapshot and cannot forge a native swap.
  final long fs=s,fg=g,fd=d;AtomicReference<Throwable>failure=new AtomicReference<>();
  Thread t=new Thread(()->{try{for(int i=0;i<1000;i++){long[]v=nativeScenePresentInfo(fs);ok(v[119]==1&&v[120]==v[130]&&v[2]==fg,"worker coherent report");eq(nativeScenePresentDefault(fs,fg,v[6],v[56],fd,v[130]),-4,"worker no live EGL owner");}}catch(Throwable ex){failure.set(ex);}});t.start();t.join();ok(failure.get()==null,"worker exact receipt authority");
  eq(nativeSceneDefaultRetire(s,g,d+1),-7,"stale retire");eq(nativeSceneDefaultRetire(s,g,d),0,"metadata retire exact");
  eq(info(s)[113],0,"retired route cleared");eq(present(s,g,d),-7,"retired route cannot swap");eq(bind(1,1)?1:0,1,"new selected actual surface");
  long d2=nativeSceneDefaultAcquire(s,g,160,120);ok(d2>d,"fresh unique route");p=draw(s,g);swap(s,g,d2,p);
  // Trigger actual GL failure after default color blit; no accepted swap.
  a=info(s);eq(inject(s,g,d2,1),0,"inject real GL error after blit");
  eq(present(s,g,d2),-13,"ambiguous actual GL transfer fails closed");
  long[]b=info(s);eq(b[128],a[128]+1,"actual attempted GL blit");eq(b[129],a[129],"no eglSwapBuffers after GL failure");eq(b[130],a[130],"no accepted receipt");eq(b[118],0,"invalidated receipt");eq(b[53],2,"retirement uncertain");ok(Arrays.equals(p,offscreen(s,g)),"prior private front still exact");
  eq(nativeSceneDefaultRetire(s,g,d2),-13,"uncertain metadata retire cannot imply GL safe");eq(nativeSceneRelease(s,g),-13,"no false cleanup");eq(nativeSceneContextLost(s,g),-4,"still actual context");
  ok(destroy(),"actual context gone");eq(nativeSceneContextLost(s,g),0,"trusted retire actual");eq(info(s)[113],0,"no stale default lease");
  // Actual EGL failed call distinct from GL failure.
  g++;ok(create(false,160,120),"actual new generation");eq(nativeSceneRendererCreate(s,g,160,120),0,"new presenter");
  d=nativeSceneDefaultAcquire(s,g,160,120);ok(d>d2,"new route id no reuse");p=draw(s,g);swap(s,g,d,p);
  a=info(s);eq(inject(s,g,d,2),0,"inject actual EGL_BAD_SURFACE swap call");
  eq(present(s,g,d),-13,"actual EGL failure no accepted receipt");b=info(s);eq(b[128],a[128]+1,"color blit occurred");eq(b[129],a[129]+1,"actual failed swap attempt");eq(b[130],a[130],"no acceptance");eq(b[118],0,"no invalid acceptance");eq(b[53],2,"uncertain");ok(Arrays.equals(p,offscreen(s,g)),"old private front exact after swap failure");
  ok(destroy(),"actual context gone second");eq(nativeSceneContextLost(s,g),0,"known loss");eq(nativeSceneClose(s,info(s)[6]),0,"CPU explicit close");ok(nativeScenePresentInfo(s)==null,"closed lease invalid");
  System.out.println("PASS actual original3D default pbuffer JNI checks="+checks+" acceptedSwaps="+swaps+" exact pre-swap RGBA pixels="+pixels+"; no display claim");
 }
}
