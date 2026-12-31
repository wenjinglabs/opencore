// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.Arrays;
import java.util.function.Consumer;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;

/** Explicit opt-in interactive pacing coordinator. Main thread, controlled
 * nonnegative monotonic clock, no own timers/thread/renderer or JNI. One
 * in-flight typed chain, existing exact route owner only. */
final class Scene3DInteractive {
    static final long STEP_NS=33_333_333L;
    static final float STEP_SECONDS=1f/30f;
    static final int MAX_CATCHUP=2;
    private static final float LOOK_LIMIT=.5f;
    enum Target {HZ30(30),HZ60(60);final int hz;Target(int hz){this.hz=hz;}}
    enum Stop {USER, LIFECYCLE, AUTHORITY, REFUSED, CLOCK, FAULT}
    /** Exact immutable checked visual/control state. Real driver constructs
     * only from existing strict Info132; fake controlled tests only. */
    static final class State {
        final long lease,owner,generation,epoch,revision,route,front,completed,accepted,source;
        final int x,y,z,w,h,profile,fault;
        final boolean pending,eligible,swapCurrent;
        private final long[] pose;
        State(long lease,long owner,long generation,long epoch,long revision,long route,long front,long completed,long accepted,long source,int x,int y,int z,int w,int h,int profile,int fault,boolean pending,boolean eligible,boolean current,long[] pose){
            this.lease=lease;this.owner=owner;this.generation=generation;this.epoch=epoch;this.revision=revision;this.route=route;this.front=front;this.completed=completed;this.accepted=accepted;this.source=source;
            this.x=x;this.y=y;this.z=z;this.w=w;this.h=h;this.profile=profile;this.fault=fault;this.pending=pending;this.eligible=eligible;swapCurrent=current;if(pose==null||pose.length!=9)throw new IllegalArgumentException("exact pose bits");this.pose=pose.clone();
        }
        static State from(Scene3DPresentInfo b){
            if(b==null)return null;long[] pose=new long[9];for(int i=0;i<9;i++)pose[i]=b.at(19+i);
            return new State(b.lease(),b.owner(),b.generation(),b.epoch(),b.revision(),b.routeSerial(),b.frontSequence(),b.completed(),b.swapsAccepted(),b.sourceSequence(),b.x(),b.layer(),b.z(),b.width(),b.height(),b.profile(),b.fault(),b.pending(),b.frontEligible(),b.swapCpuCurrent(),pose);
        }
        boolean usable(){return lease>0&&owner>0&&generation>0&&epoch>0&&revision>0&&w>=1&&h>=1&&w<=512&&h<=512&&fault==0&&!pending;}
        boolean sameWindow(State b){return b!=null&&lease==b.lease&&owner==b.owner&&generation==b.generation&&epoch==b.epoch&&x==b.x&&y==b.y&&z==b.z&&w==b.w&&h==b.h&&profile==b.profile;}
        boolean sameVisual(State b){return sameWindow(b)&&route==b.route&&route>0&&Arrays.equals(pose,b.pose);}
        boolean samePose(State b){return sameWindow(b)&&Arrays.equals(pose,b.pose);}
        boolean exact(State b){return samePose(b)&&revision==b.revision&&route==b.route&&front==b.front&&completed==b.completed&&accepted==b.accepted&&source==b.source&&fault==b.fault&&pending==b.pending&&eligible==b.eligible&&swapCurrent==b.swapCurrent;}
    }
    static final class Receipt {
        final Kind kind;final long status;final State state;
        Receipt(Kind kind,long status,State s){this.kind=kind;this.status=status;state=s;}
    }
    interface Driver {
        State current(); // null if exact owner/visit/focus/route not current
        /** callback ALWAYS asynchronous on this same main thread, at most once;
         * false means not submitted. Null result does not imply no CPU effect. */
        boolean submit(Action action,Consumer<Receipt> completion);
        void stop(); // release interactive token; no GL/CPU auto-close/retry
    }
    static final class ManualDriver<S> implements Driver {
        private final Scene3DManualSession<S> manual;private final Scene3DManualSession.Interactive token;
        ManualDriver(Scene3DManualSession<S> m,Scene3DManualSession.Interactive t){if(m==null||t==null)throw new IllegalArgumentException();manual=m;token=t;}
        public State current(){return State.from(manual.interactiveSnapshot(token));}
        public boolean submit(Action a,Consumer<Receipt> done){return manual.interactiveCommand(token,a,r->done.accept(r==null?null:new Receipt(r.kind,r.status,State.from(r.snapshot))));}
        public void stop(){manual.endInteractive(token);}
    }
    static final class Stats {
        final long chains,completedChains,accepted,draws,simulationSteps,lookCommands,acquires,idleNoWork,idleSameVisual,missedPaceSlots,latePaceSlots,maxLateNs,droppedSteps,coalescedJump,clampedLook,rejectedInput,failed;
        final int maxInFlight;final Stop stopped;
        private Stats(Scene3DInteractive o){chains=o.chains;completedChains=o.completedChains;accepted=o.accepted;draws=o.draws;simulationSteps=o.steps;lookCommands=o.lookCommands;acquires=o.acquires;idleNoWork=o.idleNoWork;idleSameVisual=o.idleSameVisual;missedPaceSlots=o.missed;latePaceSlots=o.late;maxLateNs=o.maxLate;droppedSteps=o.dropped;coalescedJump=o.coalesced;clampedLook=o.clamps;rejectedInput=o.rejected;failed=o.failed;maxInFlight=o.maxInFlight;stopped=o.stopReason;}
    }
    private final Driver driver;private final Thread ui;private final Target target;private final long paceNs;
    private boolean running,started,submitting;private Stop stopReason;private long lastClock,nextPace,nextStep;
    private State committed,lastAccepted;private Chain chain;private Object operation;private int inflight,maxInFlight;
    private float strafe,forward,lookX,lookY;private boolean jump;
    private long chains,completedChains,accepted,draws,steps,lookCommands,acquires,idleNoWork,idleSameVisual,missed,late,maxLate,dropped,coalesced,clamps,rejected,failed;
    private static final class Chain {
        final float x,y,s,f;final boolean jump;final int steps;int remaining;boolean acquired,lookDone,drawDone,presentDone;
        Chain(float x,float y,float s,float f,boolean j,int n){this.x=x;this.y=y;this.s=s;this.f=f;jump=j;steps=n;remaining=n;}
    }
    Scene3DInteractive(Driver driver,Target target){if(driver==null||target==null)throw new IllegalArgumentException();this.driver=driver;this.target=target;paceNs=1_000_000_000L/target.hz;ui=Thread.currentThread();}
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("main thread");}
    private static long inc(long a){return a==Long.MAX_VALUE?a:a+1;}
    private static long add(long a,long b){return a>Long.MAX_VALUE-b?Long.MAX_VALUE:a+b;}
    private static long plusPeriod(long base,long count,long period){if(count<0||count>(Long.MAX_VALUE-base)/period)return -1;return base+count*period;}
    boolean start(long now){ui();if(started)return false;started=true;State s=driver.current();if(now<0||now>Long.MAX_VALUE-STEP_NS){finish(Stop.CLOCK,true);return false;}if(s==null||!s.usable()){finish(Stop.AUTHORITY,true);return false;}committed=s;lastClock=now;nextPace=now;nextStep=now+STEP_NS;running=true;return true;}
    boolean running(){ui();return running;}boolean busy(){ui();return inflight!=0||chain!=null;}
    long nextPace(){ui();return running?nextPace:-1;}
    Stats stats(){ui();return new Stats(this);}
    private static boolean axis(float x){return Float.isFinite(x)&&x>=-1&&x<=1;}
    boolean move(float s,float f){ui();if(!running||!axis(s)||!axis(f)){rejected=inc(rejected);return false;}strafe=s;forward=f;return true;}
    boolean look(float x,float y){ui();if(!running||!Float.isFinite(x)||!Float.isFinite(y)||Math.abs(x)>.5f||Math.abs(y)>.5f){rejected=inc(rejected);return false;}
        float nx=lookX+x,ny=lookY+y;if(Math.abs(nx)>LOOK_LIMIT||Math.abs(ny)>LOOK_LIMIT)clamps=inc(clamps);
        lookX=Math.max(-LOOK_LIMIT,Math.min(LOOK_LIMIT,nx));lookY=Math.max(-LOOK_LIMIT,Math.min(LOOK_LIMIT,ny));return true;}
    boolean jump(){ui();if(!running){rejected=inc(rejected);return false;}if(jump)coalesced=inc(coalesced);jump=true;return true;}
    void stop(Stop reason){ui();if(started&&running)finish(reason==null?Stop.USER:reason,false);}
    private void finish(Stop reason,boolean fault){if(fault)failed=inc(failed);running=false;stopReason=reason;chain=null;strafe=forward=lookX=lookY=0;jump=false;driver.stop();}
    /** UI invokes at selected pacing deadlines (elapsedRealtimeNanos); no
     * physical display pacing or deadline from EGL. Dropped ticks slow sim
     * under overload rather than backlog or oversized dt. */
    void tick(long now){
        ui();if(!running)return;
        if(now<lastClock||now<0){finish(Stop.CLOCK,true);return;}lastClock=now;
        if(now<nextPace)return;long lateness=now-nextPace,slots=1+lateness/paceNs;
        long next=plusPeriod(nextPace,slots,paceNs);if(next<0){finish(Stop.CLOCK,true);return;}nextPace=next;
        if(lateness>0){late=inc(late);maxLate=Math.max(maxLate,lateness);}
        if(chain!=null||inflight!=0){missed=add(missed,slots);return;}
        missed=add(missed,slots-1);
        State current=driver.current();if(current==null||!current.usable()||!current.exact(committed)){finish(Stop.AUTHORITY,true);return;}
        long due=now<nextStep?0:1+(now-nextStep)/STEP_NS;
        if(due>0){long ns=plusPeriod(nextStep,due,STEP_NS);if(ns<0){finish(Stop.CLOCK,true);return;}nextStep=ns;}
        int n=(int)Math.min(MAX_CATCHUP,due);dropped=add(dropped,due-n);
        float lx=lookX,ly=lookY;boolean j=n>0&&jump;lookX=lookY=0;if(j)jump=false;
        if(n==0&&lx==0&&ly==0&&committed.route>0&&lastAccepted!=null&&committed.sameVisual(lastAccepted)){
            idleNoWork=inc(idleNoWork);return;
        }
        chains=inc(chains);chain=new Chain(lx,ly,strafe,forward,j,n);advance(chain);
    }
    private void advance(Chain c){
        ui();if(!running||chain!=c||inflight!=0)return;
        State b=driver.current();if(b==null||!b.usable()||!b.exact(committed)){finish(Stop.AUTHORITY,true);return;}
        if(b.route==0&&!c.acquired){c.acquired=true;dispatch(c,Action.simple(DEFAULT_ACQUIRE));return;}
        if(!c.lookDone){c.lookDone=true;if(c.x!=0||c.y!=0){dispatch(c,Action.look(c.x,c.y));return;}}
        if(c.remaining>0){boolean j=c.jump&&c.remaining==c.steps;c.remaining--;dispatch(c,Action.step(STEP_SECONDS,c.s,c.f,j));return;}
        if(!c.drawDone){
            if(lastAccepted!=null&&b.sameVisual(lastAccepted)){
                // Static read-only world and exactly same window+owner+route+pose.
                // Revision may have changed via successful physics tick; no
                // current swap receipt is inferred for skipped new revisions.
                idleSameVisual=inc(idleSameVisual);completedChains=inc(completedChains);chain=null;return;
            }
            c.drawDone=true;dispatch(c,Action.simple(DRAW));return;
        }
        if(!c.presentDone){c.presentDone=true;dispatch(c,Action.simple(PRESENT_DEFAULT));return;}
        completedChains=inc(completedChains);chain=null;
    }
    private void dispatch(Chain c,Action action){
        if(!running||chain!=c||inflight!=0)throw new IllegalStateException("chain invariant");
        State before=committed;Object op=operation=new Object();inflight=1;maxInFlight=Math.max(maxInFlight,inflight);submitting=true;
        boolean ok;try{ok=driver.submit(action,r->{
            ui();if(operation!=op){if(running)finish(Stop.FAULT,true);return;}operation=null;if(submitting){inflight=0;finish(Stop.FAULT,true);return;}
            if(inflight!=1){if(running)finish(Stop.FAULT,true);return;}inflight=0;
            if(!running||chain!=c)return;
            if(r==null||r.kind!=action.kind){finish(Stop.REFUSED,true);return;}
            State after=r.state,current=driver.current();
            if(after==null||current==null||!after.usable()||!after.exact(current)||!transition(before,r)){finish(Stop.REFUSED,true);return;}
            committed=after;
            switch(action.kind){case DEFAULT_ACQUIRE:acquires=inc(acquires);break;case STEP:case JUMP:steps=inc(steps);break;
                case LOOK:lookCommands=inc(lookCommands);break;case DRAW:draws=inc(draws);break;case PRESENT_DEFAULT:accepted=inc(accepted);lastAccepted=after;break;default:throw new AssertionError();}
            advance(c);
        });}catch(RuntimeException e){ok=false;}finally{submitting=false;}
        if(!ok&&running){operation=null;inflight=0;finish(Stop.REFUSED,true);}
    }
    static boolean transition(State a,Receipt r){
        State b=r.state;if(a==null||b==null||!a.usable()||!b.usable()||!a.sameWindow(b))return false;
        switch(r.kind){
            case DEFAULT_ACQUIRE:return a.route==0&&r.status>0&&r.status==b.route&&b.route>0&&b.revision==a.revision&&a.samePose(b)&&b.completed==a.completed&&b.front==a.front&&b.accepted==0&&!b.swapCurrent;
            case STEP:case JUMP:case LOOK:return r.status==0&&a.route>0&&a.route==b.route&&a.revision<Long.MAX_VALUE&&b.revision==a.revision+1&&b.completed==a.completed&&b.front==a.front&&b.accepted==a.accepted;
            case DRAW:return r.status==0&&a.route>0&&a.route==b.route&&b.revision==a.revision&&a.samePose(b)&&a.completed<Long.MAX_VALUE&&b.completed==a.completed+1&&b.front==b.completed&&b.eligible&&b.accepted==a.accepted;
            case PRESENT_DEFAULT:return r.status==0&&a.route>0&&a.route==b.route&&a.eligible&&b.eligible&&b.revision==a.revision&&a.samePose(b)&&b.completed==a.completed&&b.front==a.front&&a.accepted<Long.MAX_VALUE&&b.accepted==a.accepted+1&&b.swapCurrent&&b.source==b.front;
            default:return false;
        }
    }
}
