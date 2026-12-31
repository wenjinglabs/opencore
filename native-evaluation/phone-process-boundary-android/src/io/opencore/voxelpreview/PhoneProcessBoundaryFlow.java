// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;

/** UI-owned, explicit local two-boundary flow. No timers, polling reader,
 * renderer commands, storage, process identity, transport or automatic
 * retry. The activity supplies an exact current opaque scope. */
final class PhoneProcessBoundaryFlow {
    enum Phase {IDLE,STARTING,RUNNING,ENDING,READY,PREVIEWED,INVALID}
    enum Failure {NONE,REVOKED,CANCELLED,CLOCK,DEADLINE,SAMPLE,DISPATCH}
    interface Scope {Object current();}
    interface Clock {long now();}
    interface Worker {void execute(Runnable job);boolean currentThread();}
    interface Delivery {boolean post(Runnable job);}
    private static final int POSTING=0,POSTED=1,EARLY=2,DELIVERED=3,LOST=4;
    private final Thread ui=Thread.currentThread();
    private final Scope source;private final Clock clock;private final Worker worker;private final Delivery main;
    private final PhoneProcessBoundary.Reader reader;private final Runnable changed;
    private Object scope;private Run run;private Phase phase=Phase.IDLE;private Failure failure=Failure.NONE;
    private PhoneProcessBoundary.Report result;private String preview;
    private static final class Run {
        final Object scope;final long start,deadline;final PhoneProcessBoundary.Window window;
        long last;Request pending;
        Run(Object s,long now){scope=s;start=last=now;deadline=now+PhoneProcessBoundary.MAX_NS;window=new PhoneProcessBoundary.Window(s);}
    }
    private static final class Request {
        final Run run;final PhoneProcessBoundary.Ticket ticket;final boolean start;
        final AtomicInteger handoff=new AtomicInteger(POSTING);
        final AtomicBoolean once=new AtomicBoolean();
        volatile PhoneProcessBoundary.Receipt receipt;volatile boolean failedDelivery;
        Request(Run r,PhoneProcessBoundary.Ticket t,boolean s){run=r;ticket=t;start=s;}
    }
    PhoneProcessBoundaryFlow(Scope source,Clock clock,Worker worker,Delivery main,PhoneProcessBoundary.Reader reader,Runnable changed){
        if(source==null||clock==null||worker==null||main==null||reader==null||changed==null)throw new IllegalArgumentException();
        this.source=source;this.clock=clock;this.worker=worker;this.main=main;this.reader=reader;this.changed=changed;
    }
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("UI owner");}
    private void clear(Failure why){
        Run r=run;run=null;if(r!=null){r.window.revoke(r.scope);if(r.pending!=null)r.pending.handoff.set(LOST);}
        preview=null;result=null;phase=why==Failure.NONE?Phase.IDLE:Phase.INVALID;failure=why;
    }
    /** Only synchronize opaque authority in already occurring UI events.
     * No reader calls or timers. Scope loss revokes even an unclaimed ticket. */
    void synchronize(){
        ui();Object now;try{now=source.current();}catch(RuntimeException invalid){now=null;}
        if(now!=scope){boolean had=phase!=Phase.IDLE;clear(had?Failure.REVOKED:Failure.NONE);scope=now;}
        Run r=run;if(r!=null&&r.pending!=null&&r.pending.failedDelivery)clear(Failure.DISPATCH);
    }
    void revoke(){ui();clear(Failure.REVOKED);scope=null;}
    void cancel(){ui();synchronize();clear(Failure.CANCELLED);changed.run();}
    Phase phase(){ui();return phase;}Failure failure(){ui();return failure;}
    boolean sampling(){ui();return phase==Phase.STARTING||phase==Phase.ENDING;}
    boolean hasScope(){ui();return scope!=null;}
    boolean canStart(){ui();return scope!=null&&run==null;}
    boolean canEnd(){ui();return scope!=null&&run!=null&&phase==Phase.RUNNING;}
    boolean canPreview(){ui();return scope!=null&&result!=null&&(phase==Phase.READY||phase==Phase.PREVIEWED);}
    boolean canCopy(){ui();return canPreview()&&phase==Phase.PREVIEWED&&preview!=null;}
    boolean hasAnything(){ui();return run!=null||result!=null;}
    private long readClock(){try{return clock.now();}catch(RuntimeException invalid){return -1;}}
    // Conservative deadline bounds the entire request through receipt,
    // including queue delay and both expensive snapshots. Report uses the
    // separately validated boundary-to-boundary interval.
    private Failure checkTime(Run r){
        long n=readClock();if(n<r.last||n<0)return Failure.CLOCK;
        r.last=n;return n>r.deadline?Failure.DEADLINE:Failure.NONE;
    }
    boolean start(){
        synchronize();if(!canStart())return false;long now=readClock();
        if(now<0||now>Long.MAX_VALUE-PhoneProcessBoundary.MAX_NS){clear(Failure.CLOCK);changed.run();return false;}
        clear(Failure.NONE);Run r=run=new Run(scope,now);
        PhoneProcessBoundary.Ticket ticket=r.window.requestStart(r.scope);
        return submit(r,ticket,true);
    }
    boolean end(){
        synchronize();if(!canEnd())return false;Run r=run;Failure timing=checkTime(r);
        if(timing!=Failure.NONE){clear(timing);changed.run();return false;}
        return submit(r,r.window.requestEnd(r.scope),false);
    }
    private boolean submit(Run r,PhoneProcessBoundary.Ticket t,boolean first){
        if(t==null){clear(Failure.SAMPLE);changed.run();return false;}
        Request job=r.pending=new Request(r,t,first);phase=first?Phase.STARTING:Phase.ENDING;failure=Failure.NONE;
        try{worker.execute(()->capture(job));}
        catch(RuntimeException|LinkageError bad){if(run==r&&r.pending==job){r.window.fail(r.scope,t);clear(Failure.DISPATCH);changed.run();}return false;}
        changed.run();return phase==Phase.STARTING||phase==Phase.ENDING;
    }
    private void capture(Request job){
        if(!job.once.compareAndSet(false,true))return;
        if(job.handoff.get()==LOST)return;
        // Only the dedicated sampling worker is authorized. A queued
        // canceled ticket must never read from the metrics reader.
        long now=readClock();
        if(worker.currentThread()&&Thread.currentThread()!=ui&&now>=job.run.start&&now<=job.run.deadline)
            try{job.receipt=PhoneProcessBoundary.capture(job.ticket,reader);}catch(RuntimeException|LinkageError invalid){job.receipt=null;}
        if(job.handoff.get()==LOST)return;
        Runnable delivery=()->deliver(job);
        boolean accepted;
        try{accepted=main.post(delivery);}catch(RuntimeException failed){accepted=false;}
        if(!accepted){lost(job);return;}
        // Main may run before post() returns. The first exact early
        // delivery cannot publish; one replacement wakeup follows the
        // acknowledged enqueue, without loops or extra worker captures.
        if(job.handoff.compareAndSet(POSTING,POSTED))return;
        if(job.handoff.compareAndSet(EARLY,POSTED)){
            try{if(!main.post(delivery))lost(job);}catch(RuntimeException failed){lost(job);}
        }
    }
    private static void lost(Request job){
        if(job.handoff.getAndSet(LOST)!=DELIVERED)job.failedDelivery=true;
    }
    private void deliver(Request exact){
        if(Thread.currentThread()!=ui){lost(exact);return;}
        if(exact.handoff.compareAndSet(POSTING,EARLY))return;
        if(!exact.handoff.compareAndSet(POSTED,DELIVERED))return;
        synchronize();
        Run r=run;if(r!=exact.run||r.pending!=exact||scope!=r.scope)return;
        Failure timing=checkTime(r);
        if(timing!=Failure.NONE){clear(timing);changed.run();return;}
        if(exact.receipt==null){r.window.fail(r.scope,exact.ticket);clear(Failure.SAMPLE);changed.run();return;}
        if(exact.start){
            if(phase!=Phase.STARTING||!r.window.acceptStart(r.scope,exact.receipt)){clear(Failure.SAMPLE);changed.run();return;}
            r.pending=null;phase=Phase.RUNNING;
        }else{
            PhoneProcessBoundary.Report got=phase==Phase.ENDING?r.window.finish(r.scope,exact.receipt):null;
            if(got==null){clear(Failure.SAMPLE);changed.run();return;}
            r.pending=null;run=null;result=got;phase=Phase.READY;
        }
        changed.run();
    }
    /** Report bytes remain local and hidden until explicit preview. Copy
     * is separately explicit and must use exactly that previewed report. */
    String reveal(){synchronize();if(!canPreview())return null;if(preview==null)preview=result.json();phase=Phase.PREVIEWED;changed.run();return preview;}
    String previewed(){ui();return phase==Phase.PREVIEWED?preview:null;}
    String copy(){synchronize();return canCopy()?preview:null;}
}
