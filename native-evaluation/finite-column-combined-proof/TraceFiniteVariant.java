// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;
import java.nio.file.*;
import static io.opencore.voxelpreview.Finite3DHostTest.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
/** Exact cross-build synthetic bytes/RGBA+D24/full F256 reports; host only. */
public final class TraceFiniteVariant {
 static int records;
 static void bytes(Path out,String name,byte[] b)throws Exception{
  Files.write(out.resolve(name),b,StandardOpenOption.CREATE_NEW);records++;
 }
 static void report(Path out,String p,long s)throws Exception{
  long[] v=info(s);ByteBuffer b=ByteBuffer.allocate(256*8).order(ByteOrder.LITTLE_ENDIAN);
  for(long x:v)b.putLong(x);bytes(out,p+".info",b.array());
 }
 static byte[] fr(Path out,String p,long s,long g)throws Exception{
  byte[] f=frame(s,g);bytes(out,p+".rgba-d24",f);report(out,p,s);return f;
 }
 static long open(Path p,boolean create,int profile){
  return nativeFinite3DOpen(new Context(p.toFile()),create,41,-1,-2,-1,8.2f,16.001f,12.2f,profile);
 }
 static void writer(Path root,Path out)throws Exception{
  for(int profile=0;profile<3;profile++){
   String name="p"+profile+"-";Path p=dir(root,"fixture-"+profile);long s=open(p,true,profile);ok(s>0);long g=1;
   byte[] initial=Files.readAllBytes(primary(p));wire(initial,1,1,0,0,8,info(s));bytes(out,name+"initial.nwp2",initial);report(out,name+"open",s);
   egl();begin(s,g);byte[] first=fr(out,name+"initial",s,g);craftCheck(s,g);
   equal(first,fr(out,name+"crafted",s,g));aim(s,g);fr(out,name+"aimed",s,g);placeCheck(s,g,-2,15);fr(out,name+"placed",s,g);
   int count=1;
   if(profile!=2){
    teleport(s,g,12.2f,17.001f,12.2f);aim(s,g);fr(out,name+"seam-aimed",s,g);
    craftCheck(s,g);fr(out,name+"seam-crafted",s,g);placeCheck(s,g,-1,0);fr(out,name+"seam-placed",s,g);count=2;
   }
   save(s,g,0);long[] v=info(s);byte[] saved=Files.readAllBytes(primary(p));wire(saved,1+2*count,1+count,count,0,8-2*count,v);
   equal(initial,Files.readAllBytes(previous(p)));bytes(out,name+"saved.nwp2",saved);bytes(out,name+"previous.nwp2",initial);report(out,name+"saved",s);
   if(profile!=2){
    stream(s,g,1_874_999,62,-1_874_999,19.2f,14.001f,12.2f);fr(out,name+"far",s,g);
    stream(s,g,-1,-2,-1,12.2f,17.001f,12.2f);fr(out,name+"return",s,g);
   }else{
    eq(nativeFinite3DBeginTeleport(s,g,v[6],v[133],v[135],1874999,62,-1874999,19.2f,14.001f,12.2f),-10);long[] a=info(s);
    for(int i:new int[]{4,5,6,7,8,9,10,11,12,13,133,134,135,137,138,139,225,226,227,228,229,230})eq(a[i],v[i]);report(out,name+"far-refused",s);
   }
   equal(saved,Files.readAllBytes(primary(p)));retire(s,g);save(s,0,0);equal(saved,Files.readAllBytes(primary(p)));report(out,name+"retired",s);close(s);
   // Reopen same exact synthetic data under the same library; no new grant.
   long q=open(p,false,profile);ok(q>s);ok(nativeFinite3DInfo(s)==null);v=info(q);wire(saved,1+2*count,1+count,count,0,8-2*count,v);
   equal(saved,Files.readAllBytes(primary(p)));report(out,name+"reopened-cpu",q);egl();begin(q,g);fr(out,name+"reopened",q,g);retire(q,g);close(q);
   equal(saved,Files.readAllBytes(primary(p)));
  }
 }
 static void reader(Path root,Path out)throws Exception{
  // Open exact prior synthetic writer bytes from the other independently
  // compiled variant; no writes, migration, grants or fallback.
  for(int profile=0;profile<3;profile++){
   String name="p"+profile+"-";Path p=root.resolve("fixture-"+profile);byte[] saved=Files.readAllBytes(primary(p));byte[] prev=Files.readAllBytes(previous(p));
   long s=open(p,false,profile);ok(s>0);int count=profile==2?1:2;wire(saved,1+2*count,1+count,count,0,8-2*count,info(s));
   bytes(out,name+"loaded.nwp2",saved);bytes(out,name+"prior.nwp2",prev);report(out,name+"loaded-cpu",s);
   egl();begin(s,1);fr(out,name+"loaded",s,1);retire(s,1);close(s);
   equal(saved,Files.readAllBytes(primary(p)));equal(prev,Files.readAllBytes(previous(p)));
  }
 }
 public static void main(String[] args)throws Exception{
  ok(args.length==3);Path input=Path.of(args[1]),out=Path.of(args[2]);ok(Files.isDirectory(input)&&Files.isDirectory(out));
  if(args[0].equals("write"))writer(input,out);else if(args[0].equals("read"))reader(input,out);else throw new IllegalArgumentException();
  System.out.println("PASS finite variant "+args[0]+" "+checks+" exact actual JNI predicates, "+frames+" RGBA+D24 + "+swaps+" accepted pbuffer swaps, "+records+" complete byte records");
 }
}
