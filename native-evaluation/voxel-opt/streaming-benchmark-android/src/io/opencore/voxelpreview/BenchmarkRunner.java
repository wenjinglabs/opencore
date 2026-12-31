package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.StreamingNativeContract.*;

/** Pure lifecycle/dispatch gate for future manual data-only benchmark. No JNI execution here. */
final class BenchmarkRunner {
    static final long MAX_WALL_NS=120_000_000_000L;
    static final float FIXED_DT=BenchmarkPlan.TICK_MS/1000.0f;
    enum Terminal { NEW,RUNNING,PASS,INVALID }
    enum Failure { NONE,START_PROOF,INTERRUPTED,DEADLINE,CLOCK,TARGET_BOUND,NATIVE_STATUS,STATE_PROOF,RECEIPT }
    enum Phase { MOVE,FRAME,VERIFY }
    /** One exact actual foreground/GL/size/pacing/variant scope identity, not user input.
     * Future Activity replaces/invalidate it on focus, size, renderer, pacing or context change.
     */
    static final class Scope {
        final long session,generation;final int width,height,callbackTarget;
        Scope(long session,long generation,int width,int height,int callbackTarget){
            if(session<=0||generation<=0||!size(width,height)||(callbackTarget!=0&&callbackTarget!=30&&callbackTarget!=60))throw new IllegalArgumentException("scope");
            this.session=session;this.generation=generation;this.width=width;this.height=height;this.callbackTarget=callbackTarget;
        }
    }
    static final class StepResult {
        final int index,ticks,nativeFrameCalls,nativeMoveCalls,moveStatus;
        final BenchmarkPlan.Action action;final BenchmarkPlan.Expected expected;
        final long stepWallNs,frameDispatchWallNs,moveDispatchWallNs,verifyDispatchWallNs;
        final long knownFaces,deferredFaces,unsupportedCells,draws,rebuilt,hits,uploadBytes,cacheEntries,residentBytes,cachedBytes,scratchBytes;
        private StepResult(int index,BenchmarkPlan.Step s,int frames,int moves,int moveStatus,long wall,long frameWall,long moveWall,long verifyWall,Info actual){
            this.index=index;action=s.action;expected=s.expected;ticks=s.ticks;nativeFrameCalls=frames;nativeMoveCalls=moves;this.moveStatus=moveStatus;
            stepWallNs=wall;frameDispatchWallNs=frameWall;moveDispatchWallNs=moveWall;verifyDispatchWallNs=verifyWall;
            knownFaces=actual.knownFaces;deferredFaces=actual.deferredFaces;unsupportedCells=actual.unsupportedCells;draws=actual.draws;rebuilt=actual.rebuilt;hits=actual.hits;uploadBytes=actual.uploadBytes;cacheEntries=actual.cacheEntries;
            residentBytes=actual.residentBytes;cachedBytes=actual.cachedBytes;scratchBytes=actual.scratchBytes;
        }
    }
    static final class Report {
        final BenchmarkPlan plan;final boolean valid;final Failure reason;
        final int completedTicks,verifiedSteps,callbackTarget;
        final long elapsedWallNs;
        private final StepResult[] steps;
        private Report(BenchmarkPlan plan,boolean valid,Failure reason,int ticks,int verified,int callbackTarget,long wall,StepResult[] results){
            this.plan=plan;this.valid=valid;this.reason=reason;completedTicks=ticks;verifiedSteps=verified;this.callbackTarget=callbackTarget;elapsedWallNs=valid?wall:0;steps=valid?results.clone():new StepResult[0];
        }
        int resultCount(){return steps.length;}
        StepResult result(int index){return steps[index];}
    }
    private final BenchmarkPlan plan;
    private final StepResult[] results;
    private Terminal terminal=Terminal.NEW;private Failure failure=Failure.NONE;
    private Scope scope;
    private Info actualWindow,beforeMove;
    private long startNs,lastNs,finalNs,stepStartNs,callStartNs,sequence,token;
    private boolean authorized;
    private int stepIndex,stepFrames,stepMoves,completedTicks,targetX,targetZ,moveStatus;
    private long frameWall,moveWall,verifyWall;
    private Phase phase;

