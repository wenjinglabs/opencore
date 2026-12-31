// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import io.opencore.coldownerbench.NativeColdOwner;
import java.nio.file.*;
import java.util.Locale;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;
import static io.opencore.voxelpreview.ColdOwnerBenchmarkFlow.*;

final class ColdOwnerActualFlowHostTest {
    static int n;static void ok(boolean b,String why){n++;if(!b)throw new AssertionError(why+" @"+n);}
    public static void main(String[] args)throws Exception{
        var gate=new StreamingEntryGate();var iso=new ColdOwnerIsolation(gate);var entry=iso.offer(false);ok(entry!=null&&iso.claim(false)==entry,"exact entry");
        BlockingQueue<Runnable> ui=new LinkedBlockingQueue<>();CountDownLatch held=new CountDownLatch(1),go=new CountDownLatch(1);AtomicInteger runs=new AtomicInteger();
        ColdOwnerBenchmarkFlow f=new ColdOwnerBenchmarkFlow(iso,entry,ColdOwnerBenchmarkWorker.INSTANCE,p->{
            int k=runs.incrementAndGet();String raw=NativeColdOwner.runExplicit(p==Profile.QUICK?NativeColdOwner.Profile.QUICK:NativeColdOwner.Profile.FULL);
            if(k==3){held.countDown();try{if(!go.await(15,TimeUnit.SECONDS))throw new AssertionError();}catch(InterruptedException e){throw new AssertionError(e);}}
            return ColdOwnerFlowTest.envelope(raw);
        },ColdOwnerReportCheck::host,ui::offer,iso::workIdle);
        Visit visit=f.attach(()->{});f.foreground(visit,true);
        for(Profile p:Profile.values()){
            ok(f.start(visit,p)&&f.busy()&&!f.start(visit,p),"one actual explicit run");
            for(StreamingEntryGate.Mode m:StreamingEntryGate.Mode.values())ok(gate.offer(m)==null,"other actual mode excluded");
            ok(iso.beginWork()==null,"app work excluded");
            Runnable done=ui.poll(90,TimeUnit.SECONDS);ok(done!=null,"native returned");done.run();
            ok(!f.busy()&&f.report(visit)!=null&&f.copy(visit)==null,"exact validated result hidden");
            String raw=f.reveal(visit);ok(raw!=null&&f.copy(visit)==raw,"deliberate preview/copy");
            Files.writeString(Path.of(args[0],p.name().toLowerCase(Locale.ROOT)+".json"),raw);
        }
        ok(f.start(visit,Profile.QUICK)&&held.await(60,TimeUnit.SECONDS),"third actual result held before worker return");
        f.foreground(visit,false);f.detach(visit);ok(f.busy()&&!f.closed()&&gate.busy(),"claimed exclusion persists after detach");
        for(StreamingEntryGate.Mode m:StreamingEntryGate.Mode.values())ok(gate.offer(m)==null,"no parked takeover");
        ok(iso.beginWork()==null,"no app worker while held");go.countDown();Runnable done=ui.poll(20,TimeUnit.SECONDS);ok(done!=null,"actual worker return");done.run();
        ok(f.closed()&&!gate.busy()&&f.copy(visit)==null&&runs.get()==3,"exact release only, stale result never copied");
        System.out.println("PASS "+n+" restored actual frozen-source host JNI cold UI flow checks, 3 explicit runs; no phone data");
    }
}
