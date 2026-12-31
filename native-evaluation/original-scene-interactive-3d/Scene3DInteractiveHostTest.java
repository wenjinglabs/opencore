// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.lang.reflect.Field;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.Consumer;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;
import static io.opencore.voxelpreview.Scene3DInteractive.*;

/** Actual reviewed typed route + owner port + Mesa pbuffer receipt proof.
 * Test-only readback hooks on owner; no Android window/display or FPS. */
final class Scene3DInteractiveHostTest {
    static int checks,swaps,pixels;
    static synchronized void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why);}
    static OwnerToken owner(Object o)throws Exception{Field f=o.getClass().getDeclaredField("owner");f.setAccessible(true);return (OwnerToken)f.get(o);} // test-only exact private owner
    static final class Actual {
        final Scene3DManualSessionTest.Pump main=new Scene3DManualSessionTest.Pump();
        final ExecutorService cpu=Executors.newSingleThreadExecutor(r->{Thread t=new Thread(r,"interactive-test-cpu");t.setDaemon(true);return t;});
        final Scene3DManualSessionTest.NativeGate nativeGate=new Scene3DManualSessionTest.NativeGate();
        final EglOwnerLoop<Scene3DOwnerRouteHostTest.TestSurface> loop=new EglOwnerLoop<>(new Scene3DOwnerRouteHostTest.HostBackend(),2);
        final Scene3DManualSession<Scene3DOwnerRouteHostTest.TestSurface> model=new Scene3DManualSession<>(new Scene3DRoute(nativeGate),loop,main,cpu);
        final Scene3DManualSession.Visit visit=model.claim(()->{});
        final Size z=new Size(160,120);SurfaceLease<Scene3DOwnerRouteHostTest.TestSurface> lease;OwnerToken owner;
        Actual()throws Exception{
            model.foreground(visit,true);ok(model.open(visit),"explicit actual CPU open");main.until(()->!model.pending(visit));ok(model.hasCpu(visit),"actual CPU verified");
            lease=loop.availableSurface(new Scene3DOwnerRouteHostTest.TestSurface(false,0),z);ok(model.attach(visit,lease),"actual EGL attach");main.until(()->!model.pending(visit));ok(model.currentGl(visit),"actual exact owner");owner=owner(model);
        }
        void manual(Action a){ok(model.command(visit,a),"manual exact action "+a.kind);main.until(()->!model.pending(visit));}
        <T>T gl(OwnerCommand<T> c)throws Exception{CommandResult<T> r=loop.command(owner,c).get(15,TimeUnit.SECONDS);ok(r.state==CommandState.RESULT,"test actual owner hook");return r.value;}
        byte[] beforeSwap()throws Exception{
            Scene3DPresentInfo s=model.snapshot(visit);return gl(()->{byte[] bytes=Scene3DHostEgl.snapshot(s.lease(),s.generation(),false);ok(bytes!=null&&bytes.length==z.width*z.height*8,"actual private RGBA+D24");ok(Scene3DPresentHostEgl.inject(s.lease(),s.generation(),s.routeSerial(),0)==0,"exact pre-swap capture");return CommandReply.keep(bytes);});
        }
        byte[] afterSwap(byte[] source)throws Exception{
            Scene3DPresentInfo s=model.snapshot(visit);byte[] bytes=gl(()->CommandReply.keep(Scene3DPresentHostEgl.color(s.lease(),s.generation(),s.routeSerial())));
            ok(bytes!=null&&Arrays.equals(bytes,Arrays.copyOf(source,z.width*z.height*4)),"actual exact default pre-swap RGBA");swaps++;pixels+=bytes.length/4;return bytes;
        }
        void close()throws Exception{
            model.foreground(visit,false);model.onRevoking(lease);ok(loop.beginRevoke(lease),"early exact revoke");Retirement r=loop.revokeAndDrain(lease);ok(r.clean(),"strict actual drain");model.onRetired(lease,r);
            model.foreground(visit,true);main.until(()->!model.pending(visit));ok(model.canClose(visit)&&model.closeCpu(visit),"explicit exact CPU close");main.until(()->!model.pending(visit));ok(!model.hasCpu(visit),"CPU closed");model.foreground(visit,false);ok(model.detach(visit)&&model.cleanNoLease()&&loop.shutdownClean(3000),"actual clean detached process");cpu.shutdown();
        }
    }
    static final class Trace implements Driver {
        final Actual a;final ManualDriver<Scene3DOwnerRouteHostTest.TestSurface> inner;final List<Action> trace=new ArrayList<>();byte[] lastFront,lastColor;
        Trace(Actual a,Scene3DManualSession.Interactive token){this.a=a;inner=new ManualDriver<>(a.model,token);}
        public State current(){return inner.current();}
        public boolean submit(Action act,Consumer<Receipt> cb){
            if(act.kind!=PRESENT_DEFAULT)return inner.submit(act,r->{if(r!=null&&r.status>=0)trace.add(act);cb.accept(r);});
            // Test-only owner readback/injection before one actual present.
            Scene3DPresentInfo s=a.model.snapshot(a.visit);
            a.loop.command(a.owner,()->{byte[] bytes=Scene3DHostEgl.snapshot(s.lease(),s.generation(),false);ok(bytes!=null&&bytes.length==a.z.width*a.z.height*8,"exact source pixels before interactive swap");ok(Scene3DPresentHostEgl.inject(s.lease(),s.generation(),s.routeSerial(),0)==0,"test capture");return CommandReply.keep(bytes);})
                .whenCompleteAsync((before,error)->{
                    if(error!=null||before==null||before.state!=CommandState.RESULT){cb.accept(null);return;}
                    boolean sent=inner.submit(act,r->{
                        if(r==null||r.status!=0){cb.accept(r);return;}
                        Scene3DPresentInfo after=a.model.snapshot(a.visit);
                        a.loop.command(a.owner,()->CommandReply.keep(Scene3DPresentHostEgl.color(after.lease(),after.generation(),after.routeSerial()))).whenCompleteAsync((color,failure)->{
                            if(failure!=null||color==null||color.state!=CommandState.RESULT){cb.accept(null);return;}
                            ok(Arrays.equals(color.value,Arrays.copyOf(before.value,a.z.width*a.z.height*4)),"interactive default pre-swap RGBA exact");
                            lastFront=before.value;lastColor=color.value;trace.add(act);swaps++;pixels+=color.value.length/4;cb.accept(r);
                        },a.main);
                    });if(!sent)cb.accept(null);
                },a.main);
            return true;
        }
        public void stop(){inner.stop();}
    }
    static void tick(Actual a,Scene3DInteractive c,long n){c.tick(n);a.main.until(()->!c.busy());ok(c.running(),"interactive exact route still current, "+c.stats().stopped);}
    static void samePose(Scene3DPresentInfo a,Scene3DPresentInfo b){ok(a.revision()==b.revision()&&a.epoch()==b.epoch()&&a.x()==b.x()&&a.layer()==b.layer()&&a.z()==b.z(),"same revision/window");for(int i=19;i<28;i++)ok(a.at(i)==b.at(i),"exact raw global/local pose bit "+i);}
    static void idleActual()throws Exception{
        Actual a=new Actual();Scene3DManualSession.Interactive tok=a.model.beginInteractive(a.visit);ok(tok!=null,"actual idle opt-in");Trace driver=new Trace(a,tok);
        Scene3DInteractive idle=new Scene3DInteractive(driver,Target.HZ60);ok(idle.start(0),"explicit idle sample");tick(a,idle,0);
        for(int i=1;i<=180&&idle.stats().idleSameVisual<6;i++)tick(a,idle,i*1_000_000_000L/60);
        Stats s=idle.stats();ok(s.idleSameVisual>=6&&s.simulationSteps>s.draws&&s.accepted==s.draws,"actual grounded unchanged exact visual reduces draw/present; physics continues");
        Scene3DPresentInfo old=a.model.snapshot(a.visit);ok(!old.swapCpuCurrent(),"skipped new revisions not current accepted receipt");byte[] previous=driver.lastFront;ok(previous!=null,"prior exact frame available");
        idle.stop(Stop.USER);a.manual(Action.simple(DRAW));byte[] fresh=a.beforeSwap();ok(Arrays.equals(previous,fresh),"actual skipped pose exact fresh private RGBA+D24 parity");a.manual(Action.simple(PRESENT_DEFAULT));a.afterSwap(fresh);a.close();
        System.out.println("actual idle fixedSteps="+s.simulationSteps+" draws="+s.draws+" accepted="+s.accepted+" noWorkPaceSlots="+s.idleNoWork+" exactSameVisualSkipped="+s.idleSameVisual+"; previous private pixels equal fresh draw at new revision");
    }
    public static void main(String[]args)throws Exception{
        Actual a=new Actual();Scene3DManualSession.Interactive token=a.model.beginInteractive(a.visit);ok(token!=null&&a.model.beginInteractive(a.visit)==null&&!a.model.command(a.visit,Action.simple(DRAW)),"interactive exclusive same owner");Trace t=new Trace(a,token);
        Scene3DInteractive c=new Scene3DInteractive(t,Target.HZ30);ok(c.start(0),"explicit start");tick(a,c,0);
        ok(c.move(0,.4f),"explicit bounded motion");
        for(int i=1;i<=22;i++){
            if(i==4)ok(c.look(.1f,-.06f),"look");
            if(i==7)ok(c.jump(),"jump");
            if(i==12)ok(c.move(0,0),"stop movement");
            if(i==22)ok(c.look(.16f,.02f),"final changed view");
            tick(a,c,i*1_000_000_000L/30);
        }
        Stats stats=c.stats();ok(stats.simulationSteps==22&&stats.maxInFlight==1&&stats.accepted>0&&stats.accepted==a.model.snapshot(a.visit).swapsAccepted(),"actual fixed simulation timestamp route counts");
        c.stop(Stop.USER);Scene3DPresentInfo end=a.model.snapshot(a.visit);byte[] front=t.lastFront,color=t.lastColor;List<Action> trace=new ArrayList<>(t.trace);int accepted=(int)stats.accepted;
        ok(end.swapCpuCurrent()&&front!=null&&color!=null,"actual final current accepted receipt");a.close();
        Actual baseline=new Actual();byte[] baselineFront=null,baselineColor=null;
        for(Action act:trace){byte[] pre=act.kind==PRESENT_DEFAULT?baseline.beforeSwap():null;baseline.manual(act);if(pre!=null){baselineFront=pre;baselineColor=baseline.afterSwap(pre);}}
        Scene3DPresentInfo bend=baseline.model.snapshot(baseline.visit);samePose(end,bend);ok(bend.swapsAccepted()==accepted&&Arrays.equals(front,baselineFront)&&Arrays.equals(color,baselineColor),"interactive vs manual exact final private RGBA+D24 and default color");
        // Real pause while native input already executed, no subsequent draw
        // or swap from the stopped interactive chain.
        Scene3DManualSession.Interactive tok2=baseline.model.beginInteractive(baseline.visit);ok(tok2!=null,"new explicit interactive mode");
        Scene3DInteractive late=new Scene3DInteractive(new ManualDriver<>(baseline.model,tok2),Target.HZ60);ok(late.start(0),"second user-started mode");tick(baseline,late,0);
        baseline.nativeGate.gated=STEP;baseline.nativeGate.entered=new CountDownLatch(1);baseline.nativeGate.go=new CountDownLatch(1);
        long prior=baseline.model.snapshot(baseline.visit).swapsAccepted();late.move(0,.3f);late.tick(50_000_000L);ok(baseline.nativeGate.entered.await(10,TimeUnit.SECONDS),"actual control in-flight");
        late.stop(Stop.LIFECYCLE);baseline.model.foreground(baseline.visit,false);baseline.model.onRevoking(baseline.lease);ok(baseline.loop.beginRevoke(baseline.lease),"pause stops admission before strict drain");
        Thread release=new Thread(()->{try{Thread.sleep(30);}catch(InterruptedException e){throw new AssertionError(e);}baseline.nativeGate.go.countDown();});release.start();Retirement proof=baseline.loop.revokeAndDrain(baseline.lease);release.join();
        ok(proof.clean(),"actual underlying owner stopped");baseline.model.onRetired(baseline.lease,proof);baseline.main.until(()->!baseline.model.pending(baseline.visit)&&!late.busy());ok(late.stats().accepted==1&&late.stats().stopped==Stop.LIFECYCLE&&prior>0,"stopped chain no draw/present after late control");baseline.close();
        idleActual();System.out.println("PASS actual interactive/manual JDK Mesa checks="+checks+" exact controls="+trace.size()+" fixedSteps="+stats.simulationSteps+" acceptedEach="+accepted+" test captured swaps="+swaps+" exactPreSwapPixels="+pixels+"; exact final RGBA+D24 and pose, pause drain, not physical FPS");
    }
}
