package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.StreamingNativeContract.*;

/** One-use benchmark native CPU/GL route. All actual GL calls on single owning GL thread. */
final class BenchmarkSession {
    interface Clock {long now();}
    static final long SETUP_MAX_NS=15_000_000_000L;
    private final Api api;
    private final BenchmarkPlan.RuntimeTarget runtime;
    final BenchmarkRunner runner;
    private final Clock clock;private final long setupStartNs;private long setupLastNs;
    private long session;
    private Info opened;
    private boolean openAttempted,opening,createAttempted,ownerReady,glInFlight,retiredStopped,closing,closed,foreground,everForeground,warmAttempted;
    private int width,height,callbackTarget;
    private BenchmarkRunner.Scope scope;
    BenchmarkSession(Api api,BenchmarkPlan plan,BenchmarkPlan.RuntimeTarget runtime,Clock clock){
        if(api==null||plan==null||runtime==null||clock==null)throw new IllegalArgumentException();
        this.api=api;this.runtime=runtime;this.clock=clock;runner=new BenchmarkRunner(plan);
        long started;try{started=clock.now();}catch(RuntimeException unavailable){started=-1;}
        setupStartNs=setupLastNs=started;if(started<0){closing=true;runner.abortSetup(BenchmarkRunner.Failure.CLOCK);}
    }
    synchronized long session(){return session;}
    synchronized long setupDeadlineNs(){return setupStartNs<0?0:setupStartNs>Long.MAX_VALUE-SETUP_MAX_NS?Long.MAX_VALUE:setupStartNs+SETUP_MAX_NS;}
    /** Timed setup pre/post native operations; no dependency on delayed main-thread Handler. */
    private synchronized boolean setupGuard(){
        if(closing||closed||runner.state()!=BenchmarkRunner.Terminal.NEW)return false;
        long n;try{n=clock.now();}catch(RuntimeException unavailable){return failSetup(BenchmarkRunner.Failure.CLOCK);}
        if(n<0||n<setupLastNs)return failSetup(BenchmarkRunner.Failure.CLOCK);
        if(n-setupStartNs>=SETUP_MAX_NS)return failSetup(BenchmarkRunner.Failure.DEADLINE);
        setupLastNs=n;return true;
    }
    /** Main watchdog sample may predate newer worker/GL sample; exact pre/post guards still authoritative. */
    synchronized boolean setupWatchdog(long n){
        if(closing||runner.state()!=BenchmarkRunner.Terminal.NEW)return closing;
        if(n<0){failSetup(BenchmarkRunner.Failure.CLOCK);return true;}
        if(n<setupLastNs)return false;
        if(n-setupStartNs>=SETUP_MAX_NS){failSetup(BenchmarkRunner.Failure.DEADLINE);return true;}
        return false;
    }
    synchronized boolean closing(){return closing;}
    synchronized boolean isForeground(){return foreground&&!closing;}
    synchronized BenchmarkRunner.Scope scope(){return scope;}
    private Info read(long s){try{return checked(api.info(s),s);}catch(RuntimeException|LinkageError unavailable){return null;}}
    private static boolean samePose(Info a,Info b){return a!=null&&b!=null&&Double.doubleToRawLongBits(a.positionX)==Double.doubleToRawLongBits(b.positionX)&&Double.doubleToRawLongBits(a.positionY)==Double.doubleToRawLongBits(b.positionY)&&Double.doubleToRawLongBits(a.positionZ)==Double.doubleToRawLongBits(b.positionZ)&&Float.floatToRawIntBits(a.yaw)==Float.floatToRawIntBits(b.yaw)&&Float.floatToRawIntBits(a.pitch)==Float.floatToRawIntBits(b.pitch);}
    synchronized void cancel(BenchmarkRunner.Failure why){
        foreground=false;closing=true;
        if(runner.state()==BenchmarkRunner.Terminal.NEW)runner.abortSetup(why);
        else if(runner.state()==BenchmarkRunner.Terminal.RUNNING){
            if(why==BenchmarkRunner.Failure.DEADLINE)runner.watchdog(clock.now());else runner.cancel(scope);
            // Explicit cancellation may precede deadline due setup timer.
            if(runner.state()==BenchmarkRunner.Terminal.RUNNING)runner.cancel(scope);
        }
    }
    private synchronized boolean failSetup(BenchmarkRunner.Failure why){cancel(why);return false;}
    synchronized void foreground(boolean active){
        if(active&&!closing){foreground=true;everForeground=true;}
        else if(everForeground&&!closing)cancel(BenchmarkRunner.Failure.INTERRUPTED);
        else foreground=false;
    }
    int openWorker(){
        synchronized(this){if(openAttempted||closing||closed||!setupGuard())return STALE_SESSION;openAttempted=true;opening=true;}
        long s;try{s=api.open(SEED,INITIAL_X,INITIAL_Z);}catch(RuntimeException|LinkageError unavailable){s=INTERNAL;}
        Info actual=s>0?read(s):null;
        synchronized(this){
            opening=false;if(s>0)session=s;
            if(closing||closed||!setupGuard())return STALE_SESSION;
            if(s<=0){failSetup(BenchmarkRunner.Failure.NATIVE_STATUS);return s<0&&s>=Integer.MIN_VALUE?(int)s:INTERNAL;}
            if(actual==null||actual.generation!=0||actual.revision!=1||actual.frames!=0||actual.frameValid||actual.x!=INITIAL_X||actual.z!=INITIAL_Z){
                failSetup(BenchmarkRunner.Failure.START_PROOF);return s<0&&s>=Integer.MIN_VALUE?(int)s:INTERNAL;
            }
            opened=actual;return OK;
        }
    }
    /** First actual onSurfaceCreated only. Recreated surface never reopens/restarts benchmark. */
    boolean createGl(){
        final long s;final Info initial;synchronized(this){
            if(createAttempted){retiredStopped=true;return failSetup(BenchmarkRunner.Failure.INTERRUPTED);}
            if(closing||closed||session<=0||opened==null||opening||glInFlight||!setupGuard())return false;
            createAttempted=true;glInFlight=true;s=session;initial=opened;
        }
        int status;try{status=api.rendererCreate(s,1);}catch(RuntimeException|LinkageError unavailable){status=INTERNAL;}
        Info actual=status==OK?read(s):null;
        synchronized(this){
            glInFlight=false;
            if(!setupGuard())return false;
            if(status!=OK)return failSetup(BenchmarkRunner.Failure.NATIVE_STATUS);
            if(actual==null||actual.generation!=1||!actual.sameWindow(initial)||!samePose(initial,actual)||actual.frames!=0||actual.frameValid){return failSetup(BenchmarkRunner.Failure.START_PROOF);}
            ownerReady=true;return !closing;
        }
    }
    synchronized boolean resize(int w,int h,int pacing){
        if(closing||!ownerReady||!size(w,h)||(pacing!=0&&pacing!=30&&pacing!=60)){return failSetup(BenchmarkRunner.Failure.INTERRUPTED);}
        if(warmAttempted&&(width!=w||height!=h||callbackTarget!=pacing))return failSetup(BenchmarkRunner.Failure.INTERRUPTED);
        if(!warmAttempted&&!setupGuard())return false;
        width=w;height=h;callbackTarget=pacing;return true;
    }
    /** A fixed GL zero-dt warmup followed by one-step-at-a-time actual benchmark dispatch. */
    boolean drawGl(){
        final long s;final int w,h,target;final boolean warm;final BenchmarkRunner.Scope active;
        synchronized(this){
            if(closing||!foreground||!ownerReady||width<=0||height<=0||glInFlight)return false;
            if(!warmAttempted&&!setupGuard())return false;
            glInFlight=true;s=session;w=width;h=height;target=callbackTarget;warm=!warmAttempted;warmAttempted=true;active=scope;
        }
        try{
            if(warm){
                int status=api.frame(s,1,0,0,0,0,0,w,h);Info actual=status==OK?read(s):null;
                synchronized(this){
                    if(closing||!foreground||!setupGuard())return false;
                    if(status!=OK)return failSetup(BenchmarkRunner.Failure.NATIVE_STATUS);
                    if(actual==null)return failSetup(BenchmarkRunner.Failure.START_PROOF);
                    scope=new BenchmarkRunner.Scope(s,1,w,h,target);
                    if(!runner.start(scope,runtime,opened,actual,setupLastNs)){closing=true;return false;}
                    return true; // warmup not a scenario tick
                }
            }
            long t=runner.prepare(active,clock.now());if(t<=0)return terminalCheck();
            BenchmarkRunner.Phase p=runner.phase(t);BenchmarkPlan.Step step=runner.instruction(t);
            if(p==null||step==null)return terminalCheck();
            if(p==BenchmarkRunner.Phase.MOVE){
                int x=runner.moveX(t),z=runner.moveZ(t),mode=runner.moveMode(t);Info before=read(s);
                if(!runner.authorize(active,t,before,clock.now()))return terminalCheck();
                int status=api.move(s,1,x,z,mode);
                runner.completeMove(active,t,status,read(s),clock.now());
            }else if(p==BenchmarkRunner.Phase.FRAME){
                if(!runner.authorize(active,t,null,clock.now()))return terminalCheck();
                int status=api.frame(s,1,BenchmarkRunner.FIXED_DT,step.strafe(),step.forward(),step.yaw(),step.pitch(),w,h);
                runner.completeFrame(active,t,status,clock.now());
            }else{
                if(!runner.authorize(active,t,null,clock.now()))return terminalCheck();
                runner.completeVerify(active,t,read(s),clock.now());
            }
            return terminalCheck();
        }catch(RuntimeException|LinkageError unavailable){
            runner.adapterFailure(active,BenchmarkRunner.Failure.NATIVE_STATUS);return failSetup(BenchmarkRunner.Failure.NATIVE_STATUS);
        }
        finally{synchronized(this){glInFlight=false;}}
    }
    private synchronized boolean terminalCheck(){
        if(runner.state()==BenchmarkRunner.Terminal.PASS||runner.state()==BenchmarkRunner.Terminal.INVALID){closing=true;foreground=false;return false;}return !closing;
    }
    synchronized boolean watchdog(long now){if(runner.state()==BenchmarkRunner.Terminal.RUNNING){runner.watchdog(now);terminalCheck();}return closing;}
    /** Exact current owning GL release; no delete on already known retired context. */
    boolean releaseGl(){
        final long s;synchronized(this){if(glInFlight||retiredStopped||!createAttempted||session<=0||!closing)return false;glInFlight=true;s=session;}
        try{
            Info before=read(s);if(before==null)return false;
            if(before.generation==0)return true;if(before.generation!=1)return false;
            int result=api.release(s,1);Info after=read(s);
            return (result==OK||result==GL_FAILURE)&&after!=null&&after.generation==0&&before.sameWindow(after)&&samePose(before,after);
        }catch(RuntimeException|LinkageError unavailable){return false;}
        finally{synchronized(this){glInFlight=false;ownerReady=false;}}
    }
    /** Must only follow actual GL pause/stop or actual new EGL onSurfaceCreated. */
    synchronized void knownStopped(){retiredStopped=true;foreground=false;if(!closing)cancel(BenchmarkRunner.Failure.INTERRUPTED);}
    /** Worker serialized with open. Never abandon live/unknown context, never release entry on failure. */
    boolean closeWorker(){
        final long s;final boolean mayAbandon;
        synchronized(this){
            if(!closing||opening||glInFlight)return false;if(closed)return true;
            s=session;if(s==0){closed=true;return true;}mayAbandon=retiredStopped&&createAttempted;
        }
        Info actual=read(s);
        try{
            if(actual!=null&&actual.generation!=0){
                if(!mayAbandon||actual.generation!=1)return false;
                int result=api.abandon(s,1);Info after=read(s);
                if((result!=OK&&result!=STALE_CONTEXT)||after==null||after.generation!=0||!actual.sameWindow(after)||!samePose(actual,after))return false;
            }
            int result=api.close(s);
            if(result!=OK&&!(result==STALE_SESSION&&read(s)==null))return false;
            synchronized(this){if(session!=s)return false;closed=true;session=0;opened=null;scope=null;return true;}
        }catch(RuntimeException|LinkageError unavailable){return false;}
    }
}
