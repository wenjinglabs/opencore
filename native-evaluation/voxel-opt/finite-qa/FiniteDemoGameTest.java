// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.*;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;
import java.util.zip.CRC32;
/** Actual production JNI and EGL, one host-owned synthetic finite demo.
 * Two real JVMs reopen one complete pair. No actual Android files accessed.
 */
public final class FiniteDemoGameTest{
 static void ok(boolean v,String m){if(!v)throw new AssertionError(m);}
 static void code(int a,int e,String m){ok(a==e,m+" expected="+e+" actual="+a);}
 static void crc(byte[] b,int start,int end){CRC32 c=new CRC32();c.update(b,start,end-start-4);ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putInt(end-4,(int)c.getValue());}
 static final int WORLD=128,WORLD_END=128+49268,INV=WORLD_END+16;
 static int cell(int x,int y,int z){return WORLD+112+2*((y*32+z)*32+x);}
 static void raw(byte[] b,int x,int y,int z,int id){ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putShort(cell(x,y,z),(short)id);}
 static int get(byte[] b,int x,int y,int z){return Short.toUnsignedInt(ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).getShort(cell(x,y,z)));}
 static long seq(byte[]b){return ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).getLong(8);}
 static Path primary(Path dir){return dir.resolve("finite-demo-private-v1/native-inventory-world-pairs-v1/pair1.nwp1");}
 static void info(int... expected){int[] a=MainActivity.nativeFiniteInfo();ok(Arrays.equals(a,expected),"info "+Arrays.toString(a)+" expected "+Arrays.toString(expected));}
 static void enter(){ok(TypedSectionViewerActivity.nativeHostStart(),"EGL context");ok(MainActivity.nativeSurfaceCreated(),"actual native renderer");MainActivity.nativeResize(160,120);}
 static void pulse(int action,float lookY){code(MainActivity.nativeFrame(0,0,0,0,lookY,action),0,"actual frame pulse");}
 static void phase1(Path root)throws Exception{
  String dir=root.toString();
  Files.setPosixFilePermissions(root,PosixFilePermissions.fromString("rwxrwx--x")); // AOSP framework filesDir0771
  code(LauncherActivity.nativeFiniteStatus(dir),0,"empty finite separate");
  code(LauncherActivity.nativeCreateFiniteDemo(dir,7),0,"explicit finite starter create");
  code(LauncherActivity.nativeFiniteStatus(dir),1,"durable-ready");
  Path p=primary(root);byte[] initial=Files.readAllBytes(p);ok(initial.length==49476&&seq(initial)==1,"exact pair length/gen");
  ok(get(initial,16,23,16)==258,"exact demo original air raw");
  code(LauncherActivity.nativeCreateFiniteDemo(dir,9),4,"existing no clobber");
  ok(Arrays.equals(Files.readAllBytes(p),initial),"initial intact");
  code(LauncherActivity.nativeCreateTypedSlot(dir,2,88),0,"independent VXS2");
  Path vxs=root.resolve("native-world-slots-v1/slot2.vxs2");byte[] typed=Files.readAllBytes(vxs);
  // Test-only create a reachable deterministic original flat fixture. Exact
  // VXS2 and outer CRCs repaired; no production import or raw setter exists.
  byte[] flat=initial.clone();
  for(int y=0;y<24;y++)for(int z=0;z<32;z++)for(int x=0;x<32;x++)raw(flat,x,y,z,y==0?261:258);
  raw(flat,16,2,13,261);crc(flat,WORLD,WORLD_END);crc(flat,0,flat.length);Files.write(p,flat);
  code(LauncherActivity.nativeFiniteStatus(dir),1,"fixture valid");
  // Forged but codec-valid stock exceeding starter budget must fail demo gate.
  byte[] over=flat.clone();ByteBuffer.wrap(over).order(ByteOrder.LITTLE_ENDIAN).putShort(INV+44,(short)256);over[INV+46]=2;
  crc(over,INV,over.length-4);crc(over,0,over.length);Files.write(p,over);
  code(LauncherActivity.nativeFiniteStatus(dir),5,"overstock incompatible");
  enter();
  byte[] legacy=MainActivity.nativeSave();ok(legacy!=null&&legacy.length==12304,"legacy VXL1 independent");
  code(MainActivity.nativeActivateSlot(dir,4),11,"overstock activation rejected");code(MainActivity.nativeActiveSlot(),0,"legacy retained");
  Files.write(p,flat);
  byte[] overWorld=flat.clone();for(int i=0;i<3;i++)raw(overWorld,1+i,5,1,256);
  crc(overWorld,WORLD,WORLD_END);crc(overWorld,0,overWorld.length);Files.write(p,overWorld);
  code(LauncherActivity.nativeFiniteStatus(dir),5,"placed custom weighted budget incompatible");Files.write(p,flat);
  code(MainActivity.nativeActivateSlot(dir,4),0,"finite active");code(MainActivity.nativeActiveSlot(),4,"same explicit mode");
  code(LauncherActivity.nativeFiniteStatus(dir),6,"active not durable status");
  info(4,0,2,0,0,0);
  code(MainActivity.nativeSaveTypedSlot(dir,4),1,"finite cannot use VXS2 save");
  code(MainActivity.nativeReloadTypedSlot(dir,4),1,"finite cannot use VXS2 reload");
  ok(MainActivity.nativeSave()==null&&!MainActivity.nativeLoad(legacy),"finite no old legacy write");
  ok(!MainActivity.nativeSetPacked(true)&&!MainActivity.nativeSetMaterial(1)&&MainActivity.nativeGetMaterial()==0,"finite own selection float only");
  // Actual reachable target but empty amber stock.
  pulse(2,-0.24f);info(4,0,2,0,0,2);
  code(MainActivity.nativeCraftFinite(),0,"actual recipe");info(2,1,2,1,0,1);
  code(MainActivity.nativeActivateSlot(dir,0),8,"dirty cannot switch legacy");
  code(MainActivity.nativeActivateSlot(dir,2),8,"dirty cannot switch VXS2");
  code(MainActivity.nativeReloadFiniteDemo(false),8,"dirty reload must confirm");
  code(MainActivity.nativeReloadFiniteDemo(true),0,"explicit confirmed reload old pair");info(4,0,2,0,0,0);
  // Two real slate placements, third player overlap leaves remaining stock.
  code(MainActivity.nativeFiniteSelect(1),0,"select finite slate");
  pulse(2,-0.24f);info(3,0,1,1,0,1);
  pulse(2,0);info(2,0,1,1,0,1);
  pulse(2,0);info(2,0,1,1,0,0);
  pulse(1,0);info(2,0,1,1,0,1);pulse(1,0);info(2,0,1,1,0,1); // destructive, no refunds
  code(MainActivity.nativeCraftFinite(),0,"remaining slate2 to amber1");info(0,1,1,1,0,1);
  code(MainActivity.nativeCraftFinite(),13,"insufficient recipe");info(0,1,1,1,0,2);
  code(MainActivity.nativeFiniteSelect(2),0,"select amber");pulse(2,0);info(0,0,2,1,0,1);
  int rgb=TypedSectionViewerActivity.nativeHostCenterColor();
  ok(rgb>=0&&Math.abs(((rgb>>16)&255)-166)<=2&&Math.abs((rgb>>8&255)-102)<=2&&Math.abs((rgb&255)-34)<=2,"render actual amber "+Integer.toHexString(rgb));
  pulse(2,0);info(0,0,2,1,0,2);
  // Dirty active same process is resumable, other JVM sees actual lock busy.
  code(MainActivity.nativeActivateSlot(dir,4),0,"same dirty without reset");info(0,0,2,1,0,2);
  Process child=new ProcessBuilder(System.getProperty("java.home")+"/bin/java","-Xcheck:jni","-Djava.library.path="+System.getProperty("java.library.path"),"-cp",System.getProperty("java.class.path"),FiniteDemoGameTest.class.getName(),"busy",dir).inheritIO().start();
  ok(child.waitFor()==0,"cross JVM busy");
  // Foreign EGL cannot perform any finite mutation, including frame action.
  ok(TypedSectionViewerActivity.nativeHostForeignContext(true),"foreign EGL");
  ok(MainActivity.nativeFiniteInfo()==null,"foreign info");
  code(MainActivity.nativeFiniteSelect(1),2,"foreign select");code(MainActivity.nativeCraftFinite(),2,"foreign craft");code(MainActivity.nativeSaveFiniteDemo(),2,"foreign save");code(MainActivity.nativeReloadFiniteDemo(true),2,"foreign reload");
  code(MainActivity.nativeFrame(0,0,0,0,0,1),1,"foreign frame cannot edit");
  ok(TypedSectionViewerActivity.nativeHostForeignContext(false),"restore EGL");
  info(0,0,2,1,0,2);
  ok(Arrays.equals(Files.readAllBytes(p),flat),"no implicit save");
  code(MainActivity.nativeSaveFiniteDemo(),0,"save whole pair");info(0,0,2,0,0,2);
  byte[] committed=Files.readAllBytes(p);ok(seq(committed)==7&&get(committed,16,2,14)==256&&get(committed,16,2,15)==258,"paired generation and exact placed amber");
  ok(Arrays.equals(Files.readAllBytes(p.resolveSibling(".pair1.nwp1.previous")),flat),"previous complete pair exact");
  ok(Arrays.equals(Files.readAllBytes(vxs),typed),"VXS2 unchanged");
  // Exact CAS conflict injected on this synthetic host file, old volatile world retained.
  pulse(1,0);info(0,0,2,1,0,1);
  Files.write(p,flat);code(MainActivity.nativeSaveFiniteDemo(),8,"exact old-byte conflict");info(0,0,2,1,1,1);
  code(MainActivity.nativeSaveFiniteDemo(),14,"no blind retry");code(MainActivity.nativeCraftFinite(),14,"blocked stale mutation");pulse(2,0);info(0,0,2,1,1,3);
  code(MainActivity.nativeActivateSlot(dir,0),8,"stale cannot switch");
  Files.write(p,new byte[]{1,2,3});
  code(MainActivity.nativeReloadFiniteDemo(true),6,"corrupt primary reload blocked, old retained");info(0,0,2,1,1,3);
  Files.write(p,committed);code(MainActivity.nativeReloadFiniteDemo(false),8,"stale requires confirmed reload");
  code(MainActivity.nativeReloadFiniteDemo(true),0,"explicit exact primary recovered");info(0,0,2,0,0,0);
  // Same GL generation path check and clean switch preserve legacy and VXS2.
  code(MainActivity.nativeActivateSlot(dir,0),0,"clean switch legacy");ok(Arrays.equals(MainActivity.nativeSave(),legacy),"legacy unchanged");
  code(MainActivity.nativeActivateSlot(dir,2),0,"clean switch VXS2");code(MainActivity.nativeActiveSlot(),2,"existing slot identity");
  code(MainActivity.nativeActivateSlot(dir,4),0,"same finite persisted reopen");info(0,0,2,0,0,0);
  // Old generation still-live GL thread cannot modify new owner.
  java.util.concurrent.CountDownLatch ready=new java.util.concurrent.CountDownLatch(1),release=new java.util.concurrent.CountDownLatch(1);Throwable[] err={null};
  Thread newer=new Thread(()->{try{enter();code(MainActivity.nativeActiveSlot(),4,"new generation retained");ready.countDown();release.await();TypedSectionViewerActivity.nativeHostStop();}catch(Throwable ex){err[0]=ex;ready.countDown();}});
  newer.start();try{ok(ready.await(20,java.util.concurrent.TimeUnit.SECONDS)&&err[0]==null,"new owner");
   code(MainActivity.nativeActiveSlot(),-1,"stale old owner");code(MainActivity.nativeFrame(0,0,0,0,0,1),1,"stale frame");
   code(MainActivity.nativeFiniteSelect(1),2,"stale select");code(MainActivity.nativeCraftFinite(),2,"stale craft");code(MainActivity.nativeSaveFiniteDemo(),2,"stale save");code(MainActivity.nativeReloadFiniteDemo(true),2,"stale reload");ok(MainActivity.nativeFiniteInfo()==null,"stale info");
  }finally{release.countDown();newer.join(20000);}
  ok(err[0]==null&&!newer.isAlive(),"new owner finished");
  TypedSectionViewerActivity.nativeHostStop();
  Files.write(root.resolve("expected-pair.bin"),committed);
  System.out.println("PASS actual native finite JNI/EGL phase1: stock cap, craft+place+destroy, renderer, dirty and confirmed reload, pair CAS, cross JVM busy, foreign/stale owner, legacy and typed unchanged");
 }
 static void phase2(Path root)throws Exception{
  String dir=root.toString();byte[] expected=Files.readAllBytes(root.resolve("expected-pair.bin"));
  code(LauncherActivity.nativeFiniteStatus(dir),1,"fresh JVM durable ready");
  code(LauncherActivity.nativeCreateFiniteDemo(dir,99),4,"no recreate/refill");
  enter();code(MainActivity.nativeActivateSlot(dir,4),0,"fresh JVM reopen");
  info(0,0,2,0,0,0);ok(Arrays.equals(Files.readAllBytes(primary(root)),expected),"byte identical persisted pair");
  code(MainActivity.nativeCraftFinite(),13,"no refill");pulse(2,-0.24f);info(0,0,2,0,0,2);
  code(MainActivity.nativeSaveFiniteDemo(),0,"exact noop");ok(Arrays.equals(Files.readAllBytes(primary(root)),expected),"no overwrite on noop");
  TypedSectionViewerActivity.nativeHostStop();System.out.println("PASS second actual JVM exact finite pair/no refill");
 }
 public static void main(String[]args)throws Exception{
  System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");
  if(args[0].equals("busy")){code(LauncherActivity.nativeFiniteStatus(args[1]),7,"other process lock busy");return;}
  Path root=Path.of(args[1]);if(args[0].equals("phase1"))phase1(root);else phase2(root);
 }
}
