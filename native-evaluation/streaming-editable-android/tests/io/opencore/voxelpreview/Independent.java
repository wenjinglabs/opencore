// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;import java.nio.file.*;import java.nio.file.attribute.*;
import java.security.*;import java.util.*;import java.util.concurrent.*;import java.util.concurrent.atomic.*;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;
import static io.opencore.voxelpreview.EditableHostEgl.*;
public class Independent{
 static int checks;static synchronized void ok(boolean v,String s){checks++;if(!v)throw new AssertionError(s);}
 static void eq(long a,long b){ok(a==b,"actual "+a+" expected "+b);}
 static long[] info(long s){long[] a=nativeEditableInfo(s);ok(a!=null&&a.length==64,"report exact");return a;}
 static byte[] dig(long[] a){var b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=11;i<15;i++)b.putLong(a[i]);return b.array();}
 static int frame(long s,long g,float dt,float look){return nativeEditableFrame(s,g,dt,0,0,0,look,false,160,120);}
 static int save(long s,long g,long[] a){return nativeEditableSave(s,g,a[5],a[4],dig(a));}
 static final CountDownLatch ready=new CountDownLatch(1),retire=new CountDownLatch(1),gone=new CountDownLatch(1),newReady=new CountDownLatch(1);
 static AtomicReference<Throwable> error=new AtomicReference<>();
 public static void main(String[] args)throws Exception{
  Path p=Path.of(args[0]);Files.createDirectories(p);Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxrwx--x"));
  long s=nativeEditableOpen(new Context(p.toFile()),true,-1,-1);ok(s>0,"new explicit create");
  Path primary=p.resolve("opencore-swd-private-v1/streaming-world-delta-v1/world.swd1");
  byte[] original=Files.readAllBytes(primary);long[] a=info(s);
  AtomicReference<Long> pixel=new AtomicReference<>();
  Thread t=new Thread(()->{try{
   ok(create(0),"first actual thread EGL");eq(nativeEditableRendererCreate(s,11),0);eq(frame(s,11,0,.5f),0);
   long[] first=info(s);eq(first[26],1);eq(first[27],1);
   eq(frame(s,11,Float.NaN,0),-1);ok(Arrays.equals(info(s),first),"invalid frame leaves prior report, not fresh success");
   eq(nativeEditableContextLost(s,11),-4);
   eq(nativeEditableSelect(s,11,7),0);eq(nativeEditableEdit(s,11,first[5],first[4],first[23],2),0);
   long[] dirty=info(s);eq(dirty[5],2);eq(dirty[6],1);eq(dirty[25],1);eq(dirty[27],0);
   eq(frame(s,11,0,0),0);pixel.set(pixelDigest());ok(pixel.get()>0,"placed pixels");
   eq(save(s,11,dirty),0);long[] saved=info(s);eq(saved[6],2);eq(saved[7],2);eq(saved[25],0);eq(saved[26],2);
   ready.countDown();retire.await();
   ok(destroy(0),"actual old context destroyed");gone.countDown();newReady.await();
   // New unrelated EGL current context on old TLS thread must not dispatch old generation.
   ok(create(1),"old thread new EGL");long[] now=info(s);
   eq(frame(s,11,0,1),-4);eq(nativeEditableSelect(s,11,2),-4);eq(nativeEditableRelease(s,11),-4);
   eq(nativeEditableEdit(s,11,now[5],now[4],now[23],1),-4);ok(Arrays.equals(info(s),now),"stale old gen no mutation");ok(destroy(1),"old thread new EGL cleanup");
  }catch(Throwable x){error.set(x);ready.countDown();gone.countDown();}});
  t.start();ok(ready.await(20,TimeUnit.SECONDS),"first thread ready");if(error.get()!=null)throw new RuntimeException(error.get());
  long[] stable=info(s);eq(stable[2],11);eq(stable[6],2);ok(!Arrays.equals(original,Files.readAllBytes(primary)),"saved wire changed");
  byte[] persisted=Files.readAllBytes(primary);ok(Arrays.equals(MessageDigest.getInstance("SHA-256").digest(persisted),dig(stable)),"exact durable digest");
  // CPU/nonowner or wrong generation cannot bypass active GL.
  eq(nativeEditableRendererCreate(s,12),-4);eq(save(s,0,stable),-4);
  eq(nativeEditableClose(s,stable[5],stable[4]),-4);
  for(int g:new int[]{0,10,11,12}){
   eq(nativeEditableFrame(s,g,0,0,0,0,0,false,160,120),-4);
   eq(nativeEditableEdit(s,g,stable[5],stable[4],stable[23],1),-4);
   eq(nativeEditableMove(s,g,stable[5],stable[4],stable[23],0,-1,1),-4);
   eq(nativeEditableRelease(s,g),-4);
  }
  ok(Arrays.equals(info(s),stable),"nonowner rejected exact current state");
  retire.countDown();ok(gone.await(20,TimeUnit.SECONDS),"actual EGL old destroy done");if(error.get()!=null)throw new RuntimeException(error.get());
  eq(nativeEditableContextLost(s,11),0);eq(info(s)[2],0);eq(nativeEditableContextLost(s,11),-4);
  ok(create(0),"main replacement context");eq(nativeEditableRendererCreate(s,11),-4);eq(nativeEditableRendererCreate(s,12),0);
  eq(frame(s,12,0,0),0);eq(pixelDigest(),pixel.get());eq(info(s)[26],3);
  newReady.countDown();t.join(20000);ok(!t.isAlive()&&error.get()==null,"old thread stale generation test");
  long[] before=info(s);eq(nativeEditableEdit(s,12,before[5],before[4]-1,before[23],1),-11);eq(nativeEditableMove(s,12,before[5],before[4],before[23]-1,0,-1,1),-11);
  ok(Arrays.equals(info(s),before),"stale id/op exact");
  eq(nativeEditableRelease(s,12),0);ok(destroy(0),"new actual release destroy");long[] last=info(s);eq(nativeEditableClose(s,last[5],last[4]),0);ok(nativeEditableInfo(s)==null,"lease removed");
  ok(Arrays.equals(persisted,Files.readAllBytes(primary)),"exact no unintended writes");
  System.out.println("PASS independent actual cross-thread EGL and durable JNI: "+checks+" checks, old generation refuses, known loss only after actual teardown, exact pixel+saved bytes");
 }
}
