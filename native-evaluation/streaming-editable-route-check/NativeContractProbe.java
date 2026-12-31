// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;
import static io.opencore.voxelpreview.EditableHostEgl.*;
import static io.opencore.voxelpreview.EditableNativeContract.*;
/** Exercise exact parser on unusually dense but valid authored SWD1 and
 * actual JNI/EGL reports from frozen candidate. No UI source modification. */
public class NativeContractProbe{
 static int checks;static void ok(boolean b,String s){checks++;if(!b)throw new AssertionError(s);}
 static void eq(long a,long b,String s){ok(a==b,s+" actual="+a+" expected="+b);}
 static Info checkedInfo(long s){
  long[] raw=nativeEditableInfo(s);Info v=EditableNativeContract.checked(raw,s);ok(v!=null,"parser rejected actual report "+Arrays.toString(raw));return v;
 }
 static int mix(int seed,int x,int z){int a=seed^(x*0x9e3779b1)^(z*0x85ebca77);a^=a>>>16;a*=0x7feb352d;a^=a>>>15;a*=0x846ca68b;return a^(a>>>16);}
 static int base(int x,int y,int z){
  if(y==0)return 1+Integer.remainderUnsigned(mix(2027,Math.floorDiv(x,4),Math.floorDiv(z,4)),6);
  int a=Math.floorMod(x,16),b=Math.floorMod(z,16);boolean pillar=(a==2||a==7||a==13)&&(b==2||b==7||b==13)&&(a!=7||b!=7);
  if(pillar){int h=1+Integer.remainderUnsigned(mix(2027,x,z),4);if(y<h)return 5;if(y==h)return (mix(2027^0x1753,x,z)&1)==0?6:7;}
  return 0;
 }
 static byte[] wire(byte[] empty){
  ByteBuffer b=ByteBuffer.allocate(MAX_WIRE).order(ByteOrder.LITTLE_ENDIAN);b.put(empty,0,104);b.putLong(92,2);b.position(104);
  int entries=0;
  for(int x=-2;x<=0;x++)for(int z=-2;z<=0;z++){
   if(x==-1&&z==-1)continue;
   for(int i=0;i<4096;i++){
    int a=i%16,y=i/256,c=i/16%16;int old=base(x*16+a,y,z*16+c),next=((a+y+c)&1)==0?7:0;
    if(old==next||entries==MAX_ENTRIES)continue;
    b.putInt(x).putInt(z).putShort((short)i).put((byte)old).put((byte)next);entries++;
   }
  }
  b.putInt(100,entries);java.util.zip.CRC32 crc=new java.util.zip.CRC32();crc.update(b.array(),0,b.position());b.putInt((int)crc.getValue());
  ok(entries>=14000,"dense fixture sufficiently high cap");return Arrays.copyOf(b.array(),b.position());
 }
 public static void main(String[]args)throws Exception{
  Path dir=Path.of(args[0]);Files.createDirectories(dir);Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwxrwx--x"));
  Context c=new Context(dir.toFile());Path p=dir.resolve("opencore-swd-private-v1/streaming-world-delta-v1/world.swd1");
  long s=nativeEditableOpen(c,true,-1,-1);ok(s>0,"create");Info i=checkedInfo(s);
  eq(nativeEditableClose(s,i.live,i.op),0,"close empty");byte[] dense=wire(Files.readAllBytes(p));Files.write(p,dense,StandardOpenOption.TRUNCATE_EXISTING);
  s=nativeEditableOpen(c,false,-1,-1);ok(s>0,"actual authored dense world opens");
  i=checkedInfo(s);ok(i.entries>=14000&&i.spawn(-1,-1)&&i.initialAngles(),"initial parser");
  ok(create(0),"actual EGL");eq(nativeEditableRendererCreate(s,1),0,"new context");
  long maxScratch=0,maxTransient=0,maxCached=0,maxFaces=0,maxUpload=0;
  for(int n=0;n<8;n++){
   eq(nativeEditableFrame(s,1,0,0,0,.09f,.03f,false,160,120),0,"dense frame");
   Info q=checkedInfo(s);maxScratch=Math.max(maxScratch,q.scratch);maxTransient=Math.max(maxTransient,q.transientGpu);maxCached=Math.max(maxCached,q.cached);maxFaces=Math.max(maxFaces,q.knownFaces);maxUpload=Math.max(maxUpload,q.upload);
   ok(q.draw&&q.frames==n+1&&q.rebuilt+q.hits==9,"actual dense metrics");
  }
  ok(maxScratch>294912&&maxTransient>294912&&maxFaces>12000&&maxUpload>2097152,"actual large transient cache stress");
  // Fresh parser gate rejects tampered out-of-range/unknown report data.
  long[] valid=nativeEditableInfo(s);int rejected=0;List<Integer> accepted=new ArrayList<>();
  for(int index:new int[]{0,1,2,3,4,5,6,7,8,9,10,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,51,52,53,54,61,62,63}){
   long[] bad=valid.clone();bad[index]=Long.MAX_VALUE;if(EditableNativeContract.checked(bad,s)==null)rejected++;else accepted.add(index);
  }
  ok(rejected>=44,"corrupt parser fields rejected count "+rejected+" accepted="+accepted);System.out.println("range-only single positive-counter mutations accepted="+accepted+"; route horizon must compare exact reports, not parser alone");
  Info q=checkedInfo(s);eq(nativeEditableMove(s,1,q.live,q.op,q.window,1874999,-1874999,TELEPORT),0,"explicit far center");
  q=checkedInfo(s);ok(q.spawn(1874999,-1874999)&&!q.draw,"fresh committed window");
  eq(nativeEditableFrame(s,1,0,0,0,0,0,false,160,120),0,"far draw");Info far=checkedInfo(s);
  ok(far.draw&&far.scratch>=maxScratch&&far.transientGpu==0,"scratch high-water after dense→sparse, no transient retained");
  for(int n=0;n<12;n++){eq(nativeEditableFrame(s,1,.1f,-.2f,.5f,.02f,.05f,n%5==0,160,120),0,"far actual walk/jump");checkedInfo(s);}
  q=checkedInfo(s);eq(nativeEditableSave(s,1,q.live,q.op,q.oldDigest()),0,"actual exact no-op save");checkedInfo(s);
  eq(nativeEditableRelease(s,1),0,"actual release");ok(destroy(0),"actual EGL destroy");q=checkedInfo(s);eq(nativeEditableClose(s,q.live,q.op),0,"strict close");
  ok(Arrays.equals(Files.readAllBytes(p),dense),"world authoritative bytes unchanged");
  System.out.println("PASS actual editable UI native report parser checks="+checks+" denseEntries="+i.entries+" actual max knownFaces="+maxFaces+" uploads="+maxUpload+" scratch="+maxScratch+" transient="+maxTransient+" cached="+maxCached+" malformed-field rejects="+rejected+" far signed pose and retained scratch high-water");
 }
}
