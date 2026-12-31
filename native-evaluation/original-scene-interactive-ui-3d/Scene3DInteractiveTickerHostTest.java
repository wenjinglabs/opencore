// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.Scene3DInteractive.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;
import static io.opencore.voxelpreview.EglOwnerLoop.*;

/** Actual pbuffer owner under controlled ticker/touch input, NOT Android
 * Handler scheduling or actual SurfaceView/display. */
final class Scene3DInteractiveTickerHostTest {
    static int checks;
    static void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why);}
    public static void main(String[]args)throws Exception{
        Scene3DInteractiveHostTest.Actual a=new Scene3DInteractiveHostTest.Actual();
        Scene3DInteractiveTickerTest.Schedule clock=new Scene3DInteractiveTickerTest.Schedule();
        final Scene3DInteractiveHostTest.Trace[] trace={null};int[] newTokens={0},reports={0};
        Scene3DInteractiveTicker t=new Scene3DInteractiveTicker(clock,clock,target->{
            Scene3DManualSession.Interactive token=a.model.beginInteractive(a.visit);if(token==null)return null;newTokens[0]++;return trace[0]=new Scene3DInteractiveHostTest.Trace(a,token);
        },()->reports[0]++);
        Scene3DTouchInput touch=new Scene3DTouchInput(new Scene3DTouchInput.Sink(){public void move(float s,float f){t.move(s,f);}public void look(float x,float y){t.look(x,y);}public void jump(){t.jump();}});
        ok(!t.running()&&clock.posted==null&&!a.model.snapshot(a.visit).routePresent(),"no automatic native route");ok(t.start(Target.HZ30),"explicit 30 cap");touch.active(true);
        ok(clock.posted!=null&&a.model.snapshot(a.visit).completed()==0,"first action only scheduled");
        clock.runAt(clock.deadline);a.main.until(()->!t.busy());ok(t.stats().accepted==1&&a.model.snapshot(a.visit).swapsAccepted()==1,"exact actual first accepted");
        ok(touch.down(Scene3DTouchInput.FORWARD,5)&&touch.down(Scene3DTouchInput.RIGHT,6),"actual diagonal hold");ok(touch.beginLook(7,2,2)&&touch.drag(7,25,8,160,120),"actual bounded drag");ok(touch.jump(),"actual jump pulse");touch.endLook(7);
        for(int i=0;i<5;i++){clock.runAt(clock.deadline);a.main.until(()->!t.busy());}
        ok(t.stats().simulationSteps>=4&&t.stats().accepted>1&&t.stats().lookCommands==1,"actual gestures use exact typed control/draw/present");
        touch.up(Scene3DTouchInput.RIGHT,6);touch.up(Scene3DTouchInput.FORWARD,5);int accepted=(int)t.stats().accepted;int commands=a.nativeGate.commands;
        Runnable stale=clock.posted;touch.active(false);t.stop(Stop.USER);stale.run();ok(!t.running()&&clock.posted==null&&a.nativeGate.commands==commands,"stale scheduled callback cannot render on stop");
        ok(t.start(Target.HZ60)&&newTokens[0]==2,"explicit 60 cap same EGL owner");touch.active(true);clock.runAt(clock.deadline);a.main.until(()->!t.busy());ok(t.stats().acquires==0&&a.model.snapshot(a.visit).swapsAccepted()==accepted+1,"retained exact default route no duplicate acquisition");
        a.nativeGate.gated=STEP;a.nativeGate.entered=new CountDownLatch(1);a.nativeGate.go=new CountDownLatch(1);touch.down(Scene3DTouchInput.FORWARD,9);
        long future=clock.now+50_000_000L;clock.runAt(Math.max(future,clock.deadline));ok(a.nativeGate.entered.await(10,TimeUnit.SECONDS),"real STEP call returned but callback held");
        touch.active(false);t.stop(Stop.LIFECYCLE);a.model.foreground(a.visit,false);a.model.onRevoking(a.lease);ok(a.loop.beginRevoke(a.lease),"pause stops ticker before actual retirement");
        Thread go=new Thread(()->{try{Thread.sleep(30);}catch(InterruptedException e){throw new AssertionError(e);}a.nativeGate.go.countDown();});go.start();Retirement proof=a.loop.revokeAndDrain(a.lease);go.join();ok(proof.clean(),"actual mandatory old-owner drain");
        a.model.onRetired(a.lease,proof);a.main.until(()->!t.busy()&&!a.model.pending(a.visit));ok(clock.posted==null&&!touch.engaged()&&t.stats().accepted==1&&t.stats().stopped==Stop.LIFECYCLE,"actual late input cannot schedule another draw/present");
        a.close();System.out.println("PASS actual JDK/Mesa ticker checks="+checks+" accepted initial mode="+accepted+" controlled second mode=1, exact pixel swaps="+Scene3DInteractiveHostTest.swaps+" pixels="+Scene3DInteractiveHostTest.pixels+"; bounded touch/pacing/pause, not Android display/timing");
    }
}