    BenchmarkRunner(BenchmarkPlan plan){if(plan==null)throw new IllegalArgumentException("plan");this.plan=plan;results=new StepResult[plan.size()];}
    synchronized Terminal state(){return terminal;}
    synchronized void abortSetup(Failure why){
        if(terminal==Terminal.NEW&&(why==Failure.START_PROOF||why==Failure.INTERRUPTED||why==Failure.DEADLINE||why==Failure.NATIVE_STATUS||why==Failure.CLOCK))fail(why);
    }
    synchronized Failure reason(){return failure;}
    synchronized int completedTicks(){return completedTicks;}
    synchronized int verifiedSteps(){return stepIndex;}
    synchronized long deadlineNs(){return terminal==Terminal.RUNNING?(startNs>Long.MAX_VALUE-MAX_WALL_NS?Long.MAX_VALUE:startNs+MAX_WALL_NS):0;}
    synchronized void adapterFailure(Scope exact,Failure why){if(terminal==Terminal.RUNNING&&scope==exact&&(why==Failure.NATIVE_STATUS||why==Failure.STATE_PROOF||why==Failure.RECEIPT))fail(why);}
    private static boolean samePose(Info a,Info b){
        return a!=null&&b!=null&&Double.doubleToRawLongBits(a.positionX)==Double.doubleToRawLongBits(b.positionX)&&Double.doubleToRawLongBits(a.positionY)==Double.doubleToRawLongBits(b.positionY)&&Double.doubleToRawLongBits(a.positionZ)==Double.doubleToRawLongBits(b.positionZ)&&sameAngles(a,b);
    }
    private static boolean sameAngles(Info a,Info b){return a!=null&&b!=null&&Float.floatToRawIntBits(a.yaw)==Float.floatToRawIntBits(b.yaw)&&Float.floatToRawIntBits(a.pitch)==Float.floatToRawIntBits(b.pitch);}
    private static boolean canonicalSpawn(Info i,int x,int z){
        return i!=null&&Double.doubleToRawLongBits(i.positionX)==Double.doubleToRawLongBits(x*16.0+8.5)&&
            Double.doubleToRawLongBits(i.positionY)==Double.doubleToRawLongBits((double)1.01f)&&
            Double.doubleToRawLongBits(i.positionZ)==Double.doubleToRawLongBits(z*16.0+8.5);
    }
    private static boolean initialAngles(Info i){return i!=null&&Float.floatToRawIntBits(i.yaw)==Float.floatToRawIntBits(0f)&&Float.floatToRawIntBits(i.pitch)==Float.floatToRawIntBits(-.24f);}
    private boolean fail(Failure why){
        if(terminal==Terminal.NEW||terminal==Terminal.RUNNING){terminal=Terminal.INVALID;failure=why;token=0;authorized=false;beforeMove=null;java.util.Arrays.fill(results,null);}
        return false;
    }
    /** Fresh separate original native open, one actual zero-control zero-dt warmup draw.
     * Gate is not a factory: future launcher must prove no interactive native lease and exact verified RuntimeTarget.
     * No saved-world path/seed supplied by plan.
     */
    synchronized boolean start(Scope s,BenchmarkPlan.RuntimeTarget actualTarget,Info opened,Info warmed,long nowNs){
        if(terminal!=Terminal.NEW)return false;
        if(nowNs<0)return fail(Failure.CLOCK);
        if(s==null||actualTarget==null||!plan.appVersion.equals(actualTarget.appVersion)||!plan.nativeVariant.equals(actualTarget.nativeVariant)||plan.nativeContract!=actualTarget.nativeContract||
            opened==null||warmed==null||opened.session!=s.session||opened.generation!=0||opened.revision!=1||opened.x!=INITIAL_X||opened.z!=INITIAL_Z||opened.frames!=0||opened.frameValid||!canonicalSpawn(opened,INITIAL_X,INITIAL_Z)||!initialAngles(opened)||
            warmed.generation!=s.generation||!warmed.sameWindow(opened)||!samePose(opened,warmed)||warmed.frames!=1||!warmed.frameValid)return fail(Failure.START_PROOF);
        scope=s;actualWindow=warmed;startNs=lastNs=stepStartNs=nowNs;terminal=Terminal.RUNNING;nextStep();return true;
    }
    private BenchmarkPlan.Step step(){return plan.step(stepIndex);}
    private void nextStep(){stepFrames=stepMoves=0;frameWall=moveWall=verifyWall=0;moveStatus=SKIPPED;phase=step().windowAction()?Phase.MOVE:Phase.FRAME;}
    private boolean clock(long now,boolean startingCall){
        if(terminal!=Terminal.RUNNING)return false;
        if(now<0||now<lastNs)return fail(Failure.CLOCK);
        if(now-startNs>MAX_WALL_NS||(startingCall&&now-startNs==MAX_WALL_NS))return fail(Failure.DEADLINE);
        lastNs=now;return true;
    }
    private boolean current(Scope observed){
        if(terminal!=Terminal.RUNNING)return false;
        return observed==scope||fail(Failure.INTERRUPTED);
    }
    /** Foreground/context/size/variant/pacing change irreversibly interrupts this one-run gate.
     * Same value fields with a different identity still represent a new scope.
     */
    synchronized void scopeChanged(Scope newScope){if(terminal==Terminal.RUNNING&&newScope!=scope)fail(Failure.INTERRUPTED);}
    synchronized void cancel(Scope exactScope){if(terminal==Terminal.RUNNING&&exactScope==scope)fail(Failure.INTERRUPTED);}
    synchronized void watchdog(long nowNs){
        if(terminal!=Terminal.RUNNING)return;
        if(nowNs<0){fail(Failure.CLOCK);return;}
        // Main-thread watchdog sample may have been taken before a newer GL sample acquired lock.
        if(nowNs<lastNs)return;
        if(nowNs-startNs>=MAX_WALL_NS)fail(Failure.DEADLINE);
    }
    /** Primitive unique reservation. A rejected/stale token must never reach a native invocation.
     * Caller serializes GL execution; on interruption a dispatched read-only operation may finish,
     * but its metrics and result do not become a PASS. No new session until actual native teardown.
     */
    synchronized long prepare(Scope observed,long nowNs){
        if(!current(observed)||!clock(nowNs,true)||token!=0)return 0;
        if(sequence==Long.MAX_VALUE){fail(Failure.RECEIPT);return 0;}
        if(phase==Phase.MOVE){
            BenchmarkPlan.Step s=step();targetX=s.action==BenchmarkPlan.Action.SHIFT?actualWindow.x+s.a:s.a;targetZ=s.action==BenchmarkPlan.Action.SHIFT?actualWindow.z+s.b:s.b;
            if(!center(targetX,targetZ)){fail(Failure.TARGET_BOUND);return 0;}
        }
        token=++sequence;authorized=false;return token;
    }
    synchronized Phase phase(long exactToken){return terminal==Terminal.RUNNING&&exactToken!=0&&exactToken==token?phase:null;}
    synchronized BenchmarkPlan.Step instruction(long exactToken){return phase(exactToken)==null?null:step();}
    synchronized int moveX(long exactToken){if(phase(exactToken)!=Phase.MOVE)throw new IllegalStateException();return targetX;}
    synchronized int moveZ(long exactToken){if(phase(exactToken)!=Phase.MOVE)throw new IllegalStateException();return targetZ;}
    synchronized int moveMode(long exactToken){if(phase(exactToken)!=Phase.MOVE)throw new IllegalStateException();return step().action==BenchmarkPlan.Action.SHIFT?KEEP_POSE:TELEPORT;}

