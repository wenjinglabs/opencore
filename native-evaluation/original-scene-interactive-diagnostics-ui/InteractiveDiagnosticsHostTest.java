// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;
import static io.opencore.voxelpreview.Scene3DInteractive.*;

/** Actual JNI + existing manual session/ticker/owner pbuffer, controlled
 * clocks/Handler substitute only. No Android UI or physical display. */
final class InteractiveDiagnosticsHostTest {
    static int checks,valid,invalid;
    static synchronized void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why);}
    static void has(String s,String t){ok(s!=null&&s.contains(t),"report missing "+t);}
    static final class CountNative implements Scene3DRoute.Native {
        final Scene3DPresentJniAdapter api=new Scene3DPresentJniAdapter();volatile int cmds,infos,presents,retire;
        volatile Kind held;volatile CountDownLatch entered,release;volatile boolean failSwap;
        public long open(OpenSpec o){return api.open(o);}public int create(long s,long g,int w,int h){return api.create(s,g,w,h);}
        public long command(long s,long g,Scene3DPresentInfo b,Action a){
            cmds++;if(a.kind==PRESENT_DEFAULT){presents++;if(failSwap){failSwap=false;ok(Scene3DPresentHostEgl.inject(s,g,b.routeSerial(),2)==0,"actual swap fault inject");}}
            if(a.kind==DEFAULT_RETIRE)retire++;
            long code=api.command(s,g,b,a);
            if(a.kind==held){entered.countDown();try{ok(release.await(10,TimeUnit.SECONDS),"bounded exact native reply hold");}catch(InterruptedException e){Thread.currentThread().interrupt();throw new AssertionError(e);}}
            return code;
        }
        public int release(long s,long g){return api.release(s,g);}public int knownLost(long s,long g){return api.knownLost(s,g);}public int close(long s,long r){return api.close(s,r);}
        public long[] info(long s){infos++;return api.info(s);}
        void gate(Kind k){entered=new CountDownLatch(1);release=new CountDownLatch(1);held=k;}
        void go(){held=null;release.countDown();}
    }
    static final class Schedule implements Scene3DInteractiveTicker.Clock,Scene3DInteractiveTicker.Scheduler {
        long now,deadline;Runnable posted;int posts,removes;
        public long now(){return now;}public boolean post(Runnable r,long ms){ok(posted==null&&ms>=0,"one existing ticker runnable");posted=r;deadline=now+ms*1_000_000L;posts++;return true;}
        public void remove(Runnable r){if(posted==r)posted=null;removes++;}
        void tick(){ok(posted!=null,"one exact due callback");now=deadline;Runnable r=posted;posted=null;r.run();}
    }
    static final class H {
        final Scene3DManualSessionTest.Pump main=new Scene3DManualSessionTest.Pump();final ExecutorService cpu=Scene3DManualSessionTest.cpu();
        final CountNative n=new CountNative();final EglOwnerLoop<Scene3DOwnerRouteHostTest.TestSurface> loop=new EglOwnerLoop<>(new Scene3DOwnerRouteHostTest.HostBackend(),2);
        final Scene3DManualSession<Scene3DOwnerRouteHostTest.TestSurface> scene=new Scene3DManualSession<>(new Scene3DRoute(n),loop,main,cpu);
        final Scene3DManualSession.Visit visit=scene.claim(()->{});
        final SurfaceLease<Scene3DOwnerRouteHostTest.TestSurface> lease;
        final Schedule s=new Schedule();final Scene3DInteractiveTicker ticker;long uiNow;int refresh,clockReads;long wall,cpuTime;
        final OwnedEglPerfWindow.Clock clock=new OwnedEglPerfWindow.Clock(){
            public long wallNs(){ok(loop.onOwnerThread(),"measurement owner wall only");clockReads++;return wall+=10;}
            public long threadCpuNs(){ok(loop.onOwnerThread(),"measurement owner CPU only");clockReads++;return cpuTime+=3;}
        };
        H()throws Exception{
            scene.foreground(visit,true);ok(scene.open(visit),"explicit original CPU");main.until(()->!scene.pending(visit));
            Size z=new Size(160,120);lease=loop.availableSurface(new Scene3DOwnerRouteHostTest.TestSurface(false,0),z);ok(scene.attach(visit,lease),"exact actual EGL attach");main.until(()->!scene.pending(visit));
            ticker=new Scene3DInteractiveTicker(s,s,target->{Scene3DManualSession.Interactive tok=scene.beginInteractive(visit);return tok==null?null:new Scene3DInteractive.ManualDriver<>(scene,tok);},()->{refresh++;scene.diagnosticsTick(visit);});
            ok(scene.currentGl(visit)&&scene.diagnosticsReport(visit)==null&&!scene.canArmDiagnostics(visit)&&!scene.armDiagnostics(visit,()->uiNow,clock)&&clockReads==0,"no automatic collection before actual run");
        }
        void begin(){ok(ticker.start(Target.HZ30),"explicit interactive run");ok(!scene.canArmDiagnostics(visit)&&!scene.armDiagnostics(visit,()->uiNow,clock),"same-run warmup required");tick();ok(ticker.stats().accepted==1&&scene.canArmDiagnostics(visit),"actual warmup UI receipt and idle");}
        void tick(){s.tick();main.until(()->!ticker.busy()&&!scene.pending(visit));}
        void measure(){int c=n.cmds,i=n.infos,p=s.posts;ok(scene.armDiagnostics(visit,()->uiNow,clock),"explicit arm exact current warmup");ok(!scene.armDiagnostics(visit,()->uiNow,clock)&&scene.hasDiagnostics(visit)&&scene.diagnosticsReport(visit)==null,"one diagnostic with no raw before seal");ok(n.cmds==c&&n.infos==i&&s.posts==p,"arm creates no native query/dispatch/timer");}
        void motion(){ok(ticker.move(0,.4f),"ordinary movement");}
        void six(){motion();for(int j=0;j<6;j++){uiNow+=33_333_333L;tick();ok(ticker.running(),"actual ordinary run remains current");}}
        void stop(){ticker.stop(Stop.USER);ok(!ticker.running()&&!scene.hasDiagnostics(visit)&&scene.diagnosticsReport(visit)==null&&!scene.canArmDiagnostics(visit),"stop clears all diagnostics");}
        void close(){ticker.stop(Stop.LIFECYCLE);scene.foreground(visit,false);scene.onRevoking(lease);loop.beginRevoke(lease);Retirement proof=loop.revokeAndDrain(lease);ok(proof.clean(),"actual strict retirement");scene.onRetired(lease,proof);main.until(()->!scene.pending(visit)&&!ticker.busy());ok(scene.diagnosticsReport(visit)==null,"retirement no report");
            scene.foreground(visit,true);ok(scene.closeCpu(visit),"explicit CPU close");main.until(()->!scene.pending(visit));scene.foreground(visit,false);ok(scene.detach(visit)&&scene.cleanNoLease()&&loop.shutdownClean(3000),"exact closed visit/owner");cpu.shutdown();}
    }
    static String success()throws Exception{
        H h=new H();h.begin();int c=h.n.cmds,i=h.n.infos,p=h.s.posts;h.measure();h.six();
        String report=h.scene.diagnosticsReport(h.visit);has(report,"\"status\":\"ok\"");has(report,"\"accepted_swaps\":6");has(report,"\"distinct_source_fronts\":6");
        int ops=h.n.cmds-c;has(report,"\"successful_operations\":"+ops+",");
        ok(h.n.infos-i==ops*2&&h.s.posts-p==6&&h.ticker.stats().accepted==7&&h.clockReads==2+ops*6,"only existing owner commands/Info/ticker posts; actual accepted swaps");
        // This is a sealed historical window, not a promise of current frame.
        // Another ordinary accepted swap cannot append or change its metrics.
        h.tick();ok(h.scene.diagnosticsReport(h.visit)==report&&h.ticker.stats().accepted==8&&h.clockReads==2+ops*6,"same current run keeps immutable history, no more measurement");valid++;
        h.stop();ok(h.scene.diagnosticsReport(h.visit)==null,"stop removes preview/copy authority");h.begin();ok(!h.scene.hasDiagnostics(h.visit),"new run no implicit measurement");h.measure();ok(h.scene.abortDiagnostics(h.visit)&&!h.scene.hasDiagnostics(h.visit)&&h.scene.diagnosticsReport(h.visit)==null,"explicit abort clears armed window");invalid++;
        h.close();Scene3DManualSession.Visit next=h.scene.claim(()->{});ok(next!=null&&next!=h.visit&&h.scene.diagnosticsReport(h.visit)==null&&
            !h.scene.abortDiagnostics(h.visit)&&h.scene.diagnosticsReport(next)==null&&h.scene.detach(next),"old/new exact visit can never read old local history");return report;
    }
    static void readyThenFault()throws Exception{
        H h=new H();h.begin();h.measure();h.six();ok(h.scene.diagnosticsReport(h.visit)!=null,"sealed historical report available during same current run");
        int clocks=h.clockReads;h.n.failSwap=true;h.s.tick();h.main.until(()->!h.ticker.busy()&&!h.scene.pending(h.visit));
        ok(!h.ticker.running()&&h.scene.diagnosticsReport(h.visit)==null&&!h.scene.hasDiagnostics(h.visit)&&h.clockReads==clocks,"actual subsequent EGL fault erases sealed history; no restarted measurement");
        invalid++;h.close();
    }
    static void timeout()throws Exception{
        H h=new H();h.begin();h.measure();int cmds=h.n.cmds,infos=h.n.infos,posts=h.s.posts;h.uiNow=10_000_000_000L;h.scene.diagnosticsTick(h.visit);
        ok(!h.scene.hasDiagnostics(h.visit)&&h.scene.diagnosticsReport(h.visit)==null&&h.clockReads==0&&h.n.cmds==cmds&&h.n.infos==infos&&h.s.posts==posts,"armed idle exact deadline: no forced frame or timer");invalid++;
        h.close();
    }
    static void lateDeadline()throws Exception{
        H h=new H();h.begin();h.measure();h.motion();for(int j=0;j<5;j++){h.tick();ok(h.scene.hasDiagnostics(h.visit)&&h.scene.diagnosticsReport(h.visit)==null,"below target no report");}
        h.n.gate(PRESENT_DEFAULT);h.s.tick();h.main.until(()->h.n.entered.getCount()==0); // async STEP/DRAW main completions before held real Present
        h.uiNow=10_000_000_000L;h.n.go();h.main.until(()->!h.ticker.busy()&&!h.scene.pending(h.visit));
        ok(h.ticker.stats().accepted==7&&!h.scene.hasDiagnostics(h.visit)&&h.scene.diagnosticsReport(h.visit)==null,"final actual accepted receipt after arm deadline cannot publish");invalid++;h.close();
    }
    static void pauseDuringAccepted()throws Exception{
        H h=new H();h.begin();h.measure();h.motion();for(int j=0;j<5;j++)h.tick();h.n.gate(PRESENT_DEFAULT);h.s.tick();h.main.until(()->h.n.entered.getCount()==0);
        int presents=h.n.presents;h.ticker.stop(Stop.LIFECYCLE);h.scene.foreground(h.visit,false);h.scene.onRevoking(h.lease);ok(h.loop.beginRevoke(h.lease),"actual revoke before late raw receipt");
        ok(h.scene.diagnosticsReport(h.visit)==null&&!h.scene.hasDiagnostics(h.visit),"paused immediately no local report");h.n.go();Retirement r=h.loop.revokeAndDrain(h.lease);ok(r.clean(),"actual old context retired");h.scene.onRetired(h.lease,r);h.main.until(()->!h.ticker.busy()&&!h.scene.pending(h.visit));
        ok(h.n.presents==presents&&!h.scene.hasDiagnostics(h.visit)&&h.scene.diagnosticsReport(h.visit)==null,"late actual effect cannot revive report or draw/present");invalid++;h.close();
    }
    static void busyAndFault()throws Exception{
        H h=new H();h.begin();h.motion();h.n.gate(STEP);h.s.tick();ok(h.n.entered.await(10,TimeUnit.SECONDS),"actual busy step");
        ok(!h.scene.canArmDiagnostics(h.visit)&&!h.scene.armDiagnostics(h.visit,()->h.uiNow,h.clock)&&h.clockReads==0,"busy arm no measurement");h.n.go();h.main.until(()->!h.ticker.busy()&&!h.scene.pending(h.visit));
        ok(!h.scene.armDiagnostics(h.visit,()->Long.MAX_VALUE,h.clock)&&!h.scene.armDiagnostics(h.visit,()->-1,h.clock),"invalid UI wall clock refused before arm");
        h.measure();h.n.failSwap=true;h.s.tick();h.main.until(()->!h.ticker.busy()&&!h.scene.pending(h.visit));
        ok(!h.ticker.running()&&!h.scene.hasDiagnostics(h.visit)&&h.scene.diagnosticsReport(h.visit)==null,"actual EGL fault clears active diagnostic");invalid++;h.close();
    }
    static void clockRegression()throws Exception{
        H h=new H();h.begin();h.uiNow=123;h.measure();h.uiNow=122;h.scene.diagnosticsTick(h.visit);
        ok(!h.scene.hasDiagnostics(h.visit)&&h.scene.diagnosticsReport(h.visit)==null&&h.clockReads==0,"UI monotonic regression fail closed");invalid++;h.close();
    }
    public static void main(String[]args)throws Exception{
        String report=success();readyThenFault();timeout();lateDeadline();pauseDuringAccepted();busyAndFault();clockRegression();
        System.out.println("{\"type\":\"actual_interactive_controlled_clocks\",\"report\":"+report+"}");
        System.out.println("{\"type\":\"end\",\"status\":\"ok\",\"checks\":"+checks+",\"valid_windows\":"+valid+",\"invalid_or_aborted\":"+invalid+"}");
    }
}
