// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.nio.file.Path;
import java.util.Arrays;
import java.util.concurrent.TimeUnit;
import static io.opencore.voxelpreview.FiniteScene3DInteractiveTicker.*;
import static io.opencore.voxelpreview.FiniteScene3DManualSession.Action;
import static io.opencore.voxelpreview.FiniteScene3DRoute.Kind;
import static io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest.*;
import static io.opencore.voxelpreview.Scene3DTouchInput.*;

/** Actual selected combined F256 JNI, Mesa offscreen pbuffer and generated
 * ticker/session. Fake timed callbacks and actual Rust native actions;
 * no Android MotionEvent/presentation/mobile performance claim. */
final class FiniteScene3DInteractiveHostTest {
    static int assertions;
    static void ok(boolean b,String why){assertions++;if(!b)throw new AssertionError(why+" @"+assertions);}
    static final class Play {
        final Fixture f;
        final FiniteScene3DInteractiveTickerTest.Schedule schedule=new FiniteScene3DInteractiveTickerTest.Schedule();
        final FiniteScene3DInteractiveTicker<TestSurface> ticker;
        final Scene3DTouchInput touch;int reports;
        Play(Fixture f){this.f=f;ticker=new FiniteScene3DInteractiveTicker<>(f.session,f.v,schedule,schedule,()->reports++);
            touch=new Scene3DTouchInput(new Scene3DTouchInput.Sink(){
                public void move(float x,float y){if(ticker.running())ticker.move(x,y);}
                public void look(float x,float y){if(ticker.running())ticker.look(x,y);}
                public void jump(){if(ticker.running())ticker.jump();}
            });
        }
        void start()throws Exception{ok(ticker.start()&&ticker.running(),"explicit Start same owner");touch.active(true);schedule.at(schedule.now);f.pump();}
        void advance(long now)throws Exception{schedule.at(now);f.pump();}
        void stop(Stop reason){ticker.stop(reason);touch.active(false);}
        Runnable holdPresent(long now)throws Exception{
            int before=swaps;schedule.at(now);
            long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(15);
            while(System.nanoTime()<end){
                Runnable r=f.main.poll(25,TimeUnit.MILLISECONDS);
                if(r!=null){if(swaps>before){ok(f.session.pending(f.v),"actual present before receipt");return r;}r.run();}
            }
            throw new AssertionError("actual PRESENT callback unavailable");
        }
        void awaitQuiet()throws Exception{f.pump();ok(!ticker.busy()&&!ticker.running(),"quiescent stop");}
    }
    static void play(Path root,StreamingEntryGate gate)throws Exception{
        try(Fixture f=new Fixture(root,gate)){
            f.open(true);byte[] initial=f.bytes();f.attach();f.aim();
            Play p=new Play(f);ok(!p.touch.down(FORWARD,1)&&!p.touch.jump(),"no inactive touch");
            p.start();int a0=crafts,e0=places+removes;
            ok(p.ticker.stats().accepted==1&&p.ticker.stats().maxInFlight==1&&!f.session.canEdit(f.v),"actual initial submit, not stock authority during Start");
            ok(!f.session.command(f.v,Action.craft())&&!f.session.command(f.v,Action.edit(2))&&!f.session.command(f.v,Action.simple(Kind.SAVE))&&!f.session.command(f.v,Action.simple(Kind.COMMIT)),"all stock/disk/commit fenced");
            p.stop(Stop.USER);ok(f.session.canEdit(f.v)&&!p.ticker.busy(),"quiescent current run accepted Stop");
            int beforeDraw=draws,beforeSwap=swaps;
            f.act(Action.craft());
            ok(crafts==a0+1&&f.state().slate()==6&&f.state().amber()==1&&f.state().live()==2&&f.state().deltaRevision()==1&&f.state().dirty()&&!f.session.canEdit(f.v)&&draws==beforeDraw&&swaps==beforeSwap&&Arrays.equals(initial,f.bytes()),"one explicit recipe no auto redraw/retry/disk");
            ok(!f.session.command(f.v,Action.craft()),"need separate refresh after stock click");
            f.frame();f.act(Action.edit(2));
            ok(places+removes==e0+1&&f.state().amber()==0&&f.state().slate()==6&&f.state().live()==3&&f.state().deltaRevision()==2&&f.state().dirty()&&Arrays.equals(initial,f.bytes()),"explicit actual placement consumes stock");
            p.start();FiniteScene3DInfo first=f.state();
            ok(p.touch.down(FORWARD,11)&&p.touch.down(LEFT,12)&&p.touch.beginLook(13,20,20)&&p.touch.drag(13,31,25,320,240)&&p.touch.jump(),"held diagonal drag and jump");
            p.advance(40_000_000L);FiniteScene3DInfo after=f.state();
            ok(!after.samePose(first)&&after.sameDurable(first)&&after.sameAttempts(first)&&after.sameDisk(first)&&p.ticker.stats().steps==1&&p.ticker.stats().looks==1&&p.ticker.stats().accepted==2,"actual movement/look/jump preserves full pair/stock/delta/history");
            ok(p.touch.up(LEFT,12)&&p.touch.endLook(13),"exact pointer release");
            p.touch.cancel(FORWARD);ok(!p.touch.engaged(),"cancel all held inputs");
            Runnable held=p.holdPresent(75_000_000L);
            int pendingCalls=calls;Runnable stale=p.schedule.pending;p.schedule.at(500_000_000L);
            ok(calls==pendingCalls&&p.ticker.stats().missedSlots>0,"held real accepted PRESENT cannot queue next chain");
            long accepted=p.ticker.stats().accepted;p.stop(Stop.USER);held.run();p.awaitQuiet();
            ok(p.ticker.stats().accepted==accepted&&!f.session.canEdit(f.v)&&f.state().sameDurable(after)&&crafts==a0+1&&places+removes==e0+1,"late accepted native submission is not current stock permission");
            stale.run();ok(calls==pendingCalls&&!p.touch.down(FORWARD,14)&&!p.touch.jump(),"stale timer/touch no work");
            f.frame();ok(f.session.canEdit(f.v),"new explicit draw/present only");
            f.drain();f.parkResume();
            ok(!p.ticker.start(),"old visit ticker cannot resume/claim new owner");
            ok(f.state().dirty()&&Arrays.equals(initial,f.bytes()),"same parked pair retained unsaved");
            f.act(Action.simple(Kind.SAVE));byte[] saved=f.bytes();
            ok(f.state().saved()==3&&f.state().savedDelta()==2&&!f.state().dirty()&&!Arrays.equals(initial,saved),"only explicit paired save");
            f.act(Action.simple(Kind.CLOSE));f.open(false);
            ok(f.state().slate()==6&&f.state().amber()==0&&f.state().live()==3&&f.state().deltaRevision()==2&&Arrays.equals(saved,f.bytes()),"explicit reopen exact no refill");
            f.act(Action.simple(Kind.CLOSE));f.finish();
        }
    }
    static void lifecycle(Path root,StreamingEntryGate gate)throws Exception{
        try(Fixture f=new Fixture(root,gate)){
            f.open(true);byte[] initial=f.bytes();f.attach();Play p=new Play(f);p.start();
            int beforeDraw=draws,beforeSwap=swaps;ok(p.touch.down(FORWARD,22),"held direction");
            p.schedule.at(40_000_000L);Runnable held=f.main.poll(15,TimeUnit.SECONDS);
            ok(held!=null&&f.session.pending(f.v),"actual control result held");
            Runnable old=p.schedule.pending;p.stop(Stop.LIFECYCLE);f.session.foreground(f.v,false);
            ok(f.loop.revokeAndDrain(f.lease).clean(),"strict actual owner drain on pause");
            f.session.onRetired(f.lease,f.loop.drainProof(f.lease));held.run();f.pump();int n=calls;old.run();
            ok(draws==beforeDraw&&swaps==beforeSwap&&calls==n&&!p.ticker.running()&&!p.ticker.busy()&&!p.touch.engaged()&&!f.session.hasPort(f.v)&&f.session.hasCpu(f.v),"stale control no further render, old CPU retained");
            f.session.foreground(f.v,true);ok(!p.ticker.start()&&!f.session.canEdit(f.v)&&Arrays.equals(initial,f.bytes()),"no auto owner/stock/save on resume");
            f.act(Action.simple(Kind.CLOSE));f.finish();
        }
    }
    static void lateDraw(Path root,StreamingEntryGate gate,boolean lifecycle)throws Exception{
        try(Fixture f=new Fixture(root,gate)){
            f.open(true);byte[] original=f.bytes();f.attach();
            Play p=new Play(f);int d=draws,sw=swaps;
            ok(p.ticker.start(),"explicit start before held private DRAW");p.schedule.at(0);
            Runnable held=f.main.poll(15,TimeUnit.SECONDS);
            ok(held!=null&&draws==d+1&&swaps==sw&&f.session.pending(f.v),"actual private draw rendered but receipt held");
            if(lifecycle){
                p.stop(Stop.LIFECYCLE);f.session.foreground(f.v,false);
                ok(f.loop.revokeAndDrain(f.lease).clean(),"actual strict drain after held private draw");
                f.session.onRetired(f.lease,f.loop.drainProof(f.lease));held.run();f.pump();
                f.session.foreground(f.v,true);
                ok(!p.ticker.running()&&!f.session.canEdit(f.v)&&!f.session.command(f.v,Action.simple(Kind.PRESENT))&&swaps==sw&&!f.session.hasPort(f.v)&&Arrays.equals(original,f.bytes()),"lost generation cannot submit late private texture");
            }else{
                p.stop(Stop.USER);held.run();p.awaitQuiet();
                ok(!f.session.drawReady(f.v)&&!f.session.can(f.v,Kind.PRESENT)&&!f.session.command(f.v,Action.simple(Kind.PRESENT))&&swaps==sw&&!f.session.canEdit(f.v),"late interactive draw refused manual PRESENT");
                f.frame();ok(f.session.canEdit(f.v)&&draws==d+2&&swaps==sw+1,"new explicit manual draw and swap establishes authority");
                f.drain();
            }
            f.act(Action.simple(Kind.CLOSE));f.finish();
        }
    }
    static void forgedStop(Path root,StreamingEntryGate gate)throws Exception{
        try(Fixture f=new Fixture(root,gate)){
            f.open(true);byte[] initial=f.bytes();f.attach();f.frame();
            var s=f.session;var v=f.v;
            var prior=s.beginInteractive(v);ok(prior!=null,"fresh actual token from prior manual accepted state");
            s.endInteractive(prior,true);ok(!s.canEdit(v)&&!s.command(v,Action.craft()),"forged pre-run Stop cannot authorize actual stock");
            var current=s.beginInteractive(v);ok(current!=null,"new actual run identity");
            s.endInteractive(prior,true);ok(s.interactiveCurrent(current),"stale token can't release newer run");
            ok(s.interactiveCommand(current,Action.simple(Kind.DRAW),r->ok(r!=null,"actual private DRAW receipt")),"direct authorized DRAW");f.pump();
            s.endInteractive(current,true);ok(!s.canEdit(v)&&!s.command(v,Action.simple(Kind.PRESENT)),"actual DRAW without accepted swap never sufficient");
            var accepted=s.beginInteractive(v);ok(accepted!=null,"new explicit actual run");
            ok(s.interactiveCommand(accepted,Action.simple(Kind.DRAW),r->ok(r!=null,"actual token DRAW")),"explicit token DRAW");f.pump();
            ok(s.interactiveCommand(accepted,Action.simple(Kind.PRESENT),r->ok(r!=null&&r.status==0,"actual token PRESENT")),"explicit token PRESENT");f.pump();
            s.endInteractive(current,true);ok(s.interactiveCurrent(accepted)&&!s.canEdit(v),"stale token cannot release accepted actual run");
            s.endInteractive(accepted,true);ok(s.canEdit(v),"actual current consumed accepted snapshot identity now grants manual stock");
            var reset=s.beginInteractive(v);ok(reset!=null,"new token after accepted run");s.endInteractive(reset,true);
            ok(!s.canEdit(v),"new token cannot borrow last actual run receipt");
            var late=s.beginInteractive(v);ok(late!=null,"late native receipt direct token fixture");
            ok(s.interactiveCommand(late,Action.simple(Kind.DRAW),r->ok(r!=null,"fresh actual DRAW")),"explicit fresh DRAW");f.pump();
            ok(s.interactiveCommand(late,Action.simple(Kind.PRESENT),r->ok(r==null,"late callback not token receipt")),"explicit actual PRESENT");
            Runnable held=f.main.poll(15,TimeUnit.SECONDS);ok(held!=null&&s.pending(v),"actual EGL accepted but UI callback held");
            s.endInteractive(late,true);held.run();f.pump();s.endInteractive(late,true);
            ok(!s.canEdit(v)&&!s.command(v,Action.craft())&&Arrays.equals(initial,f.bytes())&&f.state().slate()==8&&f.state().amber()==0,"forged late/stale boolean cannot grant or mutate");
            f.frame();ok(s.canEdit(v),"new explicit manual frame allowed");
            f.drain();f.act(Action.simple(Kind.CLOSE));f.finish();
        }
    }
    static void profile(Path root,StreamingEntryGate gate)throws Exception{
        try(Fixture f=new Fixture(root,gate)){
            f.open(true);byte[] initial=f.bytes();f.attach();Play p=new Play(f);p.start();
            com.sun.management.OperatingSystemMXBean os=(com.sun.management.OperatingSystemMXBean)java.lang.management.ManagementFactory.getOperatingSystemMXBean();
            long cpu=os.getProcessCpuTime(),wall=System.nanoTime();int nativeBefore=calls;
            // Simulated deadline progression, not physical real-time rate. No
            // touch or stock changes. One frame and one physics step per
            // chain, actual Mesa pbuffer acceptance.
            int ticks=120;
            for(int i=1;i<=ticks;i++)p.advance(Math.max(i*34_000_000L,p.schedule.deadline));
            long wallNs=System.nanoTime()-wall,cpuNs=os.getProcessCpuTime()-cpu;int runCalls=calls-nativeBefore;
            Stats s=p.ticker.stats();ok(s.steps==ticks&&s.accepted==ticks+1&&s.completed==ticks+1&&s.maxInFlight==1&&s.droppedSteps<=5&&Arrays.equals(initial,f.bytes())&&f.state().slate()==8&&f.state().amber()==0,"actual 120 bounded fixed chains, unchanged stock/save");
            p.stop(Stop.USER);f.drain();f.act(Action.simple(Kind.CLOSE));f.finish();
            System.out.println("HOST-ONLY simulated "+ticks+" steps / "+runCalls+" JNI calls in measured run, measured run wall_ns="+wallNs+" process_cpu_ns="+cpuNs+", accepted="+s.accepted+", dropped="+s.droppedSteps+"; no physical cadence/FPS/power claim");
        }
    }
    public static void main(String[] args)throws Exception{
        Path p=Path.of(args[0]);StreamingEntryGate gate=new StreamingEntryGate();
        play(dir(p,"play"),gate);lifecycle(dir(p,"lifecycle"),gate);lateDraw(dir(p,"late-draw-user"),gate,false);lateDraw(dir(p,"late-draw-pause"),gate,true);forgedStop(dir(p,"forged-stop"),gate);profile(dir(p,"profile"),gate);
        ok(!gate.busy(),"exact final gate released");
        System.out.println("PASS "+assertions+" actual finite interactive/pointer/Stop/paired save assertions; "+calls+" native calls, "+creates+"/"+destroys+" EGL lifetimes, "+draws+" draws, "+swaps+" accepted pbuffer swaps, "+crafts+" deliberate crafts, "+places+" placements; no Android runtime");
    }
}
