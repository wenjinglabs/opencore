// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;
public final class CombinedEditableIsolationTest {
 static void ok(boolean b,String s){if(!b)throw new AssertionError(s);}
 static byte[] digest(long[] v){ByteBuffer b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=11;i<15;i++)b.putLong(v[i]);return b.array();}
 public static void main(String[] args)throws Exception{
  System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");
  ok(TypedSectionViewerActivity.nativeHostStart(),"legacy context");
  ok(MainActivity.nativeSurfaceCreated(),"legacy init");MainActivity.nativeResize(160,120);
  ok(MainActivity.nativeSetMaterial(6),"legacy selection");
  byte[] old=MainActivity.nativeSave();ok(old!=null&&old.length==12304&&MainActivity.nativeActiveSlot()==0,"legacy VXL");
  TypedSectionViewerActivity.nativeHostStop();
  long ro=StreamingPreviewActivity.nativeStreamingOpen(2027,-1,-1);ok(ro>0&&StreamingHostEgl.create(0),"readonly streaming");
  ok(StreamingPreviewActivity.nativeStreamingRendererCreate(ro,1)==0,"readonly renderer");
  ok(StreamingPreviewActivity.nativeStreamingFrame(ro,1,0,0,0,0,0,160,120)==0,"readonly draw");
  long pixels=StreamingHostEgl.pixelDigest();long[] readonly=StreamingPreviewActivity.nativeStreamingInfo(ro);
  ok(StreamingPreviewActivity.nativeStreamingRelease(ro,1)==0&&StreamingHostEgl.destroy(0),"readonly retired CPU retained");
  Path d=Path.of(args[0]);Files.setPosixFilePermissions(d,PosixFilePermissions.fromString("rwxrwx--x"));
  long s=nativeEditableOpen(new Context(d.toFile()),true,-1,-1);
  ok(s>0&&EditableHostEgl.create(0),"editable open actual context");
  ok(nativeEditableRendererCreate(s,1)==0,"editable renderer");
  ok(nativeEditableFrame(s,1,0,0,0,0,0.5f,false,160,120)==0,"editable aim");
  long[] a=nativeEditableInfo(s);
  ok(nativeEditableSelect(s,1,7)==0&&nativeEditableEdit(s,1,a[5],a[4],a[23],2)==0,"actual editable place");
  a=nativeEditableInfo(s);ok(a[5]==2&&a[6]==1,"dirty state");
  ok(nativeEditableSave(s,1,a[5],a[4],digest(a))==0,"actual exact save");
  ok(nativeEditableRelease(s,1)==0&&EditableHostEgl.destroy(0),"editable teardown");
  a=nativeEditableInfo(s);ok(nativeEditableClose(s,a[5],a[4])==0,"editable strict close");
  ok(StreamingHostEgl.create(0)&&StreamingPreviewActivity.nativeStreamingRendererCreate(ro,2)==0,"readonly resumed");
  ok(StreamingPreviewActivity.nativeStreamingFrame(ro,2,0,0,0,0,0,160,120)==0,"readonly redraw");
  ok(StreamingHostEgl.pixelDigest()==pixels,"editable save cannot alter readonly world pixels");
  long[] again=StreamingPreviewActivity.nativeStreamingInfo(ro);
  for(int i:new int[]{1,3,4,5,6,7,8,10,27,28,29,30,31})ok(again[i]==readonly[i],"readonly CPU identity/window/pose");
  ok(StreamingPreviewActivity.nativeStreamingRelease(ro,2)==0&&StreamingPreviewActivity.nativeStreamingClose(ro)==0&&StreamingHostEgl.destroy(0),"readonly close");
  ok(TypedSectionViewerActivity.nativeHostStart()&&MainActivity.nativeSurfaceCreated(),"legacy restored");
  MainActivity.nativeResize(160,120);
  ok(MainActivity.nativeActiveSlot()==0&&MainActivity.nativeGetMaterial()==6&&Arrays.equals(old,MainActivity.nativeSave()),"legacy VXL/material slot unchanged");
  ok(MainActivity.nativeFrame(0,0,0,0,0,0)==0,"legacy still renders");
  TypedSectionViewerActivity.nativeHostStop();
  System.out.println("PASS same JVM one DSO: editable actual durable edit/save, prior read-only signed same pixels/pose, original legacy VXL/material/slot exact unchanged");
 }
}
