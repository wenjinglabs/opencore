// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;
/** Same JVM one combined DSO. New original 3D probe while all previous
 * gameplay CPU owners are parked. Exact old store bytes/pixels/state survive. */
public final class CombinedSceneIsolationTest {
 static void ok(boolean b,String s){if(!b)throw new AssertionError(s);}
 static byte[] digest(long[] v){ByteBuffer b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=11;i<15;i++)b.putLong(v[i]);return b.array();}
 static SortedMap<String,byte[]> files(Path p)throws Exception{
  SortedMap<String,byte[]> out=new TreeMap<>();
  try(java.util.stream.Stream<Path> names=Files.walk(p)){for(Path f:names.toArray(Path[]::new))if(Files.isRegularFile(f))out.put(p.relativize(f).toString(),Files.readAllBytes(f));}
  return out;
 }
 public static void main(String[] args)throws Exception{
  System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");
  ok(TypedSectionViewerActivity.nativeHostStart()&&MainActivity.nativeSurfaceCreated(),"legacy actual context");MainActivity.nativeResize(160,120);
  ok(MainActivity.nativeSetMaterial(6),"legacy selection");byte[] old=MainActivity.nativeSave();ok(old!=null&&old.length==12304,"legacy VXL");TypedSectionViewerActivity.nativeHostStop();
  long ro=StreamingPreviewActivity.nativeStreamingOpen(2027,-1,-1);ok(ro>0&&StreamingHostEgl.create(0),"readonly signed actual");
  ok(StreamingPreviewActivity.nativeStreamingRendererCreate(ro,1)==0&&StreamingPreviewActivity.nativeStreamingFrame(ro,1,0,0,0,0,0,160,120)==0,"readonly draw");
  long rp=StreamingHostEgl.pixelDigest();ok(StreamingPreviewActivity.nativeStreamingRelease(ro,1)==0&&StreamingHostEgl.destroy(0),"readonly parked");
  long[] r=StreamingPreviewActivity.nativeStreamingInfo(ro);
  Path p=Path.of(args[0]);Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxrwx--x"));
  long e=nativeEditableOpen(new Context(p.toFile()),true,-1,-1);ok(e>0&&EditableHostEgl.create(0),"durable editable context");
  ok(nativeEditableRendererCreate(e,1)==0&&nativeEditableFrame(e,1,0,0,0,0,.5f,false,160,120)==0,"editable draw/aim");
  long[] a=nativeEditableInfo(e);ok(nativeEditableSelect(e,1,7)==0&&nativeEditableEdit(e,1,a[5],a[4],a[23],2)==0,"actual original amber edit");
  a=nativeEditableInfo(e);ok(nativeEditableSave(e,1,a[5],a[4],digest(a))==0,"actual durable save");
  ok(nativeEditableRelease(e,1)==0&&EditableHostEgl.destroy(0),"editable parked");
  a=nativeEditableInfo(e);SortedMap<String,byte[]> before=files(p);ok(before.size()>0,"actual private store bytes");
  Scene3DPresentHostTest.main(new String[0]);
  ok(Arrays.equals(a,nativeEditableInfo(e))&&Arrays.equals(r,StreamingPreviewActivity.nativeStreamingInfo(ro)),"exact other CPU owners untouched by 3D route");
  SortedMap<String,byte[]> after=files(p);ok(before.keySet().equals(after.keySet()),"no added/removed durable files");
  for(String name:before.keySet())ok(Arrays.equals(before.get(name),after.get(name)),"all exact bytes unchanged");
  ok(nativeEditableClose(e,a[5],a[4])==0,"editable still strict close");
  ok(StreamingHostEgl.create(0)&&StreamingPreviewActivity.nativeStreamingRendererCreate(ro,2)==0&&StreamingPreviewActivity.nativeStreamingFrame(ro,2,0,0,0,0,0,160,120)==0,"readonly resume");
  ok(StreamingHostEgl.pixelDigest()==rp,"exact readonly pixel digest after 3D route");
  ok(StreamingPreviewActivity.nativeStreamingRelease(ro,2)==0&&StreamingPreviewActivity.nativeStreamingClose(ro)==0&&StreamingHostEgl.destroy(0),"readonly close");
  ok(TypedSectionViewerActivity.nativeHostStart()&&MainActivity.nativeSurfaceCreated(),"legacy restore");MainActivity.nativeResize(160,120);
  ok(MainActivity.nativeActiveSlot()==0&&MainActivity.nativeGetMaterial()==6&&Arrays.equals(old,MainActivity.nativeSave())&&MainActivity.nativeFrame(0,0,0,0,0,0)==0,"exact legacy VXL, selection, continued frame");
  TypedSectionViewerActivity.nativeHostStop();
  System.out.println("PASS same JVM combined DSO: new 3D explicit pbuffer swap/fail/recovery while parked legacy + read-only + saved editable owners, prior CPU info/old store bytes/readonly pixels/VXL/material unchanged");
 }
}
