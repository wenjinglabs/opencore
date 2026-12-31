// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
final class PhoneProcessBoundaryTest {
    static final class Held implements PhoneProcessBoundary.Reader {
        final java.util.concurrent.CountDownLatch entered=new java.util.concurrent.CountDownLatch(1),go=new java.util.concurrent.CountDownLatch(1);
        public long elapsedNs(){return 10_000_000_000L;}
        public long processCpuMs(){return 100;}
        public PhoneProcessBoundary.Memory memory(){entered.countDown();try{go.await();}catch(InterruptedException ignored){Thread.currentThread().interrupt();throw new IllegalStateException();}return PhoneProcessBoundary.Memory.unknown();}
        public int thermal(){return 0;}
    }
    static int checks;
    static void check(boolean b){checks++;if(!b)throw new AssertionError("boundary "+checks);}
    static final class Fake implements PhoneProcessBoundary.Reader{
        long w,c;int thermal=0;boolean fail;int reads;Fake(long w,long c){this.w=w;this.c=c;}
        public long elapsedNs(){reads++;return w;}
        public long processCpuMs(){reads++;return c;}
        public PhoneProcessBoundary.Memory memory(){
            reads++;w+=100_000_000L;c+=3;
            if(fail)throw new IllegalStateException("synthetic failure");
            return new PhoneProcessBoundary.Memory(4000,1000,3000,20000);
        }
        public int thermal(){reads++;return thermal;}
    }
    static PhoneProcessBoundary.Receipt capture(PhoneProcessBoundary.Ticket t,Fake f)throws Exception{
        final PhoneProcessBoundary.Receipt[] a=new PhoneProcessBoundary.Receipt[1];
        Thread worker=new Thread(()->a[0]=PhoneProcessBoundary.capture(t,f));worker.start();worker.join();return a[0];
    }
    static PhoneProcessBoundary.Receipt begin(PhoneProcessBoundary.Window w,Object scope,Fake f)throws Exception{
        PhoneProcessBoundary.Ticket t=w.requestStart(scope);check(t!=null);
        PhoneProcessBoundary.Receipt r=capture(t,f);check(r!=null&&w.acceptStart(scope,r));return r;
    }
    static Fake start(){return new Fake(10_000_000_000L,100);}
    static Fake end(){return new Fake(11_100_000_000L,503);}
    public static void main(String[]args)throws Exception{
        Object scope=new Object(),other=new Object();Fake a=start(),b=end();b.thermal=3;
        PhoneProcessBoundary.Window w=new PhoneProcessBoundary.Window(scope);
        check(w.requestStart(other)==null);PhoneProcessBoundary.Ticket st=w.requestStart(scope);check(st!=null&&w.requestStart(scope)==null);
        check(PhoneProcessBoundary.capture(st,a)==null); // UI refuses and doesn't consume
        PhoneProcessBoundary.Receipt sr=capture(st,a);check(sr!=null&&capture(st,a)==null);
        check(!w.acceptStart(other,sr)&&w.acceptStart(scope,sr)&&!w.acceptStart(scope,sr));
        PhoneProcessBoundary.Ticket et=w.requestEnd(scope);check(et!=null&&w.requestEnd(scope)==null);
        PhoneProcessBoundary.Receipt er=capture(et,b);
        check(w.finish(other,er)==null&&w.finish(scope,sr)==null);
        PhoneProcessBoundary.Report report=w.finish(scope,er);check(report!=null);
        check(report.elapsedWallNs==1_000_000_000L&&report.processCpuMs==400);
        check(report.json().contains("\"sample_wall_ns_start\":100000000"));
        check(report.json().contains("\"sample_cpu_ms_end\":3"));
        check(!report.json().contains("10000000000")&&!report.json().contains("11100000000"));
        check(w.finish(scope,er)==null&&w.requestStart(scope)==null);
        w=new PhoneProcessBoundary.Window(scope);begin(w,scope,start());w.revoke(other);check(w.finish(scope,capture(w.requestEnd(scope),end()))!=null);
        w=new PhoneProcessBoundary.Window(scope);begin(w,scope,start());et=w.requestEnd(scope);er=capture(et,end());w.revoke(scope);check(w.finish(scope,er)==null);
        w=new PhoneProcessBoundary.Window(scope);st=w.requestStart(scope);sr=capture(st,start());w.revoke(scope);check(!w.acceptStart(scope,sr));
        w=new PhoneProcessBoundary.Window(scope);begin(w,scope,end());check(w.finish(scope,capture(w.requestEnd(scope),start()))==null);
        w=new PhoneProcessBoundary.Window(scope);begin(w,scope,start());check(w.finish(scope,capture(w.requestEnd(scope),new Fake(11_200_000_000L,99)))==null);
        w=new PhoneProcessBoundary.Window(scope);begin(w,scope,start());check(w.finish(scope,capture(w.requestEnd(scope),new Fake(131_000_000_001L,200)))==null);
        Fake unavailable=end();unavailable.fail=true;unavailable.thermal=100;
        w=new PhoneProcessBoundary.Window(scope);begin(w,scope,start());PhoneProcessBoundary.Report partial=w.finish(scope,capture(w.requestEnd(scope),unavailable));
        check(partial!=null&&partial.json().contains("\"thermal_status_end\":null")&&partial.json().contains("\"memory_end\":{\"pss_kib\":null"));
        // Foreign ticket from a different window (same caller scope) no success.
        PhoneProcessBoundary.Window w1=new PhoneProcessBoundary.Window(scope),w2=new PhoneProcessBoundary.Window(scope);
        PhoneProcessBoundary.Ticket t1=w1.requestStart(scope),t2=w2.requestStart(scope);
        PhoneProcessBoundary.Receipt r1=capture(t1,start());
        check(!w2.acceptStart(scope,r1)&&w1.acceptStart(scope,r1));
        w2.fail(scope,t1);check(w2.acceptStart(scope,capture(t2,start())));
        et=w2.requestEnd(scope);w2.fail(scope,et);check(w2.finish(scope,capture(et,end()))==null);
        final PhoneProcessBoundary.Window foreign=new PhoneProcessBoundary.Window(scope);
        Thread t=new Thread(()->{check(foreign.requestStart(scope)==null);check(foreign.requestEnd(scope)==null);foreign.revoke(scope);});
        t.start();t.join();begin(foreign,scope,start());check(foreign.finish(scope,capture(foreign.requestEnd(scope),end()))!=null);
        for(long bad:new long[]{-2,PhoneProcessBoundary.MAX_KIB+1,Long.MAX_VALUE}){
            try{new PhoneProcessBoundary.Memory(bad,1,1,1);throw new AssertionError();}catch(IllegalArgumentException expected){checks++;}
        }
        // An invalid sample clock throws no report, consumes one ticket; caller
        // must report exact rejection and revoke rather than fabricate result.
        w=new PhoneProcessBoundary.Window(scope);st=w.requestStart(scope);
        check(capture(st,new Fake(-1,1))==null&&capture(st,start())==null);
        w.fail(scope,st);check(w.requestStart(scope)==null);
        // Revoked queued sample must not even invoke the reader.
        w=new PhoneProcessBoundary.Window(scope);st=w.requestStart(scope);w.revoke(scope);
        Fake never=start();check(capture(st,never)==null&&never.reads==0);
        w=new PhoneProcessBoundary.Window(scope);begin(w,scope,start());et=w.requestEnd(scope);w.fail(scope,et);
        Fake neverEnd=end();check(capture(et,neverEnd)==null&&neverEnd.reads==0);
        // Already claimed sample can finish but exact revoked receipt cannot
        // publish anything. Use controlled worker, not sleeps.
        w=new PhoneProcessBoundary.Window(scope);final PhoneProcessBoundary.Ticket active=w.requestStart(scope);
        Held held=new Held();final PhoneProcessBoundary.Receipt[] h=new PhoneProcessBoundary.Receipt[1];
        Thread worker=new Thread(()->h[0]=PhoneProcessBoundary.capture(active,held));worker.start();
        held.entered.await();w.revoke(scope);held.go.countDown();worker.join();
        check(h[0]!=null&&!w.acceptStart(scope,h[0])&&w.requestEnd(scope)==null);
        System.out.println("PASS "+checks+" exact one-use process boundary cases and sample cost exclusion; synthetic only");
        System.out.println(report.json());
    }
}
