// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.nio.file.Path;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.concurrent.TimeUnit;
import static io.opencore.voxelpreview.FiniteScene3DInteractiveTicker.*;
import static io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest.*;
import static io.opencore.voxelpreview.FiniteScene3DManualSession.Action;
import static io.opencore.voxelpreview.FiniteScene3DRoute.Kind;

/** Actual chosen F256 JNI/owner pbuffer and main-side monotonic clock.
 * No Android physical device/FPS. Private synthetic world only. */
final class FiniteContinuousMetricsHostTest {
    static int assertions;
    static void ok(boolean x,String why){assertions++;if(!x)throw new AssertionError(why+" @"+assertions);}
    static final class Real implements Clock,Scheduler {
        Runnable next;long deadline;
        public long now(){return System.nanoTime();}
        public boolean post(Runnable r,long ms){if(next!=null||ms<0)throw new AssertionError("one timer");next=r;deadline=now()+ms*1_000_000;return true;}
        public void remove(Runnable r){if(next==r)next=null;}
        void fire()throws Exception{ok(next!=null,"scheduled");long remaining;while((remaining=deadline-now())>0)TimeUnit.NANOSECONDS.sleep(remaining);Runnable r=next;next=null;r.run();}
    }
    public static void main(String[] args)throws Exception{
        Path root=Path.of(args[0]),reports=Path.of(args[1]);StreamingEntryGate gate=new StreamingEntryGate();
        try(Fixture f=new Fixture(dir(root,"real"),gate)){
            f.open(true);byte[] old=f.bytes();f.attach();f.aim();
            Real clock=new Real();var t=new FiniteScene3DInteractiveTicker<>(f.session,f.v,clock,clock,()->{});
            ok(t.startMeasured("0.26.0")&&t.measurementRunning(),"explicit measured same owner");
            int d=draws,s=swaps,c=calls;
            // Demonstrate complete real JNI chains and a held busy period, not a throughput claim.
            clock.fire();f.pump();ok(t.stats().accepted==1,"actual first accepted");
            ok(t.move(.4f,.6f)&&t.look(.1f,.1f)&&t.jump(),"explicit input bounded");
            for(int i=0;i<8;i++){clock.fire();f.pump();}
            t.move(0,0);
            Stats n=t.stats();
            ok(n.accepted==9&&n.completed==9&&n.draws==9&&draws==d+9&&swaps==s+9&&calls>c&&Arrays.equals(old,f.bytes()),"actual complete accepted draws and unchanged disk");
            t.stop(Stop.USER);var report=t.measurementReport();
            ok(report!=null&&report.json().contains("\"status\":\"ok\"")&&report.json().contains("\"samples\":9")&&f.session.canEdit(f.v),"real measured report current exact receipt");
            ok(FiniteContinuousMetricsTest.number(report.json(),"sum_ns")>0&&FiniteContinuousMetricsTest.number(report.json(),"max_ns")>0,"real positive wall samples");
            Files.writeString(reports.resolve("host-valid.json"),report.json());
            // New run, actual native PRESENT returned, its main callback held.
            ok(t.startMeasured("0.26.0"),"new measured run");int before=swaps;clock.fire();
            Runnable held=null;long until=System.nanoTime()+TimeUnit.SECONDS.toNanos(15);
            while(System.nanoTime()<until){Runnable r=f.main.poll(25,TimeUnit.MILLISECONDS);if(r!=null){if(swaps>before){held=r;break;}r.run();}}
            ok(held!=null&&f.session.pending(f.v),"actual present in-flight main authority");
            t.stop(Stop.USER);String bad=t.measurementReport().json();ok(bad.contains("\"reason\":\"in_flight\"")&&!bad.contains("samples"),"invalid held actual no partial");
            held.run();f.pump();ok(!f.session.canEdit(f.v)&&t.measurementReport().json().equals(bad)&&Arrays.equals(old,f.bytes()),"late actual callback immutable/report/edit denied");Files.writeString(reports.resolve("host-held-invalid.json"),bad);
            f.frame();ok(f.session.canEdit(f.v),"fresh manual frame still works");f.act(Action.craft());ok(f.state().slate()==6&&f.state().amber()==1&&f.state().dirty()&&Arrays.equals(old,f.bytes()),"deliberate craft unaffected no autosave");
            f.drain();f.act(Action.simple(Kind.SAVE));f.act(Action.simple(Kind.CLOSE));f.finish();
        }
        ok(!gate.busy(),"actual exact clean slot");
        System.out.println("PASS "+assertions+" actual measured route assertions; "+calls+" JNI calls, "+creates+"/"+destroys+" EGL lifetimes, "+draws+" draws, "+swaps+" accepted pbuffer swaps; actual measured wall samples only, no phone claims");
    }
}
