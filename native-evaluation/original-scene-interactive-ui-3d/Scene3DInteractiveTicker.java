// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import static io.opencore.voxelpreview.Scene3DInteractive.*;

/** One main-thread monotonic deadline runnable around explicit coordinator.
 * Caller owns scheduler/clock (Android Handler+elapsedRealtimeNanos); no
 * Choreographer, implicit start, display timing, or owner creation. */
final class Scene3DInteractiveTicker {
    interface Clock {long now();}
    interface Scheduler {boolean post(Runnable r,long delayMillis);void remove(Runnable r);}
    interface Factory {Driver begin(Target target);}
    interface Listener {void changed();}
    private static final long REPORT_NS=250_000_000L;
    private final Clock clock;private final Scheduler scheduler;private final Factory factory;private final Listener listener;private final Thread ui;
    private Run run;private Scene3DInteractive last;private Target lastTarget;
    private final class Run {
        final Scene3DInteractive c;final Runnable callback;boolean posted,posting;long lastPublish,lastClock;
        Run(Scene3DInteractive c,long now){this.c=c;lastPublish=lastClock=now;callback=()->tick(this);}
    }
    Scene3DInteractiveTicker(Clock clock,Scheduler scheduler,Factory factory,Listener listener){
        if(clock==null||scheduler==null||factory==null||listener==null)throw new IllegalArgumentException();this.clock=clock;this.scheduler=scheduler;this.factory=factory;this.listener=listener;ui=Thread.currentThread();
    }
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("main");}
    boolean running(){ui();return run!=null&&run.c.running();}
    boolean busy(){ui();return last!=null&&last.busy();}
    Target target(){ui();return lastTarget;}
    Stats stats(){ui();return last==null?null:last.stats();}
    boolean start(Target target){
        ui();if(target==null||run!=null||busy())return false;Driver d=factory.begin(target);if(d==null)return false;
        Scene3DInteractive c=new Scene3DInteractive(d,target);last=c;lastTarget=target;long now=clock.now();if(!c.start(now)){listener.changed();return false;}
        Run r=run=new Run(c,now);if(!schedule(r,now))return false;listener.changed();return run==r;
    }
    boolean move(float s,float f){ui();return running()&&run.c.move(s,f);}
    boolean look(float x,float y){ui();return running()&&run.c.look(x,y);}
    boolean jump(){ui();return running()&&run.c.jump();}
    void stop(Stop reason){ui();Run r=run;if(r!=null)end(r,reason==null?Stop.USER:reason);}
    private void end(Run r,Stop reason){
        if(run!=r)return;run=null;if(r.posted){r.posted=false;scheduler.remove(r.callback);}if(r.c.running())r.c.stop(reason);listener.changed();
    }
    private boolean schedule(Run r,long now){
        if(run!=r||!r.c.running()||r.posted)return false;
        if(now<0||now<r.lastClock){end(r,Stop.CLOCK);return false;}r.lastClock=now;
        long due=r.c.nextPace();if(due<0){end(r,Stop.CLOCK);return false;}
        long nanos=Math.max(0,due-now);long ms=nanos/1_000_000L+(nanos%1_000_000L==0?0:1); // round up, never early due to ms
        r.posted=true;r.posting=true;boolean ok;
        try{ok=scheduler.post(r.callback,ms);}catch(RuntimeException e){ok=false;}finally{r.posting=false;}
        if(!ok&&run==r){r.posted=false;end(r,Stop.FAULT);return false;}return run==r;
    }
    private void tick(Run r){
        ui();if(run!=r)return; // canceled/stale runnable cannot touch new mode
        if(r.posting||!r.posted){end(r,Stop.FAULT);return;} // scheduler must post asynchronously
        r.posted=false;long now=clock.now();if(now<r.lastClock||now<0){end(r,Stop.CLOCK);return;}r.lastClock=now;
        r.c.tick(now);if(!r.c.running()){end(r,Stop.FAULT);return;} // preserves real core reason
        if(now-r.lastPublish>=REPORT_NS){r.lastPublish=now;listener.changed();}
        if(run==r)schedule(r,clock.now());
    }
}
