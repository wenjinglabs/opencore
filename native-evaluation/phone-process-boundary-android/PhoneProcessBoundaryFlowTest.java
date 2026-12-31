// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.ArrayDeque;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;
import static io.opencore.voxelpreview.PhoneProcessBoundaryFlow.*;

final class PhoneProcessBoundaryFlowTest {
    static int checks;static synchronized void yes(boolean x,String why){checks++;if(!x)throw new AssertionError(why+" @"+checks);}
    static final class Harness implements PhoneProcessBoundary.Reader,PhoneProcessBoundaryFlow.Clock,PhoneProcessBoundaryFlow.Worker,PhoneProcessBoundaryFlow.Delivery{
        Object scope=new Object();volatile long now=10_000_000_000L,cpu=100;volatile int reads,thermal;
        volatile Thread worker;final ArrayDeque<Runnable> jobs=new ArrayDeque<>();
        final BlockingQueue<Runnable> ui=new LinkedBlockingQueue<>();
        int events;boolean rejectWorker,inlineWorker,wrongWorker,failPost,failAfterPost,inlinePost;
        CountDownLatch memoryEntered,memoryGo,earlyEntered,earlyGo;
        final PhoneProcessBoundaryFlow flow=new PhoneProcessBoundaryFlow(()->scope,this,this,this,this,()->events++);
        public long now(){return now;}
        public void execute(Runnable job){
            if(rejectWorker)throw new RejectedExecutionException("fake rejection");
            if(inlineWorker)job.run();else jobs.add(job);
        }
        public boolean currentThread(){return !wrongWorker&&Thread.currentThread()==worker;}
        public boolean post(Runnable callback){
            if(failPost)return false;
            if(inlinePost){callback.run();return true;}
            ui.add(callback);
            if(earlyEntered!=null){CountDownLatch entered=earlyEntered,go=earlyGo;earlyEntered=null;entered.countDown();try{if(!go.await(10,TimeUnit.SECONDS))throw new AssertionError("early wait");}catch(InterruptedException e){throw new AssertionError(e);}}
            if(failAfterPost)return false;
            return true;
        }
        void reader(){yes(Thread.currentThread()==worker,"actual dedicated off-main sample");reads++;}
        public long elapsedNs(){reader();return now;}
        public long processCpuMs(){reader();return cpu;}
        public PhoneProcessBoundary.Memory memory(){
            reader();
            if(memoryEntered!=null){memoryEntered.countDown();try{if(!memoryGo.await(10,TimeUnit.SECONDS))throw new AssertionError("held memory");}catch(InterruptedException e){throw new AssertionError(e);}}
            now+=100_000_000L;cpu+=3;return new PhoneProcessBoundary.Memory(4000,1000,3000,20000);
        }
        public int thermal(){reader();return thermal;}
        Thread dispatch() {
            Runnable job=jobs.remove();Thread t=new Thread(()->{worker=Thread.currentThread();job.run();},"test-sampling-only");t.start();return t;
        }
        void waitWorker(Thread t)throws Exception{t.join(10_000);yes(!t.isAlive(),"worker settled");}
        void uiOne()throws Exception{Runnable r=ui.poll(5,TimeUnit.SECONDS);yes(r!=null,"exact queued UI wakeup");r.run();}
        void sample()throws Exception{waitWorker(dispatch());uiOne();}
        void start()throws Exception{yes(flow.start()&&flow.sampling(),"explicit start");sample();yes(flow.phase()==Phase.RUNNING&&!flow.sampling(),"actual start only after worker result");}
        String finish()throws Exception{now=11_100_000_000L;cpu=503;thermal=3;yes(flow.end()&&flow.phase()==Phase.ENDING,"explicit end");sample();yes(flow.phase()==Phase.READY&&flow.copy()==null&&flow.previewed()==null,"no hidden JSON or copy before explicit preview");String result=flow.reveal();yes(result!=null&&flow.phase()==Phase.PREVIEWED&&result==flow.copy()&&result==flow.previewed(),"copy exactly explicit preview");return result;}
    }
    static String exact()throws Exception{
        Harness h=new Harness();h.scope=null;yes(!h.flow.start()&&h.jobs.isEmpty()&&h.reads==0,"no authority no sample");
        h.scope=new Object();h.flow.synchronize();yes(h.flow.canStart()&&!h.flow.canEnd()&&!h.flow.canCopy(),"scope readiness");
        yes(h.flow.start()&&!h.flow.start()&&!h.flow.end()&&h.jobs.size()==1&&h.reads==0,"duplicate request no work");
        h.sample();int reads=h.reads;yes(h.flow.canEnd()&&!h.flow.canStart()&&!h.flow.canPreview()&&reads==6,"exact start boundary");
        for(int i=0;i<500;i++){h.flow.synchronize();yes(h.flow.phase()==Phase.RUNNING&&h.reads==reads&&h.jobs.isEmpty(),"UI scope check no sample/timer");}
        String report=h.finish();yes(h.reads==12&&report.contains("\"elapsed_wall_ns\":1000000000")&&report.contains("\"process_cpu_ms\":400")&&report.contains("\"sample_cpu_ms_start\":3")&&!report.contains("10000000000"),"exact boundary report excludes sample cost and absolute clocks");
        h.scope=new Object();h.flow.synchronize();yes(h.flow.copy()==null&&h.flow.previewed()==null&&h.flow.phase()==Phase.INVALID,"old report revoked at scope loss");
        return report;
    }
    static void cancellation()throws Exception{
        Harness h=new Harness();Object old=h.scope;yes(h.flow.start(),"queued start");
        h.scope=null;h.flow.synchronize();h.waitWorker(h.dispatch());yes(h.reads==0&&h.ui.isEmpty()&&h.flow.phase()==Phase.INVALID,"revoked queued start no reader even if invoked later");
        h.scope=old;h.start();h.now=11_100_000_000L;h.cpu=503;yes(h.flow.end(),"queued end");int reads=h.reads;
        h.flow.cancel();h.waitWorker(h.dispatch());yes(h.reads==reads&&h.ui.isEmpty()&&h.flow.copy()==null,"cancel queued end no reader");
        h.start();h.now+=1_000_000_000L;h.cpu+=400;yes(h.flow.end(),"queued end result");
        h.waitWorker(h.dispatch());yes(!h.ui.isEmpty(),"actual end receipt queued");
        h.scope=new Object();h.flow.synchronize();h.uiOne();yes(h.flow.phase()==Phase.INVALID&&!h.flow.canPreview(),"stale posted receipt cannot publish after scope change");
        h.start();h.flow.revoke();yes(!h.flow.canEnd()&&h.flow.previewed()==null,"explicit lifecycle revokes active accepted start");
        // Claimed sample may finish safely, but cannot publish after pause.
        Harness held=new Harness();held.memoryEntered=new CountDownLatch(1);held.memoryGo=new CountDownLatch(1);
        yes(held.flow.start(),"held explicit start");Thread t=held.dispatch();yes(held.memoryEntered.await(5,TimeUnit.SECONDS),"actual reader claimed");
        held.scope=null;held.flow.synchronize();held.memoryGo.countDown();held.waitWorker(t);
        yes(held.reads==6&&held.ui.isEmpty()&&held.flow.phase()==Phase.INVALID,"completed old reader no late publish, no interruption/guess");
    }
    static void deadline()throws Exception{
        Harness late=new Harness();late.start();late.now=131_000_000_001L;int reads=late.reads;
        yes(!late.flow.end()&&late.flow.failure()==Failure.DEADLINE&&late.jobs.isEmpty()&&late.reads==reads,"deadline before requesting end avoids sample");
        Harness queued=new Harness();queued.start();queued.now=11_000_000_000L;yes(queued.flow.end(),"end requested in time");
        queued.now=131_000_000_000L;queued.sample();yes(queued.reads==6&&queued.flow.failure()==Failure.DEADLINE,"late worker no extra boundary read");
        Harness completion=new Harness();completion.start();completion.now=129_950_000_000L;yes(completion.flow.end(),"end near deadline, capture allowed");
        completion.sample();yes(completion.reads==12&&completion.flow.failure()==Failure.DEADLINE&&!completion.flow.canPreview(),"capture completion too late invalidates despite valid subset interval");
        Harness rollback=new Harness();rollback.start();rollback.now=9;yes(!rollback.flow.end()&&rollback.flow.failure()==Failure.CLOCK&&rollback.reads==6,"clock rollback no capture");
        Harness overflow=new Harness();overflow.now=Long.MAX_VALUE;yes(!overflow.flow.start()&&overflow.flow.failure()==Failure.CLOCK&&overflow.jobs.isEmpty(),"overflow rejects");
    }
    static void dispatch()throws Exception{
        Harness h=new Harness();h.rejectWorker=true;yes(!h.flow.start()&&h.flow.failure()==Failure.DISPATCH&&h.reads==0,"executor rejection");
        Harness inline=new Harness();inline.inlineWorker=true;inline.inlinePost=true;yes(!inline.flow.start()&&inline.flow.failure()==Failure.SAMPLE&&inline.reads==0,"inline worker not authorized even if UI delivery inline");
        Harness wrong=new Harness();wrong.wrongWorker=true;yes(wrong.flow.start(),"wrong worker request");wrong.sample();yes(wrong.flow.failure()==Failure.SAMPLE&&wrong.reads==0,"not dedicated worker no sample");
        Harness failed=new Harness();failed.failPost=true;yes(failed.flow.start(),"sample requested");failed.waitWorker(failed.dispatch());failed.flow.synchronize();yes(failed.flow.failure()==Failure.DISPATCH&&!failed.flow.canPreview(),"post failure exact revoked, no retry");
        Harness after=new Harness();after.failAfterPost=true;yes(after.flow.start(),"sample requested");after.waitWorker(after.dispatch());after.uiOne();after.flow.synchronize();yes(after.flow.failure()==Failure.DISPATCH&&!after.flow.canEnd(),"failed-after-enqueue callback cannot publish");
        Harness wrongUi=new Harness();wrongUi.inlinePost=true;yes(wrongUi.flow.start(),"sample request");wrongUi.waitWorker(wrongUi.dispatch());wrongUi.flow.synchronize();yes(wrongUi.flow.failure()==Failure.DISPATCH&&!wrongUi.flow.canEnd(),"foreign delivery fail closed");
        Harness early=new Harness();early.earlyEntered=new CountDownLatch(1);early.earlyGo=new CountDownLatch(1);
        CountDownLatch entered=early.earlyEntered;yes(early.flow.start(),"early acknowledged start");
        Thread t=early.dispatch();yes(entered.await(5,TimeUnit.SECONDS),"worker posted before return");early.uiOne();
        yes(early.flow.phase()==Phase.STARTING,"early UI callback cannot settle before post acknowledgment");early.earlyGo.countDown();early.waitWorker(t);early.uiOne();
        yes(early.flow.phase()==Phase.RUNNING&&early.ui.isEmpty(),"exact one replacement wake after acknowledged enqueue");early.flow.cancel();
    }
    static void boundedWorker()throws Exception{
        PhoneProcessSampleWorker w=PhoneProcessSampleWorker.INSTANCE;CountDownLatch begun=new CountDownLatch(1),release=new CountDownLatch(1),done=new CountDownLatch(2);
        AtomicInteger count=new AtomicInteger();Thread[] t=new Thread[2];yes(!w.currentThread(),"UI not worker");
        w.execute(()->{t[0]=Thread.currentThread();if(w.currentThread())count.incrementAndGet();begun.countDown();try{release.await(5,TimeUnit.SECONDS);}catch(InterruptedException e){throw new AssertionError(e);}finally{done.countDown();}});
        yes(begun.await(5,TimeUnit.SECONDS),"worker actual started");w.execute(()->{t[1]=Thread.currentThread();if(w.currentThread())count.incrementAndGet();done.countDown();});
        try{w.execute(()->{});throw new AssertionError("queue not bounded");}catch(RejectedExecutionException expected){checks++;}
        release.countDown();yes(done.await(5,TimeUnit.SECONDS)&&count.get()==2&&t[0]==t[1],"single dedicated worker and one queued bound");
        // Last action in this JVM: intentional fatal worker termination,
        // no replacement identity and no queue acceptance with known dead worker.
        CountDownLatch kill=new CountDownLatch(1),fatalEntered=new CountDownLatch(1);
        w.execute(()->{Thread.currentThread().setUncaughtExceptionHandler((thread,error)->{});fatalEntered.countDown();try{kill.await(5,TimeUnit.SECONDS);}catch(InterruptedException e){throw new AssertionError(e);}throw new AssertionError("synthetic worker termination");});
        yes(fatalEntered.await(5,TimeUnit.SECONDS),"known worker entered fatal case");kill.countDown();t[0].join(5000);
        yes(!t[0].isAlive(),"actual prior worker terminated");
        try{w.execute(()->{throw new AssertionError("replacement owner");});throw new AssertionError("known terminated worker accepted");}catch(RejectedExecutionException expected){checks++;}
    }
    public static void main(String[] args)throws Exception{
        String json=exact();cancellation();deadline();dispatch();boundedWorker();
        System.out.println("PASS "+checks+" explicit local boundary UI flow assertions, exact two sampling requests, deadline/cancel/stale/worker/receipt/preview, no automatic capture");
        System.out.println(json);
    }
}
