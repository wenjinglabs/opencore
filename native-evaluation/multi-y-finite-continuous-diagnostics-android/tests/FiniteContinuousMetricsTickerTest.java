// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.nio.file.*;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.FiniteScene3DInteractiveTicker.*;
import static io.opencore.voxelpreview.FiniteScene3DInteractiveTickerTest.*;
import static io.opencore.voxelpreview.FiniteScene3DManualSession.Action;
import static io.opencore.voxelpreview.FiniteScene3DRoute.Kind;

final class FiniteContinuousMetricsTickerTest {
    static int checks;
    static void ok(boolean x,String why){checks++;if(!x)throw new AssertionError(why+" @"+checks);}
    static String report(Fixture f){ok(f.ticker.measurementReport()!=null,"terminal measured report");return f.ticker.measurementReport().json();}
    static void bad(Fixture f,String reason,Path path)throws Exception{
        String r=report(f);ok(r.contains("\"status\":\"invalid\"")&&r.contains("\"reason\":\""+reason+"\"")&&!r.contains("samples"),"strict invalid "+reason);Files.writeString(path,r);
    }
    static Runnable awaitPresent(Fixture f,int swaps)throws Exception{
        long until=System.nanoTime()+TimeUnit.SECONDS.toNanos(10);
        while(System.nanoTime()<until){Runnable r=f.queue.poll(25,TimeUnit.MILLISECONDS);if(r!=null){if(f.api.swaps>swaps)return r;r.run();}}
        throw new AssertionError("missing actual synthetic PRESENT");
    }
    public static void main(String[] args)throws Exception{
        Path out=Path.of(args[0]);
        try(Fixture f=new Fixture()){
            ok(!f.ticker.startMeasured("0.26.0")&&f.ticker.measurementReport()==null,"no owner cannot measure");
            f.open();f.act(Action.simple(Kind.ACQUIRE));f.act(Action.simple(Kind.DRAW));f.act(Action.simple(Kind.PRESENT));
            ok(!f.ticker.startMeasured("0.25.0")&&!f.ticker.startMeasured("0.27.0")&&f.manual.canEdit(f.v),"version refusal preserves prior authority");
            ok(f.ticker.start()&&!f.ticker.measurementRunning(),"normal Start no measurement");f.sched.at(0);f.pump();f.ticker.stop(Stop.USER);ok(f.ticker.measurementReport()==null,"no ordinary report");
            ok(f.ticker.startMeasured("0.26.0"),"explicit measured Start");int swaps=f.api.swaps;f.sched.at(0);Runnable held=awaitPresent(f,swaps);
            // DRAW dispatch at zero, actual native PRESENT receipt delivered at 17ms.
            f.sched.now=17_000_000L;held.run();f.pump();ok(f.ticker.measurementReport()==null,"no report during active");
            swaps=f.api.swaps;f.sched.at(100_000_000L); // deadline overload only one step
            held=awaitPresent(f,swaps);f.sched.now=129_000_000L;held.run();f.pump();
            Runnable stale=f.sched.pending;
            f.ticker.stop(Stop.USER);String r=report(f);
            ok(r.contains("\"status\":\"ok\"")&&r.contains("\"samples\":2")&&r.contains("\"p50_ns\":17000000")&&r.contains("\"p95_ns\":29000000")&&r.contains("\"sum_ns\":46000000")&&f.manual.canEdit(f.v),"exact end-to-end fake measured samples + current stock receipt");
            ok(f.ticker.stats().accepted==2&&f.ticker.stats().steps==1&&f.ticker.stats().missedSlots>=1&&f.ticker.stats().droppedSteps==2,"drop accounting");
            int n=f.api.calls;stale.run();ok(f.api.calls==n&&report(f).equals(r),"stale timer cannot alter report");Files.writeString(out.resolve("fake-valid.json"),r);
            ok(f.ticker.startMeasured("0.26.0"),"new measured token replaces");f.ticker.stop(Stop.USER);bad(f,"no_frame",out.resolve("fake-no-frame.json"));
            ok(!f.manual.canEdit(f.v),"zero frame cannot borrow old edit");f.clean();
        }
        for(boolean lifecycle:new boolean[]{false,true})try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));ok(f.ticker.startMeasured("0.26.0"),"held run");
            int s=f.api.swaps;f.sched.at(0);Runnable held=awaitPresent(f,s);
            f.ticker.stop(lifecycle?Stop.LIFECYCLE:Stop.USER);
            if(lifecycle){f.manual.foreground(f.v,false);f.manual.onRevoking(f.lease);var retired=f.loop.revokeAndDrain(f.lease);f.manual.onRetired(f.lease,retired);ok(retired.clean(),"actual strict fake owner drain before held delivery");}
            held.run();f.pump();bad(f,lifecycle?"lifecycle":"in_flight",out.resolve("fake-held-"+lifecycle+".json"));ok(!f.manual.canEdit(f.v),"held accepted callback never grants fresh report/edit");
            if(lifecycle){f.manual.foreground(f.v,true);f.act(Action.simple(Kind.CLOSE));f.manual.foreground(f.v,false);ok(f.manual.detach(f.v)&&f.handoff.detach(f.entry,f.manual),"retired close");}else f.clean();
        }
        try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));ok(f.ticker.startMeasured("0.26.0"),"cap test");
            f.sched.at(0);f.pump();f.sched.at(FiniteContinuousMetrics.LIMIT_NS+1);f.pump();
            ok(f.ticker.running()&&f.ticker.measurementInvalid()&&f.ticker.stats().accepted==2,"cap invalidates metrics only, no implicit stop");
            f.ticker.stop(Stop.USER);bad(f,"time_cap",out.resolve("fake-cap.json"));ok(f.manual.canEdit(f.v),"expiry no edit authority mutation");f.clean();
        }
        try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));ok(f.ticker.startMeasured("0.26.0"),"stale focus receipt");
            int swaps=f.api.swaps;f.sched.at(0);Runnable held=awaitPresent(f,swaps);
            f.sched.now=1000;held.run();f.pump();ok(f.ticker.stats().accepted==1,"prior real accepted in same run");
            f.manual.foreground(f.v,false); // direct session revocation before ticker Stop
            f.ticker.stop(Stop.USER);bad(f,"authority",out.resolve("fake-stale-authority.json"));
            f.drain();f.manual.foreground(f.v,true);f.act(Action.simple(Kind.CLOSE));f.manual.foreground(f.v,false);
            ok(f.manual.detach(f.v)&&f.handoff.detach(f.entry,f.manual),"strict retired close");
        }
        try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));f.api.loseInfo=Kind.DRAW;ok(f.ticker.startMeasured("0.26.0"),"lost report path");
            f.sched.at(0);f.pump();ok(!f.ticker.running(),"lost result stops ticker");bad(f,"refused",out.resolve("fake-lost.json"));f.clean();
        }
        try(Fixture f=new Fixture()){
            f.open();ok(f.ticker.startMeasured("0.26.0"),"clock");f.sched.badClock=true;Runnable r=f.sched.pending;f.sched.pending=null;r.run();
            bad(f,"clock",out.resolve("fake-clock.json"));f.clean();
        }
        System.out.println("PASS "+checks+" measured finite ticker consent/cap/drop/late/lifecycle actual route-model assertions");
    }
}
