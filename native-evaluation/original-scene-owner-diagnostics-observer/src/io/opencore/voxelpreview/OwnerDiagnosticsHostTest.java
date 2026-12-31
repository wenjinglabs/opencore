// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;
import static io.opencore.voxelpreview.Scene3DPresentHostEgl.*;

/** Actual pbuffer JNI, exact generated owner scheduler + existing one-use UI
 * route receipt. Independent actual EGL current query, no Android display.
 */
final class OwnerDiagnosticsHostTest {
    static int checks,invalid,accepted,uiTakes,armed;
    static synchronized void ok(boolean x,String m){checks++;if(!x)throw new AssertionError(m);}
    static void has(String s,String p){ok(s!=null&&s.contains(p),"missing "+p);}
    static <T>T waitFor(CompletableFuture<T> f)throws Exception{return f.get(15,TimeUnit.SECONDS);}
    static void invalid(String s,String reason){
        has(s,"\"status\":\"invalid\"");has(s,"\"reason\":\""+reason+"\"");
        for(String p:new String[]{"window_wall_ns","successful_operations","\"accepted_swaps\":","distinct_source_fronts","timing\":","named_bytes","render_profile"})
            ok(!s.contains(p),"invalid no partial "+p);
        invalid++;
    }
    static final class Backend implements EglOwnerLoop.Backend<Object>{
        Thread owner;H handle;boolean live;int currentCalls,creates,destroys;
        volatile int holdAt=-1,failAt=-1;volatile CountDownLatch held,go;
        static final class H implements EglHandle{final Object token;final Size size;H(Object t,Size s){token=t;size=s;}}
        void owner(){if(owner==null)owner=Thread.currentThread();ok(owner==Thread.currentThread(),"exact owned Java thread");}
        public Creation create(Object s,Size z){owner();ok(!live&&handle==null,"no duplicate actual EGL");if(!Scene3DPresentHostEgl.create(false,z.width,z.height))return Creation.uncertain("actual pbuffer creation failed");
            live=true;creates++;handle=new H(s,z);return Creation.ready(handle);}
        public boolean current(EglHandle h,Object s,Size z){owner();int n=++currentCalls;
            int[] a=SurfaceProbe.query();boolean exact=live&&h==handle&&handle.token==s&&z.equals(handle.size)&&a!=null&&a[0]==1&&a[1]==z.width&&a[2]==z.height&&a[5]==z.width&&a[6]==z.height&&a[3]==a[9]&&a[4]==0x3084;
            if(n==holdAt){held.countDown();try{ok(go.await(10,TimeUnit.SECONDS),"postcheck held bounded");}catch(InterruptedException e){Thread.currentThread().interrupt();throw new AssertionError(e);}}
            return exact&&n!=failAt; // deliberate synthetic postcheck denial only when selected by test
        }
        public Teardown destroy(EglHandle h){owner();ok(live&&h==handle,"destroy exact actual owner EGL");boolean result=Scene3DPresentHostEgl.destroy();ok(result&&SurfaceProbe.query()==null,"actual no context/surface");live=false;handle=null;destroys++;return Teardown.proved();}
        void holdNextPostcheck(){held=new CountDownLatch(1);go=new CountDownLatch(1);holdAt=currentCalls+2;}
    }
    static final class Native implements Scene3DRoute.Native {
        final Scene3DPresentJniAdapter real=new Scene3DPresentJniAdapter();
        volatile int commands,infos,presents,defaultRetires,injectKind=-1;
        public long open(OpenSpec o){return real.open(o);}
        public int create(long s,long g,int w,int h){return real.create(s,g,w,h);}
        public long command(long s,long g,Scene3DPresentInfo before,Action a){
            commands++;if(a.kind==PRESENT_DEFAULT)presents++;if(a.kind==DEFAULT_RETIRE)defaultRetires++;
            if(a.kind==PRESENT_DEFAULT&&injectKind>=0){int k=injectKind;injectKind=-1;ok(inject(s,g,before.routeSerial(),k)==0,"actual EGL fault hook");}
            return real.command(s,g,before,a);
        }
        public int release(long s,long g){return real.release(s,g);}
        public int knownLost(long s,long g){return real.knownLost(s,g);}
        public int close(long s,long rev){return real.close(s,rev);}
        public long[] info(long s){infos++;return real.info(s);}
    }
    static final class Clock implements OwnedEglPerfWindow.Clock{
        final EglOwnerLoop<?> l;final ThreadMXBean bean=ManagementFactory.getThreadMXBean();
        final boolean fake;volatile int calls;long wall=-1000,cpu;
        Clock(EglOwnerLoop<?> l,boolean f){this.l=l;fake=f;ok(bean.isCurrentThreadCpuTimeSupported(),"owner thread CPU available");if(!bean.isThreadCpuTimeEnabled())bean.setThreadCpuTimeEnabled(true);}
        public long wallNs(){ok(l.onOwnerThread(),"wall clock only exact EGL owner");calls++;if(fake){wall+=10;return wall;}return System.nanoTime();}
        public long threadCpuNs(){ok(l.onOwnerThread(),"CPU clock only exact EGL owner");calls++;if(fake){cpu+=3;return cpu;}return bean.getCurrentThreadCpuTime();}
    }
    static final class H {
        final Native nativePort=new Native();final Scene3DRoute route=new Scene3DRoute(nativePort);
        final Backend backend=new Backend();final EglOwnerLoop<Object> loop=new EglOwnerLoop<>(backend,1);
        final Object actual=new Object(),visit=new Object();final SurfaceLease<Object> lease;final SurfaceScope surface;
        final Scene3DOwnerRoutePort<Object> port;final OwnerToken owner;
        Completion warm;
        H(int profile)throws Exception{
            route.foreground(true);OpenTicket open=route.prepareOpen(new OpenSpec(41,0,0,0,19.2f,14.001f,28,profile));
            ok(open!=null&&route.openWorker(open)>0,"actual CPU open");
            lease=loop.availableSurface(actual,new Size(160,120));surface=route.selectSurface(160,120);AttachTicket t=route.prepareAttach(surface);
            ok(lease!=null&&surface!=null&&t!=null,"exact actual selected lease");
            port=new Scene3DOwnerRoutePort<>(route,loop,lease,surface,t);
            AttachOutcome a=waitFor(loop.attach(lease,port));ok(a.state==AttachState.ATTACHED&&loop.currentOwner(a.owner),"actual owner attached");owner=a.owner;
            ok(run(Action.simple(DEFAULT_ACQUIRE)).status>0,"actual route acquire");warmup();
        }
        Completion run(Action a)throws Exception{
            Command c=route.prepare(a);ok(c!=null,"actual exact queued "+a.kind);CommandResult<Scene3DOwnerRoutePort.Reply> r=waitFor(loop.command(owner,port.command(c)));
            ok(r.state==CommandState.RESULT&&r.value!=null&&r.value.command==c,"actual one result");
            Completion q=port.takeForUi(loop,owner,c,r);ok(q!=null,"UI consumes exact one-use receipt");uiTakes++;
            ok(port.takeForUi(loop,owner,c,r)==null,"no second UI consumption");if(a.kind==PRESENT_DEFAULT&&q.status==0)accepted++;
            return q;
        }
        void warmup()throws Exception{
            ok(run(Action.simple(DRAW)).status==0,"warm actual complete draw");warm=run(Action.simple(PRESENT_DEFAULT));
            ok(warm.status==0&&route.hasFreshAcceptedSwap(),"warm actual accepted and UI consumed");
        }
        OwnedRouteDiagnostics<Object> arm(int target,int max,Clock clock){
            OwnedRouteDiagnostics<Object> d=port.armDiagnostics(owner,visit,warm,new OwnedEglPerfWindow.Config(target,max,120_000_000_000L),clock);
            ok(d!=null,"explicit diagnostics after exact warm-up");armed++;
            ok(port.armDiagnostics(owner,visit,warm,new OwnedEglPerfWindow.Config(target,max,120_000_000_000L),clock)==null,"no duplicate active observer");return d;
        }
        void close()throws Exception{
            port.revokeLease(lease);route.foreground(false);Retirement r=loop.revokeAndDrain(lease);
            ok(r.clean()&&backend.creates==backend.destroys&&route.ownerContext()==null,"actual owned context+native retired");
            ok(loop.canDispose()&&loop.shutdownClean(3000),"owner thread clean exit");
            route.foreground(true);CpuTicket c=route.prepareClose();ok(c!=null&&route.executeCpu(c)==0&&route.takeCpuCompletion(c).status==0,"explicit CPU close");
        }
    }
    static String real(int profile,boolean fakeClock)throws Exception{
        H h=new H(profile);Clock c=new Clock(h.loop,fakeClock);
        OwnedRouteDiagnostics<Object> d=h.arm(6,32,c);int beforeCommands=h.nativePort.commands,beforeInfos=h.nativePort.infos;
        Command last=null;CommandResult<Scene3DOwnerRoutePort.Reply> lastResult=null;Completion lastTaken=null;
        for(int i=0;i<4;i++){
            ok(h.run(Action.step(.016f,.2f,.1f,false)).status==0,"actual step");
            if(i==0)ok(h.run(Action.look(.01f,0)).status==0,"actual look");
            if(i==2)ok(h.run(Action.step(.016f,0,0,true)).status==0,"actual jump");
            ok(h.run(Action.simple(DRAW)).status==0,"actual fresh draw");
            for(int j=0;j<(i%2==0?2:1);j++){
                Command x=h.route.prepare(Action.simple(PRESENT_DEFAULT));ok(x!=null,"actual measured explicit present");
                int old=h.nativePort.commands;CompletableFuture<CommandResult<Scene3DOwnerRoutePort.Reply>> f=h.loop.command(h.owner,h.port.command(x));
                CommandResult<Scene3DOwnerRoutePort.Reply> r=waitFor(f);
                ok(r.state==CommandState.RESULT&&r.value!=null&&r.value.completion!=null&&r.value.completion.status==0&&h.nativePort.commands==old+1,"exact one native dispatch");
                // Intentionally completed-before-registration continuation
                // runs on the calling UI thread; measurement MUST already
                // be sealed on owner before this arbitrary callback.
                AtomicReference<Thread> continuation=new AtomicReference<>();
                f.thenAccept(q->continuation.set(Thread.currentThread())).join();
                ok(continuation.get()==Thread.currentThread(),"late inline future continuation is UI, not owner");
                if(i==3&&j==0){ok(d.sealed(),"sealed inside final owner hook before Future result");
                    ok(d.takeForUi(h.visit,true,h.owner,x,r,r.value.completion)==null,"raw completion cannot bypass actual one-use UI take");
                    last=x;lastResult=r;
                }
                Completion q=h.port.takeForUi(h.loop,h.owner,x,r);ok(q!=null&&q.status==0&&h.route.hasFreshAcceptedSwap(),"existing UI still consumes once");uiTakes++;accepted++;
                ok(h.port.takeForUi(h.loop,h.owner,x,r)==null,"observer never consumed a second route receipt");
                if(i==3&&j==0)lastTaken=q;
            }
        }
        ok(h.nativePort.commands-beforeCommands==16,"no extra native commands");
        ok(h.nativePort.infos-beforeInfos==32,"no extra native Info calls");
        ok(d.sealed()&&last!=null&&lastResult!=null&&lastTaken!=null,"exact final owner sealed record");
        ok(d.takeForUi(new Object(),true,h.owner,last,lastResult,lastTaken)==null,"foreign visit cannot publish");
        ok(d.takeForUi(h.visit,false,h.owner,last,lastResult,lastTaken)==null,"stale UI visit cannot publish");
        String report=d.takeForUi(h.visit,true,h.owner,last,lastResult,lastTaken);
        has(report,"\"status\":\"ok\"");has(report,"\"successful_operations\":16");has(report,"\"accepted_swaps\":6");has(report,"\"distinct_source_fronts\":4");
        ok(d.takeForUi(h.visit,true,h.owner,last,lastResult,lastTaken)==null,"sealed report one manual take");
        // 2 start clocks + 6 per op (begin, stop, final confirm).
        ok(c.calls==2+16*6,"exact clocks only on existing owner operations");
        ok(h.port.clearDiagnostics(d,h.visit),"explicit close observer");h.close();return report;
    }
    static String late()throws Exception{
        H h=new H(0);Clock clk=new Clock(h.loop,true);OwnedRouteDiagnostics<Object> d=h.arm(1,4,clk);
        Command cmd=h.route.prepare(Action.simple(PRESENT_DEFAULT));ok(cmd!=null,"actual pending measured swap");
        long old=h.route.authoritative().swapsAccepted();h.backend.holdNextPostcheck();
        CompletableFuture<CommandResult<Scene3DOwnerRoutePort.Reply>> f=h.loop.command(h.owner,h.port.command(cmd));
        ok(h.backend.held.await(10,TimeUnit.SECONDS)&&h.route.authoritative().swapsAccepted()==old+1&&!d.sealed(),"raw actual native accepted before final EGL check");
        ok(h.port.revokeDiagnosticsVisit(h.visit),"pause/visit revokes measurement before actual final ack");
        h.port.revokeLease(h.lease);h.route.foreground(false);ok(h.loop.beginRevoke(h.lease),"actual owner stop");
        h.backend.go.countDown();CommandResult<Scene3DOwnerRoutePort.Reply> r=waitFor(f);
        ok(r.state==CommandState.STALE_AFTER_EXECUTION&&h.port.takeForUi(h.loop,h.owner,cmd,r)==null,"actual stale result never UI success");
        ok(d.rejected()&&!d.sealed(),"late accepted native result not timed");
        ok(d.takeInvalidForUi(new Object(),true)==null,"stale visit no invalid publication");
        String json=d.takeInvalidForUi(h.visit,true);invalid(json,"scope_revoked");h.close();return json;
    }
    static String queuedRefusal()throws Exception{
        H h=new H(0);Clock clk=new Clock(h.loop,true);OwnedRouteDiagnostics<Object> d=h.arm(2,4,clk);
        int before=h.nativePort.commands,reads=h.nativePort.infos;
        // Synthetic nonnative owner task holds worker + one existing queued
        // no-op: queue cap remains one. Observed route command must refuse
        // without extra queue, clocks, native commands or hidden retry.
        CountDownLatch entered=new CountDownLatch(1),resume=new CountDownLatch(1);
        CompletableFuture<CommandResult<Integer>> blocker=h.loop.command(h.owner,()->{entered.countDown();try{ok(resume.await(10,TimeUnit.SECONDS),"fake bounded queue blocker");}catch(InterruptedException e){Thread.currentThread().interrupt();throw new AssertionError(e);}return CommandReply.keep(1);});
        ok(entered.await(10,TimeUnit.SECONDS),"one actual owner task in progress");
        CompletableFuture<CommandResult<Integer>> queued=h.loop.command(h.owner,()->CommandReply.keep(2));
        Command c=h.route.prepare(Action.simple(PRESENT_DEFAULT));ok(c!=null,"observed route command prepared");
        CommandResult<Scene3DOwnerRoutePort.Reply> r=waitFor(h.loop.command(h.owner,h.port.command(c)));
        ok(r.state==CommandState.REFUSED_BEFORE_EXECUTION,"existing queue cap1 unchanged");h.port.discardResult(c,r);
        ok(h.nativePort.commands==before&&h.nativePort.infos==reads&&clk.calls==0,"no extra native/info/clocks on refused queue");
        resume.countDown();ok(waitFor(blocker).value==1&&waitFor(queued).value==2,"original queue still executes exactly two admitted tasks");
        String json=d.takeInvalidForUi(h.visit,true);invalid(json,"owner_delivery");h.close();return json;
    }
    static String fault()throws Exception{
        H h=new H(0);Clock clk=new Clock(h.loop,true);OwnedRouteDiagnostics<Object> d=h.arm(2,4,clk);
        long before=h.route.authoritative().swapsAccepted();h.nativePort.injectKind=2;
        Command c=h.route.prepare(Action.simple(PRESENT_DEFAULT));CommandResult<Scene3DOwnerRoutePort.Reply> r=waitFor(h.loop.command(h.owner,h.port.command(c)));
        ok(r.state==CommandState.RESULT&&r.value.completion!=null&&r.value.completion.status==-13&&h.port.takeForUi(h.loop,h.owner,c,r)==null,"actual EGL failed swap no UI");
        ok(!h.loop.currentOwner(h.owner)&&d.rejected()&&!d.sealed(),"unknown retirement not success observer");
        String json=d.takeInvalidForUi(h.visit,true);invalid(json,"native_status");h.close();return json;
    }
    static String revokedBefore()throws Exception{
        H h=new H(0);Clock clk=new Clock(h.loop,true);OwnedRouteDiagnostics<Object> d=h.arm(2,16,clk);
        ok(!h.port.revokeDiagnosticsVisit(new Object()),"foreign visit cannot revoke measurement");
        ok(h.port.revokeDiagnosticsVisit(h.visit)&&clk.calls==0,"pause before any operation no owner clock");
        String json=d.takeInvalidForUi(h.visit,true);invalid(json,"scope_revoked");h.close();return json;
    }
    static String extraBeforeSeal()throws Exception{
        H h=new H(0);Clock clk=new Clock(h.loop,true);OwnedRouteDiagnostics<Object> d=h.arm(2,8,clk);
        // A real non-measured operation in the active stable window refuses
        // diagnostics but still goes through unchanged route authority.
        Command c=h.route.prepare(Action.shift(1,0,0));ok(c!=null,"actual explicit unsupported shift");
        CommandResult<Scene3DOwnerRoutePort.Reply> r=waitFor(h.loop.command(h.owner,h.port.command(c)));
        Completion q=h.port.takeForUi(h.loop,h.owner,c,r);ok(q!=null&&q.status>0&&h.route.authoritative().pending(),"diagnostics does not veto user shift");
        String json=d.takeInvalidForUi(h.visit,true);invalid(json,"operation_kind");
        ok(h.run(Action.simple(CANCEL)).status==0,"explicit actual cancellation");h.close();return json;
    }
    static String postcheckDenial()throws Exception{
        H h=new H(0);Clock clk=new Clock(h.loop,true);OwnedRouteDiagnostics<Object> d=h.arm(1,4,clk);
        // Deliberately deny scheduler's post-EGL check for an otherwise
        // actual accepted native call. No UI revoke beforehand: isolates
        // dependence on final owner RESULT, not just scope callback.
        h.backend.failAt=h.backend.currentCalls+2;
        Command c=h.route.prepare(Action.simple(PRESENT_DEFAULT));ok(c!=null,"actual prepared native swap before synthetic postcheck denial");
        int calls=h.nativePort.commands;CommandResult<Scene3DOwnerRoutePort.Reply> result=waitFor(h.loop.command(h.owner,h.port.command(c)));
        ok(h.nativePort.commands==calls+1&&result.state==CommandState.STALE_AFTER_EXECUTION&&h.port.takeForUi(h.loop,h.owner,c,result)==null,"postcheck denial no actual UI receipt");
        ok(d.rejected()&&!d.sealed(),"no final RESULT no seal");
        String report=d.takeInvalidForUi(h.visit,true);invalid(report,"owner_delivery");h.close();return report;
    }
    static String afterSealPause()throws Exception{
        H h=new H(0);Clock clk=new Clock(h.loop,true);OwnedRouteDiagnostics<Object> d=h.arm(1,4,clk);
        Command c=h.route.prepare(Action.simple(PRESENT_DEFAULT));CommandResult<Scene3DOwnerRoutePort.Reply> result=waitFor(h.loop.command(h.owner,h.port.command(c)));
        Completion q=h.port.takeForUi(h.loop,h.owner,c,result);
        ok(q!=null&&q.status==0&&d.sealed(),"actual owner sealed before UI takes ordinary receipt");uiTakes++;accepted++;
        ok(h.port.revokeDiagnosticsVisit(h.visit),"pause before manual result publication");
        ok(d.takeForUi(h.visit,true,h.owner,c,result,q)==null,"undelivered metrics suppressed after seal by pause");
        String report=d.takeInvalidForUi(h.visit,true);invalid(report,"scope_revoked");h.close();return report;
    }
    static String canceledQueued()throws Exception{
        H h=new H(0);Clock clk=new Clock(h.loop,true);OwnedRouteDiagnostics<Object> d=h.arm(1,4,clk);
        CountDownLatch entered=new CountDownLatch(1),resume=new CountDownLatch(1);
        CompletableFuture<CommandResult<Integer>> blocker=h.loop.command(h.owner,()->{entered.countDown();try{ok(resume.await(10,TimeUnit.SECONDS),"actual owner queue blocker");}catch(InterruptedException e){Thread.currentThread().interrupt();throw new AssertionError(e);}return CommandReply.keep(1);});
        ok(entered.await(10,TimeUnit.SECONDS),"owner live before queue cancel");
        Command c=h.route.prepare(Action.simple(PRESENT_DEFAULT));ok(c!=null,"measurement queued but not executing");int calls=h.nativePort.commands,reads=h.nativePort.infos;
        CompletableFuture<CommandResult<Scene3DOwnerRoutePort.Reply>> f=h.loop.command(h.owner,h.port.command(c));
        ok(!f.isDone(),"one admitted existing queued command");
        CompletableFuture<Retirement> retire=h.loop.release(h.owner);CommandResult<Scene3DOwnerRoutePort.Reply> refused=waitFor(f);
        ok(refused.state==CommandState.REFUSED_BEFORE_EXECUTION,"queue cancellation never executes");
        h.port.discardResult(c,refused);
        ok(h.nativePort.commands==calls&&h.nativePort.infos==reads&&clk.calls==0,"queued cancellation no native/info/clock");
        String report=d.takeInvalidForUi(h.visit,true);invalid(report,"owner_delivery");
        resume.countDown();ok(waitFor(blocker).state==CommandState.STALE_AFTER_EXECUTION&&waitFor(retire).clean(),"only actual owner releases after blocker");
        h.close();return report;
    }
    static String clockFailure()throws Exception{
        H h=new H(0);OwnedEglPerfWindow.Clock broken=new OwnedEglPerfWindow.Clock(){
            public long wallNs(){ok(h.loop.onOwnerThread(),"broken clock only on owner");throw new IllegalStateException("synthetic unavailable clock");}
            public long threadCpuNs(){throw new AssertionError("unreachable after clock failure");}
        };
        OwnedRouteDiagnostics<Object> d=h.port.armDiagnostics(h.owner,h.visit,h.warm,new OwnedEglPerfWindow.Config(1,4,1000000000L),broken);
        ok(d!=null,"explicit unavailable-clock measurement");armed++;int before=h.nativePort.commands,infos=h.nativePort.infos;
        // Instrumentation cannot veto the legitimate user command or
        // consume its UI receipt even when its clock throws.
        Completion q=h.run(Action.simple(PRESENT_DEFAULT));ok(q.status==0&&h.route.hasFreshAcceptedSwap(),"actual user present unaffected by failed clock");
        ok(h.nativePort.commands-before==1&&h.nativePort.infos-infos==2,"no extra native/info on failed instrumentation");
        String json=d.takeInvalidForUi(h.visit,true);invalid(json,"clock");h.close();return json;
    }
    static String stopDuringPrehook()throws Exception{
        H h=new H(0);CountDownLatch entered=new CountDownLatch(1),resume=new CountDownLatch(1);
        OwnedEglPerfWindow.Clock c=new OwnedEglPerfWindow.Clock(){
            long wall,cpu;boolean first=true;
            public long wallNs(){
                ok(h.loop.onOwnerThread(),"synthetic held prehook exact owner");
                if(first){first=false;entered.countDown();try{ok(resume.await(10,TimeUnit.SECONDS),"bounded synthetic prehook");}catch(InterruptedException e){Thread.currentThread().interrupt();throw new AssertionError(e);}}
                return wall+=10;
            }
            public long threadCpuNs(){ok(h.loop.onOwnerThread(),"controlled prehook CPU exact owner");return cpu+=3;}
        };
        OwnedRouteDiagnostics<Object> d=h.port.armDiagnostics(h.owner,h.visit,h.warm,new OwnedEglPerfWindow.Config(1,4,1000000000L),c);
        ok(d!=null,"one explicit prehook measurement");armed++;
        Command cmd=h.route.prepare(Action.simple(PRESENT_DEFAULT));ok(cmd!=null,"exact prepared measured Present");
        int calls=h.nativePort.commands,presents=h.nativePort.presents,retires=h.nativePort.defaultRetires;
        CompletableFuture<CommandResult<Scene3DOwnerRoutePort.Reply>> f=h.loop.command(h.owner,h.port.command(cmd));
        ok(entered.await(10,TimeUnit.SECONDS),"measurement hook in progress before actual dispatch");
        // Actual scheduler stop during purely synthetic clock pause; no
        // extra native authorization may slip through observer seam.
        CompletableFuture<Retirement> retired=h.loop.release(h.owner);resume.countDown();
        CommandResult<Scene3DOwnerRoutePort.Reply> r=waitFor(f);ok(r.state==CommandState.REFUSED_BEFORE_EXECUTION,"rechecked exact owner after prehook stop");
        // The real owner may already be dispatching DEFAULT_RETIRE after
        // completing the refused Present future. Only the actual requested
        // operation must be absent here; do not mistake cleanup for a Present.
        ok(h.nativePort.presents==presents&&h.port.takeForUi(h.loop,h.owner,cmd,r)==null,"zero measured Present dispatch and no UI receipt after prehook stop");
        h.port.discardResult(cmd,r);String report=d.takeInvalidForUi(h.visit,true);invalid(report,"owner_delivery");
        ok(waitFor(retired).clean(),"actual old owner ultimately retired");
        ok(h.nativePort.presents==presents&&h.nativePort.defaultRetires==retires+1&&h.nativePort.commands==calls+1,"only exact original DEFAULT_RETIRE dispatch, no skipped Present even after cleanup");
        h.close();return report;
    }
    public static void main(String[]args)throws Exception{
        String high=real(0,false),low=real(1,true),stale=late(),queue=queuedRefusal(),fault=fault(),pause=revokedBefore(),other=extraBeforeSeal(),post=postcheckDenial(),afterSeal=afterSealPause(),cancel=canceledQueued(),badClock=clockFailure(),prehook=stopDuringPrehook();
        System.out.println("{\"type\":\"actual_owner_profile0_real_clocks\",\"report\":"+high+"}");
        System.out.println("{\"type\":\"actual_owner_profile1_controlled_clocks\",\"report\":"+low+"}");
        System.out.println("{\"type\":\"actual_accepted_then_stale_postcheck\",\"report\":"+stale+"}");
        System.out.println("{\"type\":\"existing_queue_cap_refusal\",\"report\":"+queue+"}");
        System.out.println("{\"type\":\"actual_egl_fault\",\"report\":"+fault+"}");
        System.out.println("{\"type\":\"pause_before_owner_call\",\"report\":"+pause+"}");
        System.out.println("{\"type\":\"actual_unsupported_shift\",\"report\":"+other+"}");
        System.out.println("{\"type\":\"actual_native_then_synthetic_postcheck_denial\",\"report\":"+post+"}");
        System.out.println("{\"type\":\"actual_pause_after_seal_before_ui_publication\",\"report\":"+afterSeal+"}");
        System.out.println("{\"type\":\"existing_queued_cancel_before_execution\",\"report\":"+cancel+"}");
        System.out.println("{\"type\":\"failed_clock_does_not_veto_actual_command\",\"report\":"+badClock+"}");
        System.out.println("{\"type\":\"actual_owner_stop_during_synthetic_prehook\",\"report\":"+prehook+"}");
        System.out.println("{\"type\":\"end\",\"status\":\"ok\",\"checks\":"+checks+",\"invalid_windows\":"+invalid+",\"explicit_armed_windows\":"+armed+",\"actual_ui_receipts_taken\":"+uiTakes+",\"actual_ui_accepted_swaps\":"+accepted+"}");
    }
}
