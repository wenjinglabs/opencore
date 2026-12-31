// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.concurrent.atomic.AtomicInteger;

/** Process-held UI flow. No auto-run, timeout/claimed-native cancellation,
 * file/renderer work or network. Exact shared entry stays until actual
 * runner return or proven never-claimed cancel. */
final class ColdOwnerBenchmarkFlow {
    enum Profile {QUICK,FULL}
    enum Phase {IDLE,RUNNING,DRAINING,READY,PREVIEWED,INVALID}
    interface Worker {void execute(Runnable task);boolean currentThread();}
    interface Runner {String run(Profile profile);}
    interface Validator {ColdOwnerReportCheck.Checked check(String json,Profile profile);}
    interface Delivery {boolean post(Runnable task);}
    interface Authority {boolean ready();}
    static final class Visit {private Visit(){}}
    private static final int QUEUED=0,CLAIMED=1,CANCELLED=2,DONE=3;
    private final Thread ui=Thread.currentThread();
    private final ColdOwnerIsolation isolation;private final StreamingEntryGate.Entry entry;
    private final Worker worker;private final Runner runner;private final Validator validator;private final Delivery main;private final Authority authority;
    private Visit visit;private Object focus;private Runnable observer;private Run pending;private boolean closed;
    private ColdOwnerReportCheck.Checked result;private String preview;private Phase phase=Phase.IDLE;
    private static final class Run {
        final Visit visit;final Object focus;final Profile profile;final AtomicInteger state=new AtomicInteger(QUEUED);
        volatile boolean publish=true;volatile ColdOwnerReportCheck.Checked result;
        Run(Visit v,Object f,Profile p){visit=v;focus=f;profile=p;}
    }
    ColdOwnerBenchmarkFlow(ColdOwnerIsolation i,StreamingEntryGate.Entry e,Worker w,Runner r,Validator v,Delivery m,Authority a){
        if(i==null||e==null||!i.canRun(e)||w==null||r==null||v==null||m==null||a==null)throw new IllegalArgumentException();
        isolation=i;entry=e;worker=w;runner=r;validator=v;main=m;authority=a;
    }
    private boolean ready(){try{return isolation.canRun(entry)&&authority.ready();}catch(RuntimeException unavailable){return false;}}
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("UI owner");}
    private boolean current(Visit v){return !closed&&v!=null&&visit==v;}
    private boolean active(Visit v){return current(v)&&focus!=null&&ready();}
    Visit attach(Runnable changed){ui();if(closed||visit!=null||changed==null||!ready())return null;observer=changed;return visit=new Visit();}
    private void changed(){if(observer!=null)observer.run();}
    private void invalidate(){
        result=null;preview=null;Run r=pending;
        if(r!=null){r.publish=false;r.state.compareAndSet(QUEUED,CANCELLED);phase=Phase.DRAINING;}
        else phase=Phase.INVALID;
    }
    void foreground(Visit v,boolean yes){
        ui();if(!current(v)||(focus!=null)==yes)return;
        if(yes)focus=new Object();else{focus=null;invalidate();}
        reconcile();changed();
    }
    void detach(Visit v){ui();if(!current(v))return;focus=null;invalidate();visit=null;observer=null;reconcile();}
    void cancel(Visit v){ui();if(current(v)){invalidate();reconcile();changed();}}
    boolean canStart(Visit v){ui();return active(v)&&pending==null;}
    boolean busy(){ui();return pending!=null;}
    boolean closed(){ui();return closed;}
    boolean canPreview(Visit v){ui();return active(v)&&pending==null&&result!=null&&(phase==Phase.READY||phase==Phase.PREVIEWED);}
    boolean canCopy(Visit v){ui();return canPreview(v)&&preview!=null&&phase==Phase.PREVIEWED;}
    boolean hasAnything(Visit v){ui();return current(v)&&(pending!=null||result!=null);}
    Phase phase(){ui();return phase;}
    ColdOwnerReportCheck.Checked report(Visit v){ui();return canPreview(v)?result:null;}
    String previewed(Visit v){ui();return canCopy(v)?preview:null;}
    boolean start(Visit v,Profile p){
        ui();reconcile();if(p==null||!canStart(v))return false;
        result=null;preview=null;Run r=pending=new Run(v,focus,p);phase=Phase.RUNNING;
        try{worker.execute(()->execute(r));}
        catch(RuntimeException|LinkageError rejected){r.publish=false;r.state.compareAndSet(QUEUED,CANCELLED);phase=Phase.DRAINING;reconcile();changed();return false;}
        changed();return true;
    }
    private void execute(Run r){
        if(!r.state.compareAndSet(QUEUED,CLAIMED))return;
        ColdOwnerReportCheck.Checked got=null;
        if(r.publish&&worker.currentThread()&&Thread.currentThread()!=ui&&ready()){
            try{got=validator.check(runner.run(r.profile),r.profile);}
            catch(RuntimeException|LinkageError failed){got=null;}
        }
        // Mark done only after synchronous run/check returned or explicitly
        // never invoked. Arbitrary fatal Error may terminate Android;
        // do not manufacture completion in a finally.
        r.result=got;r.state.set(DONE);
        try{main.post(()->{if(Thread.currentThread()==ui&&pending==r){reconcile();changed();}});}catch(RuntimeException unavailable){}
    }
    void reconcile(){
        ui();if(closed)return;if(!ready())invalidate();
        Run r=pending;
        if(r!=null){
            int s=r.state.get();
            if(s==DONE||s==CANCELLED){
                pending=null;
                if(s==DONE&&r.publish&&r.result!=null&&active(r.visit)&&focus==r.focus){result=r.result;preview=null;phase=Phase.READY;}
                else {result=null;preview=null;phase=Phase.INVALID;}
            }
        }
        if(visit==null&&pending==null&&isolation.finish(entry))closed=true;
    }
    String reveal(Visit v){ui();reconcile();if(!canPreview(v))return null;if(preview==null)preview=result.json;phase=Phase.PREVIEWED;changed();return preview;}
    String copy(Visit v){ui();reconcile();return canCopy(v)?preview:null;}
}
