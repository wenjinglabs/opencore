// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.CRC32;
import static io.opencore.voxelpreview.Finite3DHostTest.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
import static io.opencore.voxelpreview.BenchActualFinite.*;
/** Held-out original authored route (not the training test inputs). No files
 * or credentials outside a new private scratch fixture. Actual exact pixels,
 * accepted receipt/work and durable bytes before reporting CPU/wall. */
public final class PgoHeldout{
 static native byte[] legacyPixels();static final int N=20;
 static long cpu(){return clock.getCurrentThreadCpuTime();}
 static String longs(long[] v)throws Exception{if(v==null)return "null";ByteBuffer b=ByteBuffer.allocate(v.length*8).order(ByteOrder.LITTLE_ENDIAN);for(long x:v)b.putLong(x);return hash(b.array());}
 static void row(String route,String stage,int i,long pc,long pw,long tc,long tw,String pixel,String work,String save)throws Exception{
  ok(pc>0&&pw>0&&tc>=pc&&tw>=pw);System.out.printf(Locale.ROOT,"SAMPLE,%s,%s,%d,%d,%d,%d,%d,%s,%s,%s%n",route,stage,i,pc,pw,tc,tw,pixel,work,save);
 }
 static void set(byte[]b,int x,int y,int z,int id){int i=(y*32+z)*32+x,at=12+i/2,shift=(i%2)*4;b[at]=(byte)(((b[at]&255)&~(15<<shift))|(id<<shift));}
 static void legacyCrc(byte[] b){CRC32 c=new CRC32();c.update(b,0,b.length-4);ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putInt(b.length-4,(int)c.getValue());}
 // Different authored legacy VXL than training's flat all-identical floor.
 static byte[] legacyFixture(boolean packed){byte[] b=new byte[12304];ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).put(new byte[]{'V','X','L','1',1,32,24,32}).putInt(packed?123:97);
  for(int x=0;x<32;x++)for(int z=0;z<32;z++)set(b,x,0,z,1+(x^z)%3);
  set(b,16,2,13,4);for(int j=0;j<5;j++){set(b,4+j,1,7+(j%2),5);set(b,24,1+j%3,18+j,2);}legacyCrc(b);return b;}
 static void legacyFrame(String route,String stage,int i,float dt,float x,float z,float yaw,float pitch,int action,byte[] exact)throws Exception{
  long c=cpu(),w=System.nanoTime();int rc=MainActivity.nativeFrame(dt,x,z,yaw,pitch,action);long w1=System.nanoTime(),c1=cpu();eq(rc,0);
  byte[] snap=legacyPixels(),save=MainActivity.nativeSave();ok(snap!=null&&snap.length==160*120*4&&save!=null&&save.length==12304);if(exact!=null)equal(save,exact);
  // Named mesh stats only for packed legacy, float may be unavailable.
  long[] st=MainActivity.nativeStats();String work=hash((MainActivity.nativeActiveSlot()+":"+MainActivity.nativeGetMaterial()+":"+longs(st)).getBytes(java.nio.charset.StandardCharsets.UTF_8));
  row(route,stage,i,c1-c,w1-w,c1-c,w1-w,hash(snap),work,hash(save));
 }
 static void legacy(boolean packed)throws Exception{
  String route=packed?"legacy-packed":"legacy-float";byte[] f=legacyFixture(packed);ok(TypedSectionViewerActivity.nativeHostStart());ok(MainActivity.nativeSurfaceCreated());MainActivity.nativeResize(160,120);ok(MainActivity.nativeSetPacked(packed));ok(MainActivity.nativeLoad(f));ok(MainActivity.nativeSetMaterial(5));
  legacyFrame(route,"cold",0,0,0,0,0,0,0,f);
  for(int i=0;i<N;i++)legacyFrame(route,"look",i,0,0,0,(i&1)==0?0.008f:-0.008f,0,0,f);
  ok(MainActivity.nativeLoad(f));byte[] edited=f.clone();set(edited,16,2,14,5);legacyCrc(edited);legacyFrame(route,"place",0,0,0,0,0,-0.24f,2,edited);
  ok(MainActivity.nativeLoad(edited));legacyFrame(route,"remove",0,0,0,0,0,-0.24f,3,f);ok(MainActivity.nativeLoad(f));equal(MainActivity.nativeSave(),f);
  TypedSectionViewerActivity.nativeHostStop();
 }
 static String work(long[] v)throws Exception{return hash((v[60]+":"+v[61]+":"+v[62]+":"+v[63]+":"+v[64]+":"+v[65]+":"+state(v)).getBytes(java.nio.charset.StandardCharsets.UTF_8));}
 static void emitEvent(String route,String stage,long c,long w,long c1,long w1,long s,Path p)throws Exception{row(route,stage,0,c1-c,w1-w,c1-c,w1-w,"none",work(info(s)),hash(Files.readAllBytes(primary(p))));}
 static void finiteFrame(String route,String label,int i,long s,long g,Path p,int control)throws Exception{
  long c0=cpu(),w0=System.nanoTime();if(control!=0){long[] before=info(s);if(control==1)eq(nativeFinite3DControl(s,g,before[6],before[133],before[135],1,0,0,0,(i&1)==0?0.012f:-0.012f,0),0);else eq(nativeFinite3DControl(s,g,before[6],before[133],before[135],0,1f/30f,0.06f,0.08f,0,0),0);}
  long[] v=info(s);long c=cpu(),w=System.nanoTime();int rc=nativeFinite3DDraw(s,g,v[6],v[133],v[135],v[151]);long w1=System.nanoTime(),c1=cpu();eq(rc,0);long[] f=info(s);eq(f[61],18);eq(f[108],1);
  eq(FiniteScene3DHostEgl.inject(s,g,0,false),0);eq(nativeFinite3DPresentDefault(s,g,f[6],f[133],f[135],f[151],f[56],f[114],f[130]),0);long w2=System.nanoTime(),c2=cpu();long[] a=info(s);eq(a[152],1);
  byte[] pix=FiniteScene3DHostEgl.snapshot(s,g,0),ref=FiniteScene3DHostEgl.snapshot(s,g,1);ok(pix!=null&&pix.length==W*H*8);equal(pix,ref);equal(Arrays.copyOf(pix,W*H*4),FiniteScene3DHostEgl.snapshot(s,g,2));
  row(route,label,i,c1-c,w1-w,c2-c0,w2-w0,hash(pix),work(a),hash(Files.readAllBytes(primary(p))));
 }
 static long finiteOpen(Path p,boolean create,int seed,int center,int profile){return nativeFinite3DOpen(new Context(p.toFile()),create,seed,center,-2,-3,8.2f,16.001f,12.2f,profile);}
 static void finite(Path root,int profile)throws Exception{
  String route=profile==0?"finite-cache":"finite-diagnostic";int seed=profile==0?173:239,center=profile==0?-3:-5;long g=3;Path p=dir(root,route);
  long c=cpu(),w=System.nanoTime();long s=finiteOpen(p,true,seed,center,profile);long w1=System.nanoTime(),c1=cpu();ok(s>0);emitEvent(route,"open",c,w,c1,w1,s,p);byte[] initial=Files.readAllBytes(primary(p));
  egl();begin(s,g);finiteFrame(route,"cold",0,s,g,p,0);
  for(int i=0;i<N;i++)finiteFrame(route,"controls",i,s,g,p,i%4==3?2:1);
  // Restore authored original position then deliberate known recipe and seam edit.
  teleport(s,g,8.2f,16.001f,12.2f);aim(s,g);finiteFrame(route,"before-craft",0,s,g,p,0);craftCheck(s,g);finiteFrame(route,"crafted",0,s,g,p,0);placeCheck(s,g,-2,15);finiteFrame(route,"placed",0,s,g,p,0);
  // No implicit durable update. Explicit save and exact typed wire.
  equal(Files.readAllBytes(primary(p)),initial);c=cpu();w=System.nanoTime();save(s,g,0);w1=System.nanoTime();c1=cpu();emitEvent(route,"save",c,w,c1,w1,s,p);byte[] saved=Files.readAllBytes(primary(p));wire(saved,3,2,1,0,6,info(s));equal(Files.readAllBytes(previous(p)),initial);
  c=cpu();w=System.nanoTime();stream(s,g,1874997,62,-1874997,19.2f,14.001f,12.2f);w1=System.nanoTime();c1=cpu();emitEvent(route,"far-shift",c,w,c1,w1,s,p);finiteFrame(route,"far",0,s,g,p,0);finiteFrame(route,"far-look",0,s,g,p,1);equal(Files.readAllBytes(primary(p)),saved);
  retire(s,g);close(s);c=cpu();w=System.nanoTime();s=finiteOpen(p,false,seed,center,profile);w1=System.nanoTime();c1=cpu();ok(s>0);emitEvent(route,"reopen",c,w,c1,w1,s,p);equal(Files.readAllBytes(primary(p)),saved);wire(saved,3,2,1,0,6,info(s));egl();begin(s,g+1);finiteFrame(route,"reopen-frame",0,s,g+1,p,0);retire(s,g+1);close(s);
 }
 public static void main(String[] args)throws Exception{
  ok(args.length==1);ok(clock.isCurrentThreadCpuTimeSupported());clock.setThreadCpuTimeEnabled(true);System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");System.loadLibrary("pgoeval");Path root=Path.of(args[0]);legacy(false);legacy(true);finite(root,0);finite(root,1);System.err.println("PASS distinct held-out authored legacy and finite cache/diagnostic full work/save/actual pixels; CPU/wall only");
 }
}
