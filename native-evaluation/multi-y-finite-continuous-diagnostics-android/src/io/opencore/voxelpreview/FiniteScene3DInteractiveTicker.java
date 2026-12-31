// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.FiniteScene3DRoute.Kind;
import static io.opencore.voxelpreview.FiniteScene3DManualSession.Action;

/** Original editable multi-Y, explicit owner-bound Start and Stop.
 * One timer ticket, one typed command in flight, one 30 Hz step per chain.
 * No auto craft/edit/save/commit/shift/teleport, native owner, or renderer. */
final class FiniteScene3DInteractiveTicker<S> {
    static final long STEP_NS=33_333_333L;
    static final float STEP_SECONDS=1f/30f;
    enum Stop {USER,LIFECYCLE,AUTHORITY,REFUSED,CLOCK,FAULT}
    interface Clock {long now();}
    interface Scheduler {boolean post(Runnable r,long delayMillis);void remove(Runnable r);}
    interface Listener {void changed();}
    static final class Stats {
        final long chains,completed,accepted,draws,steps,looks,acquires,missedSlots,droppedSteps,coalescedJump,clampedLook,rejectedInput,failed;
        final int maxInFlight;final Stop stopped;
        private Stats(FiniteScene3DInteractiveTicker<?>.Run r){chains=r.chains;completed=r.completed;accepted=r.accepted;draws=r.draws;steps=r.steps;looks=r.looks;acquires=r.acquires;missedSlots=r.missed;droppedSteps=r.dropped;coalescedJump=r.coalesced;clampedLook=r.clamped;rejectedInput=r.rejected;failed=r.failed;maxInFlight=r.maxInFlight;stopped=r.stopped;}
    }
    private final Thread ui=Thread.currentThread();
    private final FiniteScene3DManualSession<S> manual;
    private final FiniteScene3DManualSession.Visit visit;
    private final Clock clock;private final Scheduler scheduler;private final Listener listener;
    private Run active,last;
    private final class Run {
        final FiniteScene3DManualSession.Interactive token;
        final FiniteContinuousMetrics metrics;
        FiniteScene3DInfo committed;
        long lastClock,nextPace,nextStep,lastPublish;
        float strafe,forward,lookX,lookY;boolean jump,first=true,submitting,inflight;
        Chain chain;Object operation;Tick ticket;
        volatile boolean wrongThread;
        long chains,completed,accepted,draws,steps,looks,acquires,missed,dropped,coalesced,clamped,rejected,failed;
        int maxInFlight;Stop stopped;
        Run(FiniteScene3DManualSession.Interactive t,FiniteScene3DInfo s,long now,FiniteContinuousMetrics metrics){token=t;committed=s;this.metrics=metrics;lastClock=nextPace=lastPublish=now;nextStep=now+STEP_NS;}
    }
    private final class Tick {
        final Run run;final Runnable callback;boolean posting=true;
        Tick(Run r){run=r;callback=()->tick(this);}
    }
    private static final class Chain {
        final float lx,ly,s,f;final boolean step,jump;
        boolean acquireDone,lookDone,stepDone,drawDone,presentDone;
        Chain(float x,float y,float s,float f,boolean step,boolean jump){lx=x;ly=y;this.s=s;this.f=f;this.step=step;this.jump=jump;}
    }
    FiniteScene3DInteractiveTicker(FiniteScene3DManualSession<S> manual,FiniteScene3DManualSession.Visit visit,Clock clock,Scheduler scheduler,Listener listener){
        if(manual==null||visit==null||clock==null||scheduler==null||listener==null)throw new IllegalArgumentException();
        this.manual=manual;this.visit=visit;this.clock=clock;this.scheduler=scheduler;this.listener=listener;
    }
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("main thread");}
    private static long add(long a,long b){return a>Long.MAX_VALUE-b?Long.MAX_VALUE:a+b;}
    private static long inc(long a){return add(a,1);}
    private static long advancePeriods(long base,long n){return base<0||n<0||n>(Long.MAX_VALUE-base)/STEP_NS?-1:base+n*STEP_NS;}
    private long readClock(){try{return clock.now();}catch(RuntimeException failure){return -1;}}
    private static boolean axis(float x){return Float.isFinite(x)&&Math.abs(x)<=1;}
    private static boolean usable(FiniteScene3DInfo s){return s!=null&&s.generation()>0&&s.fault()==0&&!s.pending()&&s.blocked()==0;}
    boolean running(){ui();Run r=active;if(r!=null){if(r.wrongThread)end(r,Stop.FAULT,true);else if(!manual.interactiveCurrent(r.token))end(r,Stop.AUTHORITY,true);}return active!=null;}
    boolean busy(){ui();return last!=null&&(last.inflight||last.chain!=null)||manual.pending(visit);}
    Stats stats(){ui();return last==null?null:new Stats(last);}
    boolean start(){return start(null);}
    boolean startMeasured(String actualVersion){
        ui();return FiniteContinuousMetrics.supported(actualVersion)&&start(actualVersion);
    }
    FiniteContinuousMetrics.Report measurementReport(){ui();return last==null||last.metrics==null?null:last.metrics.report();}
    boolean measurementRunning(){ui();return active!=null&&active.metrics!=null;}
    boolean measurementInvalid(){ui();return active!=null&&active.metrics!=null&&active.metrics.invalid()!=null;}
    private boolean start(String measuredVersion){
        ui();if(active!=null||busy())return false;
        long now=readClock();if(now<0||now>Long.MAX_VALUE-STEP_NS)return false;
        FiniteScene3DInfo measuredBase=measuredVersion==null?null:manual.snapshot(visit);
        if(measuredVersion!=null&&(!usable(measuredBase)||!FiniteContinuousMetrics.dimensions(measuredBase.profile(),measuredBase.width(),measuredBase.height())))return false;
        // Allocate the optional fixed observer before taking the exact
        // interactive token. Normal Start never allocates it.
        FiniteContinuousMetrics metrics=measuredVersion==null?null:new FiniteContinuousMetrics(measuredVersion,measuredBase.profile(),measuredBase.width(),measuredBase.height(),now);
        FiniteScene3DManualSession.Interactive token=manual.beginInteractive(visit);if(token==null)return false;
        FiniteScene3DInfo s=manual.interactiveSnapshot(token);
        if(!usable(s)||metrics!=null&&!s.exact(measuredBase)){manual.endInteractive(token,false);return false;}
        Run r=new Run(token,s,now,metrics);active=last=r;
        boolean ok=schedule(r,now);if(ok)listener.changed();return ok&&active==r;
    }
    boolean move(float s,float f){ui();if(!running()||!axis(s)||!axis(f)){if(last!=null)last.rejected=inc(last.rejected);return false;}active.strafe=s;active.forward=f;return true;}
    boolean look(float x,float y){
        ui();if(!running()||!Float.isFinite(x)||!Float.isFinite(y)||Math.abs(x)>.5f||Math.abs(y)>.5f){if(last!=null)last.rejected=inc(last.rejected);return false;}
        Run r=active;float nx=r.lookX+x,ny=r.lookY+y;if(Math.abs(nx)>.5f||Math.abs(ny)>.5f)r.clamped=inc(r.clamped);
        r.lookX=Math.max(-.5f,Math.min(.5f,nx));r.lookY=Math.max(-.5f,Math.min(.5f,ny));return true;
    }
    boolean jump(){ui();if(!running()){if(last!=null)last.rejected=inc(last.rejected);return false;}Run r=active;if(r.jump)r.coalesced=inc(r.coalesced);r.jump=true;return true;}
    void stop(Stop reason){ui();Run r=active;if(r!=null)end(r,reason==null?Stop.USER:reason,false);}
    private void end(Run r,Stop reason,boolean fault){
        if(active!=r)return;
        boolean quiescent=!r.inflight&&r.chain==null;active=null;r.stopped=reason;
        if(fault)r.failed=inc(r.failed);Tick t=r.ticket;r.ticket=null;
        r.chain=null;r.strafe=r.forward=r.lookX=r.lookY=0;r.jump=false;
        if(t!=null)try{scheduler.remove(t.callback);}catch(RuntimeException ignored){} // exact ticket now stale
        boolean measuredCurrent=r.metrics!=null&&reason==Stop.USER&&!fault&&quiescent&&r.accepted>0&&
            manual.interactiveSnapshot(r.token)==r.committed;
        manual.endInteractive(r.token,reason==Stop.USER&&!fault&&quiescent&&r.accepted>0);
        if(r.metrics!=null){
            FiniteContinuousMetrics.Invalid why=null;
            if(reason!=Stop.USER)why=FiniteContinuousMetrics.Invalid.valueOf(reason.name());
            else if(fault)why=FiniteContinuousMetrics.Invalid.FAULT;
            else if(!quiescent)why=FiniteContinuousMetrics.Invalid.IN_FLIGHT;
            else if(r.accepted==0)why=FiniteContinuousMetrics.Invalid.NO_FRAME;
            else if(!measuredCurrent||!manual.canEdit(visit))why=FiniteContinuousMetrics.Invalid.AUTHORITY;
            r.metrics.finish(readClock(),why,r.chains,r.completed,r.accepted,r.draws,r.steps,r.looks,r.acquires,r.missed,r.dropped);
        }
        listener.changed();
    }
    private boolean schedule(Run r,long now){
        if(active!=r||r.ticket!=null)return false;
        if(r.wrongThread){end(r,Stop.FAULT,true);return false;}
        if(now<0||now<r.lastClock||r.nextPace<0){end(r,Stop.CLOCK,true);return false;}r.lastClock=now;
        long n=Math.max(0,r.nextPace-now),ms=n/1_000_000L+(n%1_000_000L==0?0:1);
        // Each deadline gets a new exact ticket: a stale duplicate can
        // never masquerade as the next queued timer.
        Tick t=new Tick(r);r.ticket=t;boolean ok;
        try{ok=scheduler.post(t.callback,ms);}catch(RuntimeException failure){ok=false;}finally{t.posting=false;}
        if((!ok||r.wrongThread)&&active==r){end(r,Stop.FAULT,true);return false;}
        return active==r;
    }
    private void tick(Tick t){
        Run r=t.run;
        if(Thread.currentThread()!=ui){r.wrongThread=true;return;}
        if(active!=r||r.ticket!=t)return;
        if(t.posting){end(r,Stop.FAULT,true);return;}r.ticket=null;
        if(r.wrongThread){end(r,Stop.FAULT,true);return;}
        if(!manual.interactiveCurrent(r.token)){end(r,Stop.AUTHORITY,true);return;}
        long now=readClock();if(now<0||now<r.lastClock){end(r,Stop.CLOCK,true);return;}r.lastClock=now;
        if(r.metrics!=null)r.metrics.observe(now);
        if(now>=r.nextPace){
            long slots=1+(now-r.nextPace)/STEP_NS;
            r.nextPace=advancePeriods(r.nextPace,slots);
            if(r.nextPace<0){end(r,Stop.CLOCK,true);return;}
            if(r.inflight||r.chain!=null)r.missed=add(r.missed,slots);
            else{
                r.missed=add(r.missed,slots-1);
                FiniteScene3DInfo current=manual.interactiveSnapshot(r.token);
                if(!usable(current)||!current.exact(r.committed)){end(r,Stop.AUTHORITY,true);return;}
                long due=now<r.nextStep?0:1+(now-r.nextStep)/STEP_NS;
                if(due>0){r.nextStep=advancePeriods(r.nextStep,due);if(r.nextStep<0){end(r,Stop.CLOCK,true);return;}r.dropped=add(r.dropped,due-1);}
                // At most one fixed physics step, even after overload. Each
                // resulting revision is rendered/presented, no stale edit
                // receipt inferred from a visually identical pose.
                float x=r.lookX,y=r.lookY;
                if(r.first||due>0||x!=0||y!=0){
                    r.first=false;r.lookX=r.lookY=0;boolean j=due>0&&r.jump;if(j)r.jump=false;
                    r.chain=new Chain(x,y,r.strafe,r.forward,due>0,j);r.chains=inc(r.chains);advance(r,r.chain);
                }
            }
        }
        if(active==r&&now-r.lastPublish>=250_000_000L){r.lastPublish=now;listener.changed();}
        if(active==r)schedule(r,readClock());
    }
    private void advance(Run r,Chain c){
        if(active!=r||r.chain!=c||r.inflight)return;
        FiniteScene3DInfo b=manual.interactiveSnapshot(r.token);
        if(!usable(b)||!b.exact(r.committed)){end(r,Stop.AUTHORITY,true);return;}
        if(!c.acquireDone){c.acquireDone=true;if(!b.route()){dispatch(r,c,Action.simple(Kind.ACQUIRE));return;}}
        if(!c.lookDone){c.lookDone=true;if(c.lx!=0||c.ly!=0){dispatch(r,c,Action.look(c.lx,c.ly));return;}}
        if(!c.stepDone){c.stepDone=true;if(c.step){dispatch(r,c,Action.step(STEP_SECONDS,c.s,c.f,c.jump));return;}}
        if(!c.drawDone){c.drawDone=true;dispatch(r,c,Action.simple(Kind.DRAW));return;}
        if(!c.presentDone){c.presentDone=true;dispatch(r,c,Action.simple(Kind.PRESENT));return;}
        r.completed=inc(r.completed);r.chain=null;
    }
    private void dispatch(Run r,Chain c,Action a){
        FiniteScene3DInfo before=r.committed;Object op=r.operation=new Object();r.inflight=r.submitting=true;r.maxInFlight=1;
        if(r.metrics!=null&&r.metrics.invalid()==null&&a.kind==Kind.DRAW)r.metrics.beginDraw(readClock());
        boolean ok;
        try{ok=manual.interactiveCommand(r.token,a,result->{
            ui();if(r.operation!=op){if(active==r)end(r,Stop.FAULT,true);return;}
            r.operation=null;r.inflight=false;
            if(r.submitting){if(active==r)end(r,Stop.FAULT,true);return;}
            if(active!=r||r.chain!=c)return;
            FiniteScene3DInfo after=result==null?null:result.snapshot,current=manual.interactiveSnapshot(r.token);
            if(result==null||result.kind!=a.kind||!usable(after)||!after.exact(current)||!transition(before,after,a,result.status)){end(r,Stop.REFUSED,true);return;}
            r.committed=after;
            switch(a.kind){
                case ACQUIRE:r.acquires=inc(r.acquires);break;
                case CONTROL:if(a.x==1)r.looks=inc(r.looks);else r.steps=inc(r.steps);break;
                case DRAW:r.draws=inc(r.draws);break;
                case PRESENT:r.accepted=inc(r.accepted);if(r.metrics!=null&&r.metrics.invalid()==null)r.metrics.accepted(readClock(),r.accepted);break;
                default:throw new AssertionError();
            }
            advance(r,c);
        });}catch(RuntimeException failure){ok=false;}finally{r.submitting=false;}
        if(!ok&&active==r){r.operation=null;r.inflight=false;end(r,Stop.REFUSED,true);}
    }
    // Frozen route already validates the full F256 pair/world/inventory proof. This additional
    // narrow comparison rejects changed scope/edit/disk state and ensures
    // no accepted rendering is inferred from a CPU result.
    private static boolean transition(FiniteScene3DInfo a,FiniteScene3DInfo b,Action action,long status){
        if(!usable(a)||!usable(b)||!a.sameGeneration(b)||!a.sameWindow(b)||a.epoch()!=b.epoch()||!a.sameDurable(b)||!a.sameSelection(b)||!a.sameAttempts(b)||!a.sameDisk(b))return false;
        switch(action.kind){
            case ACQUIRE:return !a.route()&&b.route()&&status>0&&status==b.routeId()&&a.scene()==b.scene()&&a.samePose(b)&&a.completedDraws()==b.completedDraws()&&a.completedSwaps()==b.completedSwaps();
            case CONTROL:return status==0&&a.route()&&a.sameRoute(b)&&b.scene()==FiniteScene3DInfo.next(a.scene())&&a.completedDraws()==b.completedDraws()&&a.completedSwaps()==b.completedSwaps()&&!b.editMetadataEligible();
            case DRAW:return status==0&&a.route()&&a.sameRoute(b)&&a.scene()==b.scene()&&a.samePose(b)&&b.completedDraws()==FiniteScene3DInfo.next(a.completedDraws())&&b.front()==b.completedDraws()&&b.frontEligible()&&a.completedSwaps()==b.completedSwaps()&&!b.editMetadataEligible();
            case PRESENT:return status==0&&a.route()&&a.sameRoute(b)&&a.scene()==b.scene()&&a.samePose(b)&&a.completedDraws()==b.completedDraws()&&a.front()==b.front()&&b.completedSwaps()==FiniteScene3DInfo.next(a.completedSwaps())&&b.swapCurrent()&&b.frontEligible()&&b.editMetadataEligible();
            default:return false;
        }
    }
}