    /** Before actual invocation, exact scope/token and monotonic wall limit. Move additionally
     * needs fresh actual native Info after preceding frames, not stale HUD/sample pose.
     */
    synchronized boolean authorize(Scope observed,long exactToken,Info freshBeforeMove,long nowNs){
        if(!current(observed)||!clock(nowNs,true)||token==0||exactToken!=token||authorized)return false;
        if(phase==Phase.MOVE){
            if(freshBeforeMove==null||!freshBeforeMove.frameValid||!sameWindowAndFrames(freshBeforeMove)||!samePose(actualWindow,freshBeforeMove)){return fail(Failure.STATE_PROOF);}
            beforeMove=freshBeforeMove;
        }else if(freshBeforeMove!=null)return fail(Failure.RECEIPT);
        authorized=true;callStartNs=nowNs;return true;
    }
    private boolean sameWindowAndFrames(Info info){return info!=null&&info.session==scope.session&&info.generation==scope.generation&&info.sameWindow(actualWindow)&&info.frames==1L+completedTicks;}
    private boolean completeGate(Scope observed,long exactToken,Phase expect,long endNs){
        if(terminal!=Terminal.RUNNING)return false;
        if(!current(observed)||!clock(endNs,false))return false;
        if(exactToken==0||exactToken!=token||!authorized||phase!=expect)return fail(Failure.RECEIPT);
        if(endNs<=callStartNs)return fail(Failure.CLOCK);
        return true;
    }
    private long duration(long endNs){return endNs-callStartNs;}
    private void consume(){token=0;authorized=false;beforeMove=null;}
    /** Native status from actual exact call; every successful frame is independently accounted,
     * end-of-step actual Info proves native cumulative count. No per-frame Info read required.
     */
    synchronized boolean completeFrame(Scope observed,long exactToken,int nativeStatus,long endNs){
        if(!completeGate(observed,exactToken,Phase.FRAME,endNs))return false;
        if(nativeStatus!=OK)return fail(Failure.NATIVE_STATUS);
        frameWall+=duration(endNs);stepFrames++;completedTicks++;consume();
        if(stepFrames>step().ticks||completedTicks>plan.totalTicks)return fail(Failure.STATE_PROOF);
        if(stepFrames==step().ticks)phase=Phase.VERIFY;
        return true;
    }
    /** Move dispatch interval includes exact post-move actual Info; native actual status must match expectation. */
    synchronized boolean completeMove(Scope observed,long exactToken,int nativeStatus,Info after,long endNs){
        if(!completeGate(observed,exactToken,Phase.MOVE,endNs))return false;
        Info before=beforeMove;BenchmarkPlan.Step step=step();
        if(after==null||after.session!=scope.session||after.generation!=scope.generation||before==null||after.frames!=before.frames)return fail(Failure.STATE_PROOF);
        if(step.expected==BenchmarkPlan.Expected.MOVED){
            if(nativeStatus!=OK)return fail(Failure.NATIVE_STATUS);
            if(!after.nextWindow(before,targetX,targetZ)||after.frameValid||
                (step.action==BenchmarkPlan.Action.SHIFT?!samePose(before,after):!sameAngles(before,after)||!canonicalSpawn(after,targetX,targetZ)))return fail(Failure.STATE_PROOF);
        }else {
            if(nativeStatus!=MOVE_REFUSED)return fail(Failure.NATIVE_STATUS);
            if(!after.sameWindow(before)||!samePose(before,after)||after.frameValid!=before.frameValid)return fail(Failure.STATE_PROOF);
        }
        actualWindow=after;stepMoves=1;moveStatus=nativeStatus;moveWall=duration(endNs);consume();phase=Phase.FRAME;return true;
    }
    /** Once per step: actual fresh fully valid native counters and exact completed draw count. */
    synchronized boolean completeVerify(Scope observed,long exactToken,Info actual,long endNs){
        if(!completeGate(observed,exactToken,Phase.VERIFY,endNs))return false;
        BenchmarkPlan.Step step=step();
        if(actual==null||!sameWindowAndFrames(actual)||!actual.frameValid||stepFrames!=step.ticks||stepMoves!=(step.windowAction()?1:0))return fail(Failure.STATE_PROOF);
        verifyWall=duration(endNs);
        long wall=endNs-stepStartNs;
        if(wall<=0||frameWall<=0||verifyWall<=0||frameWall+moveWall+verifyWall>wall)return fail(Failure.CLOCK);
        actualWindow=actual;results[stepIndex]=new StepResult(stepIndex,step,stepFrames,stepMoves,moveStatus,wall,frameWall,moveWall,verifyWall,actual);
        consume();stepIndex++;
        if(stepIndex==plan.size()){
            if(completedTicks!=plan.totalTicks||actual.frames!=1L+plan.totalTicks)return fail(Failure.STATE_PROOF);
            finalNs=endNs;terminal=Terminal.PASS;
        }else{stepStartNs=endNs;nextStep();}
        return true;
    }
    /** Explicit local export may inspect terminal only. Invalid report has no usable step/timing results. */
    synchronized Report report(){
        if(terminal!=Terminal.PASS&&terminal!=Terminal.INVALID)return null;
        return new Report(plan,terminal==Terminal.PASS,failure,completedTicks,stepIndex,scope==null?-1:scope.callbackTarget,terminal==Terminal.PASS?finalNs-startNs:0,results);
    }
}
