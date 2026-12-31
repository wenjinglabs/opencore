package io.opencore.voxelpreview;

import java.util.Arrays;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;

/** Real host pbuffer owner-thread integration; no Android window/display.
 * Uses existing test EGL helpers, no extra JNI or native mutations outside
 * route except exact host test pixel/fault injection.
 */
final class Scene3DOwnerRouteHostTest {
    static int checks,creates,destroys,draws,swaps,pixels;
    static synchronized void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why+" at "+checks);}
    static <T>T await(CompletableFuture<T> f)throws Exception{return f.get(20,TimeUnit.SECONDS);}
    static final class TestSurface {final boolean depth;final int widthOffset;TestSurface(boolean depth,int w){this.depth=depth;widthOffset=w;}}
    static final class HostBackend implements EglOwnerLoop.Backend<TestSurface> {
        Thread owner;Handle handle;boolean live,destroyed;
        CountDownLatch createdGate,resumeCreate;
        final class Handle implements EglHandle {final TestSurface surface;final Size size;Handle(TestSurface s,Size z){surface=s;size=z;}}
        void owner(){if(owner==null)owner=Thread.currentThread();ok(Thread.currentThread()==owner,"exact actual host EGL owner thread");}
        public Creation create(TestSurface s,Size z){
            owner();ok(!live&&handle==null,"only one actual EGL pbuffer");
            if(!Scene3DPresentHostEgl.create(s.depth,z.width+s.widthOffset,z.height))return Creation.uncertain("host actual create uncertain");
            creates++;destroyed=false;live=true;handle=new Handle(s,z);
            if(createdGate!=null){createdGate.countDown();try{if(!resumeCreate.await(10,TimeUnit.SECONDS))throw new AssertionError("test delayed EGL create");}
                catch(InterruptedException e){Thread.currentThread().interrupt();throw new IllegalStateException(e);}}
            return Creation.ready(handle);
        }
        // Existing host helper lacks standalone current getter. This harness
        // tracks its real pbuffer lifetime/thread/exact selected token; actual
        // native draw/default/present independently checks real current EGL.
        public boolean current(EglHandle h,TestSurface s,Size z){owner();return live&&h==handle&&handle.surface==s&&handle.size.equals(z);}
        public Teardown destroy(EglHandle h){
            owner();ok(live&&h==handle,"destroy exact owned real pbuffer");
            boolean done=Scene3DPresentHostEgl.destroy();destroyed=done;
            if(!done)return Teardown.failed("actual host destroy unverified");
            destroys++;live=false;handle=null;return Teardown.proved();
        }
    }
    static Scene3DRoute open(){
        Scene3DRoute route=new Scene3DRoute(new Scene3DPresentJniAdapter());route.foreground(true);
        OpenTicket t=route.prepareOpen(new OpenSpec(41,0,0,0,19.2f,14.001f,28,0));
        ok(t!=null&&route.openWorker(t)>0&&!route.blocked(),"explicit CPU lease");return route;
    }
    static final class Attached {
        final Scene3DRoute route;final EglOwnerLoop<TestSurface> loop;
        final SurfaceLease<TestSurface> lease;final SurfaceScope scope;final Scene3DOwnerRoutePort<TestSurface> port;final OwnerToken owner;
        Attached(Scene3DRoute r,EglOwnerLoop<TestSurface> l,SurfaceLease<TestSurface> lease,SurfaceScope scope,Scene3DOwnerRoutePort<TestSurface> p,OwnerToken o){
            route=r;loop=l;this.lease=lease;this.scope=scope;port=p;owner=o;
        }
    }
    static Attached attach(Scene3DRoute r,EglOwnerLoop<TestSurface> l,TestSurface actual,Size z)throws Exception{
        r.foreground(true);SurfaceLease<TestSurface> lease=l.availableSurface(actual,z);ok(lease!=null,"actual selected lease available");
        SurfaceScope s=r.selectSurface(z.width,z.height);ok(s!=null,"exact route selected size");
        AttachTicket t=r.prepareAttach(s);ok(t!=null,"explicit attach ticket");
        Scene3DOwnerRoutePort<TestSurface> p=new Scene3DOwnerRoutePort<>(r,l,lease,s,t);
        AttachOutcome result=await(l.attach(lease,p));ok(result.state==AttachState.ATTACHED&&l.currentOwner(result.owner)&&p.context()!=null,"exact owner/native attach");
        return new Attached(r,l,lease,s,p,result.owner);
    }
    static Completion run(Attached a,Action action,long expected)throws Exception{
        Command prior=a.route.prepare(action);ok(prior!=null&&a.route.cancelQueued(prior),"exact canceled prior ticket");
        Command c=a.route.prepare(action);ok(c!=null,"exact user command "+action.kind);
        // Direct arbitrary thread execution must not cancel user command or
        // mutate actual native owner; still queued for exact actual loop.
        AtomicReference<CommandReply<Scene3DOwnerRoutePort.Reply>> foreign=new AtomicReference<>();
        Thread wrongWorker=new Thread(()->foreign.set(a.port.command(c).execute()));wrongWorker.start();wrongWorker.join();
        ok(foreign.get()!=null&&foreign.get().value.completion==null&&a.route.busy(),"foreign closure no cancellation/dispatch");
        CommandResult<Scene3DOwnerRoutePort.Reply> result=await(a.loop.command(a.owner,a.port.command(c)));
        ok(result.state==CommandState.RESULT&&result.value!=null&&result.value.command==c&&result.value.completion!=null,"actual command result");
        AtomicReference<Completion> wrong=new AtomicReference<>();AtomicReference<Boolean> rev=new AtomicReference<>();
        Thread badUi=new Thread(()->{wrong.set(a.port.takeForUi(a.loop,a.owner,c,result));rev.set(a.port.revokeLease(a.lease));a.port.discardResult(c,null);});
        badUi.start();badUi.join();
        ok(wrong.get()==null&&!rev.get()&&a.loop.currentOwner(a.owner),"off-main no receipt consumption/revoke/discard");
        ok(a.port.takeForUi(a.loop,a.owner,prior,result)==null,"wrong command cannot consume current receipt");
        Completion q=a.port.takeForUi(a.loop,a.owner,c,result);
        ok(q!=null&&(expected==Long.MAX_VALUE?q.status>0:q.status==expected),"verified current exact UI completion");
        ok(a.port.takeForUi(a.loop,a.owner,c,result)==null,"one use publication");
        return q;
    }
    static void draw(Attached a)throws Exception{run(a,Action.simple(DRAW),0);ok(a.route.hasFreshOffscreen(),"actual new offscreen front");draws++;}
    static void present(Attached a,Size z)throws Exception{
        Command c=a.route.prepare(Action.simple(PRESENT_DEFAULT));ok(c!=null,"explicit present from fresh front");
        CommandResult<Scene3DOwnerRoutePort.Reply> result=await(a.loop.command(a.owner,()->{
            Scene3DPresentInfo b=a.route.authoritative();
            byte[] off=Scene3DHostEgl.snapshot(a.route.lease(),a.port.context().generation(),false);
            ok(off!=null&&off.length==z.width*z.height*8,"actual complete source");
            ok(Scene3DPresentHostEgl.inject(a.route.lease(),a.port.context().generation(),b.routeSerial(),0)==0,"test capture exact pre-swap");
            CommandReply<Scene3DOwnerRoutePort.Reply> reply=a.port.command(c).execute();
            byte[] color=Scene3DPresentHostEgl.color(a.route.lease(),a.port.context().generation(),b.routeSerial());
            ok(color!=null&&Arrays.equals(color,Arrays.copyOf(off,z.width*z.height*4)),"actual exact pre-swap default color");
            pixels+=color.length/4;swaps++;return reply;
        }));
        Completion accepted=a.port.takeForUi(a.loop,a.owner,c,result);ok(accepted!=null&&accepted.status==0&&a.route.hasFreshAcceptedSwap(),"one actual accepted current pbuffer swap receipt");
    }
    static Retirement retire(Attached a)throws Exception{
        ok(a.port.revokeLease(a.lease),"exact selected scope revoked before owner lifecycle barrier");
        a.route.foreground(false);
        Retirement r=a.loop.revokeAndDrain(a.lease);
        ok(r.clean()&&!r.quarantined&&a.route.ownerContext()==null&&a.route.authoritative().generation()==0,"actual native+EGL+route scope teardown");
        a.route.foreground(true);return r;
    }
    static void close(Scene3DRoute r,EglOwnerLoop<TestSurface> l)throws Exception{
        ok(l.canDispose()&&l.shutdownClean(3000),"actual owner thread exited after verified teardown");
        CpuTicket close=r.prepareClose();ok(close!=null&&r.executeCpu(close)==0&&r.takeCpuCompletion(close).status==0&&r.lease()==0,"explicit Ready CPU close");
    }
    static void normal()throws Exception{
        Scene3DRoute r=open();HostBackend backend=new HostBackend();EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(backend,2);Size z=new Size(160,120);
        Attached a=attach(r,loop,new TestSurface(false,0),z);long serial=run(a,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE).status;
        draw(a);present(a,z);
        run(a,Action.shift(1,0,0),Long.MAX_VALUE);run(a,Action.simple(STAGE),0);long ticket=r.authoritative().ticket(),revision=r.authoritative().revision();
        ok(retire(a).mode==RetireMode.VERIFIED_RELEASE&&r.authoritative().pending()&&r.authoritative().ticket()==ticket,"normal teardown preserves exact pending CPU");
        Attached b=attach(r,loop,new TestSurface(false,0),z);ok(!b.port.revokeLease(a.lease)&&!a.port.revokeLease(a.lease)&&r.authoritative().revision()==revision,"stale older scope cannot revoke new owner");
        Command refusedCommand=r.prepare(Action.simple(DRAW));ok(refusedCommand!=null,"new exact command queued");
        CommandResult<Scene3DOwnerRoutePort.Reply> refused=await(loop.command(a.owner,b.port.command(refusedCommand)));
        ok(refused.state==CommandState.REFUSED_BEFORE_EXECUTION,"stale owner refused before runtime");
        b.port.discardResult(refusedCommand,refused);
        run(b,Action.simple(CANCEL),0);ok(!r.authoritative().pending()&&r.authoritative().revision()==revision,"explicit pending cancel");
        ok(run(b,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE).status>serial,"new route serial monotonic across generation");
        draw(b);present(b,z);
        // Real accepted native swap after UI scope revocation must not be published.
        draw(b);Command cmd=r.prepare(Action.simple(PRESENT_DEFAULT));ok(cmd!=null,"queued exact present");
        CountDownLatch executed=new CountDownLatch(1),proceed=new CountDownLatch(1);
        AtomicReference<Throwable> err=new AtomicReference<>();
        long before=r.authoritative().swapsAccepted();
        CompletableFuture<CommandResult<Scene3DOwnerRoutePort.Reply>> f=loop.command(b.owner,()->{
            try{CommandReply<Scene3DOwnerRoutePort.Reply> reply=b.port.command(cmd).execute();ok(reply.value.completion!=null&&reply.value.completion.status==0&&reply.value.completion.snapshot.swapsAccepted()==before+1,"actual accepted before stale callback");
                executed.countDown();if(!proceed.await(10,TimeUnit.SECONDS))throw new AssertionError("timeout test");return reply;
            }catch(Throwable t){err.set(t);executed.countDown();throw new AssertionError(t);}
        });
        ok(executed.await(10,TimeUnit.SECONDS)&&err.get()==null,"actual committed native call reached stale barrier");
        b.port.revoke();r.foreground(false);
        // Actual owner loop stop submitted asynchronously, owner cannot publish old result.
        CompletableFuture<Retirement> ending=loop.release(b.owner);proceed.countDown();
        CommandResult<Scene3DOwnerRoutePort.Reply> stale=await(f);
        ok(stale.state==CommandState.STALE_AFTER_EXECUTION&&b.port.takeForUi(loop,b.owner,cmd,stale)==null,"late callback suppressed");
        Retirement stopped=await(ending);ok(stopped.clean()&&r.ownerContext()==null&&backend.destroyed,"actual stop proved after authorized stale operation");
        // Count was real prior to route retirement, now all default metadata cleared; no retry.
        ok(before>=1&&r.authoritative().generation()==0&&!r.hasFreshAcceptedSwap(),"no stale receipt after teardown");
        r.foreground(true);close(r,loop);
    }
    static void timeout()throws Exception{
        Scene3DRoute r=open();HostBackend backend=new HostBackend();EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(backend,2);Size z=new Size(160,120);
        Attached a=attach(r,loop,new TestSurface(false,0),z);run(a,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE);draw(a);
        Command cmd=r.prepare(Action.simple(PRESENT_DEFAULT));ok(cmd!=null,"prepare test delayed command");
        long before=r.authoritative().swapsAccepted();CountDownLatch entered=new CountDownLatch(1),resume=new CountDownLatch(1);
        CompletableFuture<CommandResult<Scene3DOwnerRoutePort.Reply>> f=loop.command(a.owner,()->{
            entered.countDown();try{if(!resume.await(10,TimeUnit.SECONDS))throw new AssertionError("barrier wait");}
            catch(InterruptedException e){Thread.currentThread().interrupt();throw new IllegalStateException(e);}
            return a.port.command(cmd).execute();
        });
        ok(entered.await(10,TimeUnit.SECONDS),"owner entered delayed closure before route dispatch");
        a.port.revoke();r.foreground(false);
        Retirement timed=loop.revokeAndWait(a.lease,2);
        ok(timed.mode==RetireMode.TIMEOUT&&timed.quarantined&&!timed.clean()&&loop.phase()==Phase.QUARANTINED&&backend.live,
                "timeout is NOT actual context destruction");
        r.foreground(true);
        ok(r.selectSurface(320,240)==null&&loop.availableSurface(new TestSurface(false,0),z)==null&&r.authoritative().swapsAccepted()==before,
                "no new owner or swap before actual proof");
        resume.countDown();CommandResult<Scene3DOwnerRoutePort.Reply> stale=await(f);
        ok(stale.state==CommandState.STALE_AFTER_EXECUTION&&a.port.takeForUi(loop,a.owner,cmd,stale)==null,"timed-out stale result no UI");
        for(int i=0;i<500&&!loop.canDispose();i++)Thread.sleep(10);
        Retirement late=loop.lastRetirement();ok(late!=null&&late.clean()&&late.quarantined&&backend.destroyed&&r.ownerContext()==null,
                "only actual late teardown proved; loop remains sticky quarantine");
        ok(loop.availableSurface(new TestSurface(false,0),z)==null&&loop.canDispose(),"no automatic reopen/takeover");
        close(r,loop);
    }
    static void realFault()throws Exception{
        Scene3DRoute r=open();HostBackend backend=new HostBackend();EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(backend,2);Size z=new Size(160,120);
        Attached a=attach(r,loop,new TestSurface(false,0),z);run(a,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE);draw(a);present(a,z);
        Command c=r.prepare(Action.simple(PRESENT_DEFAULT));ok(c!=null,"fault test explicit present");long old=r.authoritative().swapsAccepted();
        CommandResult<Scene3DOwnerRoutePort.Reply> result=await(loop.command(a.owner,()->{
            ok(Scene3DPresentHostEgl.inject(r.lease(),a.port.context().generation(),r.authoritative().routeSerial(),1)==0,"actual GL failure after blit");
            CommandReply<Scene3DOwnerRoutePort.Reply> reply=a.port.command(c).execute();
            ok(reply.value.completion!=null&&reply.value.completion.status==-13&&r.authoritative().swapsAccepted()==old,"no accepted swap on actual GL ambiguity");
            return reply;
        }));
        ok(result.state==CommandState.RESULT&&a.port.takeForUi(loop,a.owner,c,result)==null&&!loop.currentOwner(a.owner),"fault not success UI");
        for(int i=0;i<500&&!loop.canDispose();i++)Thread.sleep(10);
        Retirement end=loop.lastRetirement();ok(end!=null&&end.clean()&&end.mode==RetireMode.KNOWN_CONTEXT_DESTROYED&&backend.destroyed&&r.ownerContext()==null,
                "native uncertain owner retired only after actual context lost");
        close(r,loop);
    }
    static void noNative()throws Exception{
        Scene3DRoute r=open();HostBackend backend=new HostBackend();EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(backend,2);Size z=new Size(160,120);
        // Surface scope was selected and ticket prepared, but owner never attached/created EGL.
        SurfaceLease<TestSurface> l=loop.availableSurface(new TestSurface(false,0),z);SurfaceScope s=r.selectSurface(z.width,z.height);AttachTicket t=r.prepareAttach(s);
        ok(l!=null&&s!=null&&t!=null,"exact selected not attached");
        Scene3DOwnerRoutePort<TestSurface> p=new Scene3DOwnerRoutePort<>(r,loop,l,s,t);ok(p.revokeLease(l),"revoked before attach");
        EglOwnerLoop<TestSurface> foreignLoop=new EglOwnerLoop<>(new HostBackend(),1);
        SurfaceLease<TestSurface> foreign=foreignLoop.availableSurface(new TestSurface(false,0),z);
        Retirement foreignProof=foreignLoop.revokeAndDrain(foreign);ok(foreignProof.clean()&&!p.finishCleanNoNative(foreignProof),"unrelated exact no-native proof rejected");
        ok(foreignLoop.shutdownClean(3000),"foreign loop never created EGL");
        Retirement proof=loop.revokeAndDrain(l);
        AtomicReference<Boolean> offMain=new AtomicReference<>();Thread t2=new Thread(()->offMain.set(p.finishCleanNoNative(proof)));t2.start();t2.join();ok(Boolean.FALSE.equals(offMain.get()),"wrong thread cannot consume no-native scope proof");
        ok(proof.mode==RetireMode.NO_NATIVE&&proof.clean()&&proof==loop.drainProof(l)&&p.finishCleanNoNative(proof)&&!p.finishCleanNoNative(proof),"exact no-native scope cleanup only with proof");
        close(r,loop);
    }
    static void strictDrain()throws Exception{
        Scene3DRoute r=open();HostBackend backend=new HostBackend();EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(backend,2);Size z=new Size(160,120);
        Attached a=attach(r,loop,new TestSurface(false,0),z);run(a,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE);draw(a);
        Command c=r.prepare(Action.simple(PRESENT_DEFAULT));ok(c!=null,"explicit delayed present");
        CountDownLatch entered=new CountDownLatch(1),resume=new CountDownLatch(1),drainStarted=new CountDownLatch(1);
        CompletableFuture<CommandResult<Scene3DOwnerRoutePort.Reply>> f=loop.command(a.owner,()->{
            entered.countDown();try{if(!resume.await(10,TimeUnit.SECONDS))throw new AssertionError("test drain barrier");}
            catch(InterruptedException e){Thread.currentThread().interrupt();throw new IllegalStateException(e);}
            return a.port.command(c).execute();
        });ok(entered.await(10,TimeUnit.SECONDS),"actual owner in-flight closure");
        ok(a.port.revokeLease(a.lease)&&loop.beginRevoke(a.lease),"proactive exact revocation before strict drain");
        AtomicReference<Retirement> result=new AtomicReference<>();AtomicReference<Boolean> interrupted=new AtomicReference<>(false);
        Thread draining=new Thread(()->{Thread.currentThread().interrupt();drainStarted.countDown();result.set(loop.revokeAndDrain(a.lease));interrupted.set(Thread.currentThread().isInterrupted());});
        draining.start();ok(drainStarted.await(10,TimeUnit.SECONDS),"strict drain entered");
        // No guessed cleanup: interrupt cannot return mandatory barrier before owner stops.
        Thread.sleep(25);ok(draining.isAlive()&&result.get()==null&&loop.drainProof(a.lease)==null&&backend.live,"strict mandatory drain still waiting actual owner");
        ok(r.selectSurface(320,240)==null,"no replacement before actual teardown");
        resume.countDown();CommandResult<Scene3DOwnerRoutePort.Reply> stale=await(f);draining.join(10000);
        ok(!draining.isAlive()&&interrupted.get()&&result.get()!=null&&result.get().clean()&&loop.drainProof(a.lease)==result.get()&&backend.destroyed,
                "drain restores interruption only AFTER actual clean retirement");
        ok(stale.state==CommandState.STALE_AFTER_EXECUTION&&a.port.takeForUi(loop,a.owner,c,stale)==null&&r.ownerContext()==null,"no stale present receipt");
        close(r,loop);
    }
    static void lateCreation()throws Exception{
        Scene3DRoute r=open();HostBackend backend=new HostBackend();backend.createdGate=new CountDownLatch(1);backend.resumeCreate=new CountDownLatch(1);
        EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(backend,2);Size z=new Size(160,120);
        SurfaceLease<TestSurface> l=loop.availableSurface(new TestSurface(false,0),z);SurfaceScope s=r.selectSurface(160,120);AttachTicket t=r.prepareAttach(s);
        Scene3DOwnerRoutePort<TestSurface> p=new Scene3DOwnerRoutePort<>(r,loop,l,s,t);
        CompletableFuture<AttachOutcome> arriving=loop.attach(l,p);
        ok(backend.createdGate.await(10,TimeUnit.SECONDS)&&backend.live&&p.context()==null,"real EGL created but native attach not dispatched");
        ok(p.revokeLease(l)&&loop.beginRevoke(l)&&loop.drainProof(l)==null&&r.selectSurface(320,240)==null,"exact revoke no guessed cleanup");
        backend.resumeCreate.countDown();AttachOutcome stopped=await(arriving);Retirement proof=loop.revokeAndDrain(l);
        ok(stopped.state!=AttachState.ATTACHED&&proof.clean()&&proof.mode==RetireMode.NO_NATIVE&&backend.destroyed&&r.ownerContext()==null,
                "stale creation actual EGL cleaned without native attach");
        ok(p.finishCleanNoNative(proof)&&!p.finishCleanNoNative(proof)&&r.authoritative().generation()==0,"exact no-native lease drained, one scope proof");
        close(r,loop);
    }
    static void rejectedConfig()throws Exception{
        Scene3DRoute r=open();HostBackend backend=new HostBackend();EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(backend,2);Size z=new Size(160,120);
        Attached a=attach(r,loop,new TestSurface(true,0),z);Command cmd=r.prepare(Action.simple(DEFAULT_ACQUIRE));ok(cmd!=null,"actual unsupported depth test");
        CommandResult<Scene3DOwnerRoutePort.Reply> result=await(loop.command(a.owner,a.port.command(cmd)));
        ok(result.state==CommandState.RESULT&&result.value.completion!=null&&result.value.completion.status==-17&&
                a.port.takeForUi(loop,a.owner,cmd,result)==null,"unsupported depth route fails, no success publication");
        for(int i=0;i<500&&!loop.canDispose();i++)Thread.sleep(10);
        Retirement end=loop.lastRetirement();ok(end!=null&&end.clean()&&end.mode==RetireMode.VERIFIED_RELEASE&&backend.destroyed,"explicit owner retires rejected surface, no fallback");
        close(r,loop);
    }
    public static void main(String[]args)throws Exception{
        normal();timeout();realFault();noNative();strictDrain();lateCreation();rejectedConfig();
        System.out.println("PASS "+checks+" actual typed route+dedicated owner pbuffer checks, "+creates+" real creates / "+destroys+" real destroys, "+draws+" actual fronts, "+swaps+" exact accepted color swaps / "+pixels+" pixels; stale/timeout/actual teardown proof; no Android display");
    }
}
