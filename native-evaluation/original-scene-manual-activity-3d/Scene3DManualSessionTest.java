// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.BooleanSupplier;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;

/** Tests actual process route + owner/port glue on host pbuffer and fake
 * lifecycle refusal. No Android window, display, FPS or screen behavior. */
final class Scene3DManualSessionTest {
    static int checks;
    static synchronized void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why);}
    static final class Pump implements Executor {
        final Thread ui=Thread.currentThread();final BlockingQueue<Runnable> q=new LinkedBlockingQueue<>();
        public void execute(Runnable r){q.offer(r);} // always async main publication
        void run(){try{Runnable r=q.poll(50,TimeUnit.MILLISECONDS);if(r!=null){ok(Thread.currentThread()==ui,"only main pump");r.run();}}catch(InterruptedException e){throw new AssertionError(e);}}
        void until(BooleanSupplier condition){long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(20);while(!condition.getAsBoolean()&&System.nanoTime()<end)run();ok(condition.getAsBoolean(),"main async condition");}
    }
    static final class NativeGate implements Scene3DRoute.Native{
        final Native api=new Scene3DPresentJniAdapter();volatile CountDownLatch entered,go;volatile CountDownLatch openEntered,openGo,closeEntered,closeGo;volatile Kind gated;volatile int commands,opens,closes;
        private void gate(CountDownLatch entered,CountDownLatch go){if(entered!=null){entered.countDown();try{if(!go.await(10,TimeUnit.SECONDS))throw new AssertionError("late CPU gate timeout");}catch(InterruptedException e){throw new AssertionError(e);}}}
        public long open(OpenSpec o){opens++;long r=api.open(o);gate(openEntered,openGo);return r;}
        public int create(long s,long g,int w,int h){return api.create(s,g,w,h);}
        public long command(long s,long g,Scene3DPresentInfo b,Action a){
            commands++;long result=api.command(s,g,b,a);
            if(a.kind==gated&&entered!=null){entered.countDown();try{if(!go.await(10,TimeUnit.SECONDS))throw new AssertionError("gate timeout");}catch(InterruptedException e){throw new AssertionError(e);}}
            return result;
        }
        public int release(long s,long g){return api.release(s,g);}public int knownLost(long s,long g){return api.knownLost(s,g);}
        public int close(long s,long rev){closes++;int r=api.close(s,rev);gate(closeEntered,closeGo);return r;}public long[] info(long s){return api.info(s);}
    }
    static ExecutorService cpu(){return Executors.newSingleThreadExecutor(r->{Thread t=new Thread(r,"test-CPU");t.setDaemon(true);return t;});}
    static <S>void idle(Pump p,Scene3DManualSession<S> m,Scene3DManualSession.Visit v){p.until(()->!m.pending(v));}
    static <S>void command(Pump p,Scene3DManualSession<S> m,Scene3DManualSession.Visit v,Action a){ok(m.command(v,a),"explicit action "+a.kind);ok(!m.command(v,a),"one queued command only");idle(p,m,v);}
    static <S>void retire(Scene3DManualSession<S> m,Scene3DManualSession.Visit v,SurfaceLease<S> lease){
        m.onRevoking(lease);ok(!m.currentGl(v),"no active receipt after revocation");ok(m.loop.beginRevoke(lease),"early revoke exact lease");Retirement proof=m.loop.revokeAndDrain(lease);ok(proof.clean(),"actual cleanup");m.onRetired(lease,proof);ok(!m.hasPort(v),"exact port scope cleared");
    }
    static void actual()throws Exception{
        Pump p=new Pump();ExecutorService cpu=cpu();NativeGate n=new NativeGate();Scene3DOwnerRouteHostTest.HostBackend b=new Scene3DOwnerRouteHostTest.HostBackend();
        EglOwnerLoop<Scene3DOwnerRouteHostTest.TestSurface> loop=new EglOwnerLoop<>(b,2);Scene3DManualSession<Scene3DOwnerRouteHostTest.TestSurface> m=new Scene3DManualSession<>(new Scene3DRoute(n),loop,p,cpu);
        StreamingEntryGate g=new StreamingEntryGate();Scene3DEntryHandoff entry=new Scene3DEntryHandoff(g);ok(entry.offer(false)!=null,"shared launcher offer");StreamingEntryGate.Entry gateLease=entry.claim();ok(gateLease!=null,"shared exact claim");
        AtomicInteger refresh=new AtomicInteger();Scene3DManualSession.Visit v=m.claim(refresh::incrementAndGet);
        ok(v!=null&&m.claim(()->{})==null,"one process UI claim");ok(!m.open(v)&&!m.command(v,Action.simple(DRAW)),"no foreground means no work");
        m.foreground(v,true);ok(m.canOpen(v)&&m.open(v),"explicit fixed sample CPU");ok(!m.open(v),"no duplicate open");idle(p,m,v);
        Scene3DPresentInfo s=m.snapshot(v);ok(s!=null&&s.generation()==0&&n.opens==1&&m.hasCpu(v)&&!m.canOpen(v),"exact CPU only");
        Size z=new Size(160,120);SurfaceLease<Scene3DOwnerRouteHostTest.TestSurface> lease=loop.availableSurface(new Scene3DOwnerRouteHostTest.TestSurface(false,0),z);
        ok(m.canAttach(v,lease)&&m.attach(v,lease),"explicit actual attach");ok(!m.attach(v,lease),"no duplicate attach");idle(p,m,v);ok(m.currentGl(v),"current actual owner");
        ok(!m.command(v,Action.simple(PRESENT_DEFAULT))&&!m.currentAccepted(v),"no present without fresh route/front");
        command(p,m,v,Action.simple(DEFAULT_ACQUIRE));ok(m.snapshot(v).routePresent(),"explicit route acquired");
        command(p,m,v,Action.simple(DRAW));ok(m.drawReady(v)&&!m.currentAccepted(v),"new private front not present");
        command(p,m,v,Action.simple(PRESENT_DEFAULT));ok(m.currentAccepted(v)&&m.snapshot(v).swapsAccepted()==1&&m.notice(v).contains("EGL 已接受"),"one actual pbuffer accepted receipt");
        long before=m.snapshot(v).revision();command(p,m,v,Action.step(.1f,0,1,false));ok(m.snapshot(v).revision()==before+1&&!m.currentAccepted(v),"movement invalidates accepted current receipt");
        command(p,m,v,Action.look(.16f,0));command(p,m,v,Action.step(.1f,0,0,true));
        command(p,m,v,Action.shift(1,0,0));ok(m.snapshot(v).pending(),"actual signed shift pending");
        command(p,m,v,Action.simple(STAGE));ok(m.snapshot(v).pending()&&m.snapshot(v).staged()>0,"explicit bounded worker staging");
        long ticket=m.snapshot(v).ticket();int staged=m.snapshot(v).staged();
        m.foreground(v,false);ok(!m.detach(v),"cannot detach before actual owner drain");retire(m,v,lease);ok(m.snapshot(v).ticket()==ticket&&m.snapshot(v).staged()==staged,"staged CPU retained across real GL retirement");
        ok(m.detach(v)&&!m.cleanNoLease()&&entry.detach(gateLease,m.cleanNoLease()),"strict drained old Activity retains real CPU gate");ok(g.offer(StreamingEntryGate.Mode.EDITABLE)==null&&g.offer(StreamingEntryGate.Mode.ROAM)==null,"real retained CPU prevents concurrent old modes");ok(entry.offer(true)!=null&&entry.claim()==gateLease,"explicit same gate resume");Scene3DManualSession.Visit v2=m.claim(refresh::incrementAndGet);ok(v2!=null&&v2!=v,"new visit same process route");m.foreground(v2,true);
        ok(m.snapshot(v2).pending()&&!m.canClose(v2)&&m.canCancelRetired(v2)&&!m.command(v,Action.simple(DRAW)),"new visit sees retained pending; stale caller refused");
        ok(m.cancelRetired(v2),"explicit retired pending cancel");idle(p,m,v2);ok(!m.snapshot(v2).pending()&&m.canClose(v2),"exact cancelled, no auto close");
        SurfaceLease<Scene3DOwnerRouteHostTest.TestSurface> second=loop.availableSurface(new Scene3DOwnerRouteHostTest.TestSurface(false,0),z);
        ok(m.attach(v2,second),"explicit second native generation");idle(p,m,v2);ok(m.currentGl(v2)&&m.snapshot(v2).lastGeneration()==2,"new generation no duplicate engine");
        m.onRevoking(lease);ok(m.currentGl(v2),"stale old lifecycle cannot revoke new port");
        command(p,m,v2,Action.shift(0,-1,0)); // signed Y request may be refused by safe pose gate
        if(m.snapshot(v2).pending())command(p,m,v2,Action.simple(CANCEL));
        command(p,m,v2,Action.simple(DEFAULT_ACQUIRE));command(p,m,v2,Action.simple(DRAW));command(p,m,v2,Action.simple(PRESENT_DEFAULT));ok(m.currentAccepted(v2),"current second receipt");
        n.gated=STEP;n.entered=new CountDownLatch(1);n.go=new CountDownLatch(1);long r=m.snapshot(v2).revision();
        ok(m.command(v2,Action.step(.1f,0,1,false)),"actual in-flight control");ok(n.entered.await(10,TimeUnit.SECONDS),"actual native result gated before UI receipt");
        m.foreground(v2,false);m.onRevoking(second);ok(loop.beginRevoke(second)&&loop.drainProof(second)==null,"proactive pause blocks new commands");
        Thread releaseGate=new Thread(()->{try{Thread.sleep(40);}catch(InterruptedException e){throw new AssertionError(e);}n.go.countDown();});releaseGate.start();
        Retirement proof=loop.revokeAndDrain(second);releaseGate.join();ok(proof.clean(),"actual mandatory drain waited old operation");m.onRetired(second,proof);ok(m.detach(v2)&&!m.cleanNoLease()&&entry.detach(gateLease,false),"after exact drain detach gate retained");ok(entry.offer(true)!=null&&entry.claim()==gateLease,"second explicit gate resume");
        Scene3DManualSession.Visit v3=m.claim(refresh::incrementAndGet);m.foreground(v3,true);idle(p,m,v3);
        ok(!m.currentAccepted(v3)&&m.snapshot(v3).revision()==r+1&&m.snapshot(v3).generation()==0&&n.opens==1,"old completed CPU mutation retained, no stale UI swap/current GL");
        ok(!m.manualAction(Action.teleport(0,0,0,1,1,1))&&!m.manualAction(Action.copyTarget(100))&&!m.manualAction(Action.simple(COPY_CLOSE)),"read-only allowlist excludes teleport/copy");
        ok(m.canClose(v3)&&m.closeCpu(v3),"explicit CPU close after exact retired no pending");idle(p,m,v3);ok(!m.hasCpu(v3)&&n.closes==1,"verified CPU close once");
        m.foreground(v3,false);ok(m.detach(v3)&&m.cleanNoLease()&&entry.detach(gateLease,m.cleanNoLease())&&!g.busy()&&loop.canDispose()&&loop.shutdownClean(3000),"actual owner and CPU retired before shared gate release");cpu.shutdown();ok(refresh.get()>20,"async main updates");
        System.out.println("actual manual authority commands="+n.commands+" CPU open/close="+n.opens+"/"+n.closes);
    }
    static final class Refusal implements EglOwnerLoop.Backend<String>{
        int creates;public Creation create(String s,Size z){creates++;return Creation.refused("fake exact Android config refusal");}
        public boolean current(EglHandle h,String s,Size z){throw new AssertionError("no EGL context");}
        public Teardown destroy(EglHandle h){throw new AssertionError("no EGL context");}
    }
    static void cleanNoNative(){
        Pump p=new Pump();ExecutorService cpu=cpu();NativeGate n=new NativeGate();Refusal b=new Refusal();EglOwnerLoop<String> loop=new EglOwnerLoop<>(b,1);
        Scene3DManualSession<String> m=new Scene3DManualSession<>(new Scene3DRoute(n),loop,p,cpu);Scene3DManualSession.Visit v=m.claim(()->{});m.foreground(v,true);ok(m.open(v),"manual CPU sample");idle(p,m,v);
        SurfaceLease<String> lease=loop.availableSurface("refused",new Size(160,120));ok(m.attach(v,lease),"explicit refused attempt");idle(p,m,v);ok(m.wantsSurfaceRevoke(v)&&!m.currentGl(v),"no successful attach, cleanup requested");
        m.onRevoking(lease);Retirement proof=loop.revokeAndDrain(lease);ok(proof.clean()&&proof.mode==RetireMode.NO_NATIVE,"fake actual NO_NATIVE proof");
        SurfaceLease<String> foreign=loop.availableSurface("foreign",new Size(160,120));Retirement wrong=loop.revokeAndDrain(foreign);m.onRetired(lease,wrong);ok(m.hasPort(v)&&!m.canClose(v),"foreign no-native proof rejected");
        m.onRetired(lease,proof);ok(!m.hasPort(v)&&m.canClose(v)&&m.snapshot(v).generation()==0&&b.creates==1,"exact clean no-native scope removed, no implicit retry");
        ok(m.closeCpu(v),"explicit close after fake refusal");idle(p,m,v);ok(!m.hasCpu(v),"CPU closed");m.foreground(v,false);ok(m.detach(v)&&loop.shutdownClean(3000),"clean fake owner stop");cpu.shutdown();
    }
    static void lateCpu()throws Exception{
        Pump p=new Pump();ExecutorService cpu=cpu();NativeGate n=new NativeGate();Refusal backend=new Refusal();EglOwnerLoop<String> loop=new EglOwnerLoop<>(backend,1);StreamingEntryGate gate=new StreamingEntryGate();Scene3DEntryHandoff entry=new Scene3DEntryHandoff(gate);
        final java.util.concurrent.atomic.AtomicReference<Scene3DManualSession<String>> ref=new java.util.concurrent.atomic.AtomicReference<>();
        Scene3DManualSession<String> m=new Scene3DManualSession<>(new Scene3DRoute(n),loop,p,cpu,()->{StreamingEntryGate.Entry parked=entry.parked();if(parked!=null&&ref.get().cleanNoLease())entry.releaseParked(parked,true);});ref.set(m);
        ok(entry.offer(false)!=null,"late CPU initial offer");StreamingEntryGate.Entry token=entry.claim();Scene3DManualSession.Visit v=m.claim(()->{});m.foreground(v,true);
        n.openEntered=new CountDownLatch(1);n.openGo=new CountDownLatch(1);ok(m.open(v)&&n.openEntered.await(10,TimeUnit.SECONDS),"actual open returned native result while old visit active");
        m.foreground(v,false);ok(m.detach(v)&&!m.cleanNoLease()&&entry.detach(token,false)&&gate.busy(),"open in flight keeps exact shared gate when view removed");
        ok(entry.offer(true)!=null&&entry.claim()==token,"explicit resume same in-flight process");Scene3DManualSession.Visit v2=m.claim(()->{});m.foreground(v2,true);
        n.openGo.countDown();idle(p,m,v2);ok(m.hasCpu(v2)&&n.opens==1&&m.snapshot(v2).generation()==0&&!m.notice(v2).contains("已核验；下一步"),"late actual open retained, no stale old visit or auto attach");
        n.closeEntered=new CountDownLatch(1);n.closeGo=new CountDownLatch(1);ok(m.closeCpu(v2)&&n.closeEntered.await(10,TimeUnit.SECONDS),"actual explicit native close returned before main completion");
        m.foreground(v2,false);ok(m.detach(v2)&&!m.cleanNoLease()&&entry.detach(token,false)&&gate.busy(),"close in flight still retains gate");
        n.closeGo.countDown();p.until(()->!gate.busy());ok(m.cleanNoLease()&&n.closes==1&&!entry.hasLease(),"late exact close clears gate only after verified process state");ok(loop.shutdownClean(3000),"no actual EGL ever created");cpu.shutdown();
    }
    static void sameVisitEpoch()throws Exception{
        Pump p=new Pump();ExecutorService cpu=cpu();NativeGate n=new NativeGate();Refusal b=new Refusal();EglOwnerLoop<String> loop=new EglOwnerLoop<>(b,1);
        Scene3DManualSession<String> m=new Scene3DManualSession<>(new Scene3DRoute(n),loop,p,cpu);Scene3DManualSession.Visit v=m.claim(()->{});m.foreground(v,true);
        n.openEntered=new CountDownLatch(1);n.openGo=new CountDownLatch(1);ok(m.open(v)&&n.openEntered.await(10,TimeUnit.SECONDS),"same Activity old foreground CPU open in flight");m.foreground(v,false);m.foreground(v,true);
        String newNotice=m.notice(v);n.openGo.countDown();idle(p,m,v);ok(m.hasCpu(v)&&m.notice(v).equals(newNotice)&&!m.notice(v).contains("下一步明确连接"),"same Activity new foreground never receives old Open success notice");
        n.closeEntered=new CountDownLatch(1);n.closeGo=new CountDownLatch(1);ok(m.closeCpu(v)&&n.closeEntered.await(10,TimeUnit.SECONDS),"same Activity old foreground CPU close in flight");m.foreground(v,false);m.foreground(v,true);
        newNotice=m.notice(v);n.closeGo.countDown();idle(p,m,v);ok(!m.hasCpu(v)&&m.notice(v).equals(newNotice),"late old close is historical, no new foreground completion");m.foreground(v,false);ok(m.detach(v)&&m.cleanNoLease()&&loop.shutdownClean(3000),"same Activity fully closed");cpu.shutdown();
    }
    public static void main(String[]args)throws Exception{actual();cleanNoNative();lateCpu();sameVisitEpoch();System.out.println("PASS actual/pure manual Activity authority checks="+checks+"; one process session, explicit moves/shift/retire/close, stale foreground/fake clean refusal, no Android screen");}
}
