package io.opencore.coldownerbench;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicInteger;
public final class HostJniCheck{
 static void check(boolean x){if(!x)throw new AssertionError();}
 public static void main(String[] args)throws Exception {
   String first=NativeColdOwner.runExplicit(NativeColdOwner.Profile.QUICK);
   check(first.contains("\"report_valid\":true"));check(first.contains("\"rendered_frames\":0"));
   CountDownLatch ready=new CountDownLatch(4),start=new CountDownLatch(1);
   AtomicInteger ok=new AtomicInteger(),busy=new AtomicInteger(),bad=new AtomicInteger();
   Thread[] ts=new Thread[4];for(int i=0;i<4;i++){ts[i]=new Thread(()->{
     ready.countDown();try{start.await();String r=NativeColdOwner.runExplicit(NativeColdOwner.Profile.FULL);check(r.contains("\"report_valid\":true"));ok.incrementAndGet();}catch(IllegalStateException ex){if(ex.getMessage().contains("busy"))busy.incrementAndGet();else bad.incrementAndGet();}catch(Throwable x){bad.incrementAndGet();}
   });ts[i].start();}
   ready.await();start.countDown();for(Thread t:ts)t.join();
   check(ok.get()==1&&busy.get()==3&&bad.get()==0);
   String last=NativeColdOwner.runExplicit(NativeColdOwner.Profile.QUICK);check(last.contains("\"report_valid\":true"));
   System.out.println("PASS actual JNI quick/full exclusive four simultaneous attempts 1 completed/3 busy, post-run reusable; full valid JSON only");
 }
}
