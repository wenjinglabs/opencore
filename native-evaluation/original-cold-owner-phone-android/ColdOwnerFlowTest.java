// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;
import static io.opencore.voxelpreview.ColdOwnerBenchmarkFlow.*;

final class ColdOwnerFlowTest {
    static int n;static synchronized void ok(boolean b,String why){n++;if(!b)throw new AssertionError(why+" @"+n);}
    static String rawQuick,rawFull;
    static String envelope(String raw){return "{\"local_only\":true,\"thermal_status_start\":null,\"thermal_status_end\":null,\"thermal_observation\":\"unavailable\",\"physical_temperature_celsius\":null,\"native_report\":"+raw+"}";}
    static String report(Profile p){return envelope(p==Profile.QUICK?rawQuick:rawFull);}
    static void parser(){
        String q=report(Profile.QUICK),f=report(Profile.FULL);
        var a=ColdOwnerReportCheck.host(q,Profile.QUICK);var b=ColdOwnerReportCheck.host(f,Profile.FULL);
        ok(a!=null&&a.workloads==5&&a.pairs==20&&a.json==q&&b!=null&&b.workloads==13&&b.pairs==156,"exact stored native fixture");
        ok(ColdOwnerReportCheck.android(q,Profile.QUICK)==null&&ColdOwnerReportCheck.host(q,Profile.FULL)==null,"host cannot enter phone target or wrong profile");
        String synthetic=q.replace("\"arch\":\"x86_64\"","\"arch\":\"aarch64\"").replace("\"os\":\"linux\"","\"os\":\"android\"");
        ok(ColdOwnerReportCheck.android(synthetic,Profile.QUICK)!=null,"synthetic target parser only");
        for(String x:new String[]{
            q.substring(0,q.length()-1),q+"{}",q.replace("\"local_only\":true","\"local_only\":true,\"local_only\":true"),
            q.replace("\"local_only\":true","\"local_only\":1"),q.replace("\"thermal_status_start\":null","\"thermal_status_start\":3"),
            q.replace("\"thermal_observation\":\"unavailable\"","\"thermal_observation\":\"same_reported_status\""),
            q.replace("\"oracle_ok\":true","\"oracle_ok\":false"),q.replace("\"sections_per_operation\":18","\"sections_per_operation\":19"),
            q.replace("\"order\":\"AF\"","\"order\":\"FA\""),q.replace("\"profile\":\"quick\"","\"profile\":\"full\""),
            q.replace("\"report_valid\":true","\"report_valid\":false"),q.replace("\"rendered_frames\":0","\"rendered_frames\":1"),
            q.replace("\"network\":false","\"network\":true"),q.replace("\"source_identity\":\"36","\"source_identity\":\"ff"),
            q.replaceFirst("\"a_cpu_ns\":[0-9]+","\"a_cpu_ns\":0"),q.replaceFirst("\"a_wall_ns\":[0-9]+","\"a_wall_ns\":9223372036854775807"),
            q.replaceFirst("\"metadata_bytes\":[0-9]+","\"metadata_bytes\":0"),
            q.replaceFirst("\"oracle_wire_sha256\":\"[a-z0-9]+\"", "\"oracle_wire_sha256\":\"arbitrary\""),
            q.replace("\"operations_per_sample\":2","\"operations_per_sample\":2.0"),q.replace("\"operations_per_sample\":2","\"operations_per_sample\":2,\"unexpected\":true"),
            q.replaceFirst("\"order\":\"AF\"","\"order\":\"A\\\\u0046\"")," ".repeat(ColdOwnerReportCheck.MAX+1),
            q.replace("\"scope\":\"original_read_only_cold_owner_ab\"","\"scope\":\"伪造\"")
        })ok(ColdOwnerReportCheck.host(x,Profile.QUICK)==null,"reject malformed fixture");
    }
    static void isolation()throws Exception{
        for(StreamingEntryGate.Mode mode:StreamingEntryGate.Mode.values()){
            if(mode==StreamingEntryGate.Mode.COLD_OWNER)continue;
            var gate=new StreamingEntryGate();var iso=new ColdOwnerIsolation(gate);
            var p=gate.offer(mode);ok(p!=null&&iso.offer(false)==null,"other mode pending");
            ok(gate.claim(mode)==p&&iso.offer(false)==null,"other mode active/parked");
            ok(gate.finish(p)&&iso.canOffer(false),"actual shared release");
        }
        var gate=new StreamingEntryGate();var iso=new ColdOwnerIsolation(gate);
        ok(!iso.canOffer(true)&&iso.offer(true)==null,"independent viewer busy");
        ok(iso.enterOldOwner()&&iso.oldEntered()&&!iso.canOffer(false),"sticky older admission even failed init");
        gate=new StreamingEntryGate();iso=new ColdOwnerIsolation(gate);var t=iso.offer(false);
        ok(t!=null&&!iso.enterOldOwner()&&iso.oldEntered()&&iso.claim(false)==null&&!gate.busy(),"denied stale old entrance poisons pending diagnostic");
        gate=new StreamingEntryGate();iso=new ColdOwnerIsolation(gate);t=iso.offer(false);ok(iso.claim(false)==t,"exact claim");
        ok(!iso.enterOldOwner()&&!iso.canRun(t)&&iso.finish(t)&&!iso.canOffer(false),"denied old active entrance invalidates report, no takeover");
        // Race offer vs process application worker admission; both cannot win.
        for(int i=0;i<200;i++){
            var g=new StreamingEntryGate();var exact=new ColdOwnerIsolation(g);
            AtomicReference<StreamingEntryGate.Entry> e=new AtomicReference<>();AtomicReference<ColdOwnerIsolation.Work> w=new AtomicReference<>();
            CountDownLatch go=new CountDownLatch(1);
            Thread a=new Thread(()->{try{go.await();e.set(exact.offer(false));}catch(InterruptedException x){throw new AssertionError(x);}});
            Thread b=new Thread(()->{try{go.await();w.set(exact.beginWork());}catch(InterruptedException x){throw new AssertionError(x);}});
            a.start();b.start();go.countDown();a.join();b.join();ok((e.get()!=null)!=(w.get()!=null),"mutex actual offer and app work exclusion");
            if(e.get()!=null){ok(exact.claim(false)==e.get()&&exact.beginWork()==null&&exact.finish(e.get()),"active cold rejects every app queue");}
            else{ok(exact.claimWork(w.get())&&!exact.cancelWork(w.get())&&exact.offer(false)==null,"claimed app permit no cancel or cold");exact.finishWork(w.get());ok(exact.canOffer(false),"actual app completion");}
        }
    }
    static void workQueue()throws Exception{
        var gate=new StreamingEntryGate();var iso=new ColdOwnerIsolation(gate);ArrayDeque<Runnable> queue=new ArrayDeque<>();AtomicInteger ran=new AtomicInteger();
        ok(iso.enqueue(queue::add,ran::incrementAndGet)&&!iso.workIdle()&&iso.offer(false)==null,"app queued work excludes cold even before executor runs");
        Runnable stale=queue.remove();stale.run();stale.run();ok(ran.get()==1&&iso.workIdle()&&iso.canOffer(false),"actual single claim/return releases only once");
        ok(!iso.enqueue(r->{queue.add(r);throw new RejectedExecutionException();},ran::incrementAndGet),"throw after enqueue cancels unclaimed permit");
        queue.remove().run();ok(ran.get()==1&&iso.workIdle(),"stale canceled queue no work");
        var e=iso.offer(false);ok(e!=null&&!iso.enqueue(queue::add,ran::incrementAndGet)&&queue.isEmpty(),"cold pending stops application submission");
        ok(iso.claim(false)==e&&!iso.enqueue(queue::add,ran::incrementAndGet),"cold active stops native/file dispatch");ok(iso.finish(e),"exact cold release");
        CountDownLatch entered=new CountDownLatch(1),go=new CountDownLatch(1);AtomicReference<Thread> thread=new AtomicReference<>();
        ok(iso.enqueue(r->{Thread t=new Thread(r);thread.set(t);t.start();try{if(!entered.await(5,TimeUnit.SECONDS))throw new AssertionError();}catch(InterruptedException x){throw new AssertionError(x);}throw new RejectedExecutionException();},()->{
            entered.countDown();try{if(!go.await(5,TimeUnit.SECONDS))throw new AssertionError();}catch(InterruptedException x){throw new AssertionError(x);}
        }),"throw after actual worker claim preserves permit");
        ok(!iso.workIdle()&&iso.offer(false)==null,"claimed cross-Activity work remains excluded");
        go.countDown();thread.get().join(5000);ok(!thread.get().isAlive()&&iso.workIdle(),"actual worker return releases");
        // Unexpected fatal task cannot invent return proof.
        try{iso.enqueue(Runnable::run,()->{throw new AssertionError("synthetic fatal app worker");});throw new AssertionError("no failure");}catch(AssertionError expected){}
        ok(!iso.workIdle()&&iso.offer(false)==null,"fatal uncertain app work blocks future cold");
    }
    static final class Fixture{
        final StreamingEntryGate gate=new StreamingEntryGate();final ColdOwnerIsolation iso=new ColdOwnerIsolation(gate);
        final ArrayDeque<Runnable> jobs=new ArrayDeque<>();final BlockingQueue<Runnable> calls=new LinkedBlockingQueue<>();
        final ColdOwnerBenchmarkFlow flow;final Visit visit;volatile Thread worker;volatile int runs;int changes;
        volatile boolean authority=true;boolean drop,wrong,fatal;CountDownLatch entered,go;
        Fixture(){var t=iso.offer(false);ok(t!=null&&iso.claim(false)==t,"cold entry");
            flow=new ColdOwnerBenchmarkFlow(iso,t,new Worker(){public void execute(Runnable r){jobs.add(r);}public boolean currentThread(){return !wrong&&Thread.currentThread()==worker;}},
            p->{runs++;if(entered!=null){entered.countDown();try{go.await(5,TimeUnit.SECONDS);}catch(InterruptedException x){throw new AssertionError(x);}}if(fatal)throw new AssertionError("fatal");return report(p);},ColdOwnerReportCheck::host,r->{if(drop)return false;calls.add(r);return true;},()->authority);
            visit=flow.attach(()->changes++);ok(visit!=null&&!flow.canStart(visit),"not foreground");flow.foreground(visit,true);}
        Thread dispatch(){Runnable r=jobs.remove();Thread t=new Thread(()->{worker=Thread.currentThread();try{r.run();}catch(AssertionError e){if(!fatal)throw e;}});t.start();return t;}
        void join(Thread t)throws Exception{t.join(10000);ok(!t.isAlive(),"actual worker returned");}
        void wake()throws Exception{Runnable r=calls.poll(5,TimeUnit.SECONDS);ok(r!=null,"posted proof");r.run();}
        void barred(){for(StreamingEntryGate.Mode m:StreamingEntryGate.Mode.values())ok(gate.offer(m)==null,"all other gate modes barred");ok(iso.beginWork()==null,"app worker barred");}
    }
    static void flow()throws Exception{
        Fixture f=new Fixture();ok(f.flow.start(f.visit,Profile.QUICK)&&f.flow.busy()&&!f.flow.start(f.visit,Profile.FULL)&&f.runs==0,"one explicit run");f.barred();
        f.join(f.dispatch());f.flow.reconcile();ok(!f.flow.busy()&&f.flow.phase()==Phase.READY&&f.flow.copy(f.visit)==null,"ready no preview/copy");
        String exact=f.flow.reveal(f.visit);ok(exact!=null&&exact==f.flow.copy(f.visit),"exact deliberate preview/copy");
        ok(f.flow.start(f.visit,Profile.FULL),"explicit another run");int changes=f.changes;f.wake();ok(f.changes==changes&&f.flow.busy(),"stale old result cannot settle newer run");
        f.join(f.dispatch());f.wake();ok(f.flow.report(f.visit).pairs==156&&f.flow.previewed(f.visit)==null,"second no hidden copy");
        f.flow.foreground(f.visit,false);ok(f.flow.copy(f.visit)==null,"focus loss wipes report");f.flow.detach(f.visit);ok(f.flow.closed()&&!f.gate.busy(),"no worker actual release");
        Fixture queued=new Fixture();ok(queued.flow.start(queued.visit,Profile.QUICK),"queued");queued.flow.detach(queued.visit);ok(queued.flow.closed(),"cancel unclaimed exact");queued.join(queued.dispatch());ok(queued.runs==0,"stale job no native");
        Fixture held=new Fixture();held.entered=new CountDownLatch(1);held.go=new CountDownLatch(1);ok(held.flow.start(held.visit,Profile.FULL),"held");
        Thread t=held.dispatch();ok(held.entered.await(5,TimeUnit.SECONDS),"actual runner claimed");held.flow.foreground(held.visit,false);held.flow.detach(held.visit);ok(held.flow.busy()&&!held.flow.closed(),"detach keeps claimed owner");held.barred();
        held.go.countDown();held.join(t);held.wake();ok(held.flow.closed()&&!held.gate.busy()&&held.flow.copy(held.visit)==null,"actual return release and no stale report");
        Fixture fatal=new Fixture();fatal.fatal=true;ok(fatal.flow.start(fatal.visit,Profile.QUICK),"fatal");fatal.join(fatal.dispatch());fatal.flow.detach(fatal.visit);ok(fatal.flow.busy()&&!fatal.flow.closed(),"fatal not fabricated completion");fatal.barred();
        Fixture stale=new Fixture();stale.authority=false;ok(!stale.flow.start(stale.visit,Profile.QUICK),"app flags rechecked before start");stale.authority=true;ok(stale.flow.start(stale.visit,Profile.QUICK),"now allowed");stale.authority=false;stale.join(stale.dispatch());stale.wake();ok(stale.runs==0&&stale.flow.phase()==Phase.INVALID,"actual worker recheck");
        Fixture drop=new Fixture();drop.drop=true;ok(drop.flow.start(drop.visit,Profile.QUICK),"drop wake");drop.join(drop.dispatch());drop.flow.detach(drop.visit);ok(drop.flow.closed(),"actual done proof can release with lost UI wake");
        Fixture wrong=new Fixture();wrong.wrong=true;ok(wrong.flow.start(wrong.visit,Profile.QUICK),"wrong worker");wrong.join(wrong.dispatch());wrong.wake();ok(wrong.runs==0&&wrong.flow.phase()==Phase.INVALID,"dedicated worker identity only");
    }
    public static void main(String[] args)throws Exception{rawQuick=Files.readString(Path.of(args[0]));rawFull=Files.readString(Path.of(args[1]));parser();isolation();workQueue();flow();
        System.out.println("PASS "+n+" restored exact app-work/cold isolation, native fixture parser and exclusive UI flow assertions (synthetic/process race; not phone)");}
}
