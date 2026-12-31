// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.io.*;
import java.nio.file.*;
import java.util.*;
// Differential actual JNI route against a pinned old native DSO and a new
// native DSO, run in separate JVMs and private synthetic temporary dirs.
public final class ProductionParity{
 static native byte[] readRGBA();
 static DataOutputStream out;
 static int frames=0;
 static void check(boolean yes,String msg){if(!yes)throw new AssertionError(msg);}
 static void code(int got,int want){check(got==want,"code "+got+" vs "+want);}
 static void bytes(byte[] p)throws Exception{check(p!=null,"null capture");out.writeInt(p.length);out.write(p);}
 static void info()throws Exception{int[] a=MainActivity.nativeFiniteInfo();check(a!=null&&a.length==6,"finite info");for(int n:a)out.writeInt(n);}
 static void draw(float dt,float s,float f,float x,float y,int action)throws Exception{
  code(MainActivity.nativeFrame(dt,s,f,x,y,action),0);
  byte[] rgba=readRGBA();check(rgba!=null&&rgba.length==160*120*4,"actual RGBA readback");bytes(rgba);frames++;
 }
 static void route()throws Exception{
  for(int i=0;i<12;i++)draw(0.027f,(i%3-1)*0.3f,.22f,.06f,(i%3-1)*.025f,0);
 }
 public static void main(String[] args)throws Exception{
  System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");System.loadLibrary("finiteparity");
  Path root=Path.of(args[0]);String dir=root.toString();
  try(DataOutputStream stream=new DataOutputStream(new BufferedOutputStream(Files.newOutputStream(Path.of(args[1]),StandardOpenOption.CREATE_NEW)))){
   out=stream;FiniteDemoGameTest.enter();
   byte[] legacy=MainActivity.nativeSave();check(legacy!=null,"legacy");route();bytes(MainActivity.nativeSave());
   code(LauncherActivity.nativeCreateTypedSlot(dir,2,88),0);code(MainActivity.nativeActivateSlot(dir,2),0);check(MainActivity.nativeSetMaterial(7),"typed amber");
   route();draw(0,0,0,0,-.28f,2);draw(0,0,0,0,0,1);code(MainActivity.nativeSaveTypedSlot(dir,2),0);
   Path typedPath=root.resolve("native-world-slots-v1/slot2.vxs2");byte[] typed=Files.readAllBytes(typedPath);bytes(typed);
   code(MainActivity.nativeActivateSlot(dir,0),0);check(Arrays.equals(MainActivity.nativeSave(),legacy),"unchanged legacy world");
   code(LauncherActivity.nativeCreateFiniteDemo(dir,7),0);
   Path p=FiniteDemoGameTest.primary(root);byte[] flat=Files.readAllBytes(p);
   for(int y=0;y<24;y++)for(int z=0;z<32;z++)for(int x=0;x<32;x++)FiniteDemoGameTest.raw(flat,x,y,z,y==0?261:258);
   FiniteDemoGameTest.raw(flat,16,2,13,261);FiniteDemoGameTest.crc(flat,FiniteDemoGameTest.WORLD,FiniteDemoGameTest.WORLD_END);FiniteDemoGameTest.crc(flat,0,flat.length);Files.write(p,flat);
   code(MainActivity.nativeActivateSlot(dir,4),0);info();
   draw(0,0,0,0,-.24f,2);info();code(MainActivity.nativeCraftFinite(),0);info();
   code(MainActivity.nativeFiniteSelect(1),0);draw(0,0,0,0,0,2);info();
   draw(0,0,0,0,0,2);info();draw(0,0,0,0,0,1);info();draw(0,0,0,0,0,1);info();
   code(MainActivity.nativeFiniteSelect(2),0);draw(0,0,0,0,0,2);info();
   check(TypedSectionViewerActivity.nativeHostCenterColor()>=0,"center read");
   code(MainActivity.nativeSaveFiniteDemo(),0);byte[] saved=Files.readAllBytes(p);bytes(saved);
   code(MainActivity.nativeReloadFiniteDemo(false),0);info();route();
   check(Arrays.equals(Files.readAllBytes(p),saved),"reload no write");
   code(MainActivity.nativeActivateSlot(dir,0),0);check(Arrays.equals(MainActivity.nativeSave(),legacy),"legacy world unchanged");
   code(MainActivity.nativeActivateSlot(dir,2),0);route();check(Arrays.equals(Files.readAllBytes(typedPath),typed),"VXS2 intact");
   code(MainActivity.nativeActivateSlot(dir,4),0);route();info();check(Arrays.equals(Files.readAllBytes(p),saved),"pair intact");
   bytes(Files.readAllBytes(p));bytes(Files.readAllBytes(typedPath));bytes(legacy);out.writeInt(frames);
   TypedSectionViewerActivity.nativeHostStop();
  }
  System.out.println("PASS production actual JNI "+frames+" full RGBA frames + typed/legacy/finite exact snapshots");
 }
}
