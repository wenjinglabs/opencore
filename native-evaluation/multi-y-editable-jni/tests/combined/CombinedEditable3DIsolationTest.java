// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;
import java.nio.file.*;
import java.util.*;
import static io.opencore.voxelpreview.OriginalScene3DPreview.*;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;
/** Same combined JVM, prior read-only 3D and saved SWD1 parked; new SWD2
 * actual route changes neither old owner nor old authoritative bytes. */
public final class CombinedEditable3DIsolationTest {
 static void ok(boolean b,String l){if(!b)throw new AssertionError(l);}
 static byte[] digest(long[] v){ByteBuffer b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=11;i<15;i++)b.putLong(v[i]);return b.array();}
 static SortedMap<String,byte[]> files(Path p)throws Exception{SortedMap<String,byte[]> out=new TreeMap<>();try(java.util.stream.Stream<Path> names=Files.walk(p)){for(Path f:names.toArray(Path[]::new))if(Files.isRegularFile(f))out.put(p.relativize(f).toString(),Files.readAllBytes(f));}return out;}
 public static void main(String[]args)throws Exception{
  Path root=Editable3DHostTest.fixture(Path.of(args[0]),"combined");
  System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");
  ok(TypedSectionViewerActivity.nativeHostStart()&&MainActivity.nativeSurfaceCreated(),"legacy actual");MainActivity.nativeResize(160,120);ok(MainActivity.nativeSetMaterial(6),"legacy selection");byte[] vxl=MainActivity.nativeSave();ok(vxl!=null&&vxl.length==12304,"legacy VXL");TypedSectionViewerActivity.nativeHostStop();
  long ro=nativeSceneOpen(41,0,0,0,19.2f,14.001f,28,0);ok(ro>0&&Scene3DPresentHostEgl.create(false,160,120),"old readonly3D actual context");ok(nativeSceneRendererCreate(ro,1,160,120)==0,"old scene");
  long rr=nativeSceneDefaultAcquire(ro,1,160,120);ok(rr>0,"old default route");long[]a=nativeScenePresentInfo(ro);ok(nativeSceneDraw(ro,1,a[6])==0,"old complete draw");
  a=nativeScenePresentInfo(ro);ok(nativeScenePresentDefault(ro,1,a[6],a[56],rr,0)==0,"old actual swap");byte[] rp=Scene3DHostEgl.snapshot(ro,1,false);
  ok(nativeSceneDefaultRetire(ro,1,rr)==0&&nativeSceneRelease(ro,1)==0&&Scene3DPresentHostEgl.destroy(),"old readonly3D parked");long[] ri=nativeScenePresentInfo(ro);
  long sw=nativeEditableOpen(new Context(root.toFile()),true,-1,-1);ok(sw>0&&EditableHostEgl.create(0),"old SWD1 actual");
  ok(nativeEditableRendererCreate(sw,1)==0&&nativeEditableFrame(sw,1,0,0,0,0,.5f,false,160,120)==0,"old SWD1 aim");a=nativeEditableInfo(sw);
  ok(nativeEditableSelect(sw,1,7)==0&&nativeEditableEdit(sw,1,a[5],a[4],a[23],2)==0,"old actual amber placement");a=nativeEditableInfo(sw);ok(nativeEditableSave(sw,1,a[5],a[4],digest(a))==0,"old actual SWD1 save");
  ok(nativeEditableRelease(sw,1)==0&&EditableHostEgl.destroy(0),"old editable parked");long[] wi=nativeEditableInfo(sw);
  Path old=root.resolve("opencore-swd-private-v1");SortedMap<String,byte[]> prev=files(old);ok(!prev.isEmpty(),"old actual private SWD1");
  long s=Editable3DHostTest.open(root,true,Editable3DHostTest.SEED,0);ok(s>0,"new distinct actual SWD2 while old store held");
  long route=Editable3DHostTest.renderer(s,1);Editable3DHostTest.aim(s,1,0,-1.5f);Editable3DHostTest.frame(s,1,route);ok(Editable3DHostTest.edit(s,1,1)==0&&Editable3DHostTest.save(s,1)==0,"actual SWD2 ray and save");
  Editable3DHostTest.retire(s,1,route);Editable3DHostTest.close(s);
  ok(Arrays.equals(ri,nativeScenePresentInfo(ro)),"old 3D CPU exact parked info");ok(Arrays.equals(wi,nativeEditableInfo(sw)),"old durable SWD1 CPU exact parked info");
  SortedMap<String,byte[]> later=files(old);ok(prev.keySet().equals(later.keySet()),"old files unchanged");for(String n:prev.keySet())ok(Arrays.equals(prev.get(n),later.get(n)),"old exact file bytes");
  ok(nativeEditableClose(sw,wi[5],wi[4])==0,"old SWD1 strict close");
  ok(Scene3DPresentHostEgl.create(false,160,120)&&nativeSceneRendererCreate(ro,2,160,120)==0,"old readonly3D resumes");rr=nativeSceneDefaultAcquire(ro,2,160,120);a=nativeScenePresentInfo(ro);
  ok(nativeSceneDraw(ro,2,a[6])==0&&Arrays.equals(rp,Scene3DHostEgl.snapshot(ro,2,false)),"old same-camera RGBA+D24 exact");a=nativeScenePresentInfo(ro);ok(nativeScenePresentDefault(ro,2,a[6],a[56],rr,0)==0,"old actual resumed swap");
  ok(nativeSceneDefaultRetire(ro,2,rr)==0&&nativeSceneRelease(ro,2)==0&&Scene3DPresentHostEgl.destroy(),"old retire");a=nativeScenePresentInfo(ro);ok(nativeSceneClose(ro,a[6])==0,"old close");
  ok(TypedSectionViewerActivity.nativeHostStart()&&MainActivity.nativeSurfaceCreated(),"legacy resume");MainActivity.nativeResize(160,120);
  ok(MainActivity.nativeActiveSlot()==0&&MainActivity.nativeGetMaterial()==6&&Arrays.equals(vxl,MainActivity.nativeSave())&&MainActivity.nativeFrame(0,0,0,0,0,0)==0,"old VXL and material exact");TypedSectionViewerActivity.nativeHostStop();
  System.out.println("PASS one combined JNI DSO: actual SWD2 edit/save while prior SWD1 held and read-only 3D parked, old exact CPU info/file bytes/old 3D pixel+VXL unchanged");
 }
}
