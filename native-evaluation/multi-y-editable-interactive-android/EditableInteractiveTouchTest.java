// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.Scene3DTouchInput.*;
import static io.opencore.voxelpreview.EditableScene3DInteractiveTicker.*;
import static io.opencore.voxelpreview.EditableScene3DManualSession.Action;
import static io.opencore.voxelpreview.EditableScene3DRoute.Kind;

/** Actual reusable touch adapter + actual generated coordinator/ticker with
 * independent synthetic native counters. No Android MotionEvent claim. */
final class EditableInteractiveTouchTest {
    static int checks;
    static void ok(boolean result,String why){checks++;if(!result)throw new AssertionError(why+" @"+checks);}
    public static void main(String[] args)throws Exception{
        try(var f=new EditableScene3DInteractiveTickerTest.Fixture()){
            Scene3DTouchInput t=new Scene3DTouchInput(new Scene3DTouchInput.Sink(){
                public void move(float x,float y){if(f.ticker.running())f.ticker.move(x,y);}
                public void look(float x,float y){if(f.ticker.running())f.ticker.look(x,y);}
                public void jump(){if(f.ticker.running())f.ticker.jump();}
            });
            ok(!t.down(FORWARD,1)&&!t.beginLook(2,0,0)&&!t.jump(),"before explicit start, no touch authority");
            f.open();ok(!t.down(FORWARD,1),"opened world alone doesn't start");
            ok(f.ticker.start(),"start same attached session");t.active(true);f.sched.at(0);f.pump();
            ok(t.down(FORWARD,11)&&t.down(RIGHT,12)&&t.beginLook(13,20,20),"two held directions and independent look pointer");
            ok(!t.down(BACK,11)&&!t.down(LEFT,13)&&!t.drag(12,100,80,320,240),"duplicate and cross-role pointers rejected");
            ok(t.drag(13,60,50,320,240)&&t.jump(),"drag bounded and one jump pulse");
            f.sched.at(40_000_000L);f.pump();
            ok(f.api.steps==1&&f.api.lastDt==STEP_SECONDS&&f.api.lastS==1&&f.api.lastF==1&&f.api.jumps==1&&f.api.looks==1,"exact diagonal/step/jump/look");
            ok(f.api.lastYaw>.29f&&f.api.lastYaw<.31f&&f.api.lastPitch<-.22f&&f.api.lastPitch>-.23f,"viewport-normalized signed drag");
            ok(!f.manual.canEdit(f.v)&&!f.manual.command(f.v,Action.edit(2)),"editing can't be triggered by an interactive touch");
            ok(!t.up(RIGHT,11)&&t.up(RIGHT,12),"release correct pointer only");
            t.cancelLook();f.sched.at(75_000_000L);f.pump();
            ok(f.api.lastS==0&&f.api.lastF==1&&f.api.jumps==1&&f.api.looks==1,"no repeat jump or look after release");
            ok(t.down(BACK,14),"other direction held");
            f.sched.at(110_000_000L);f.pump();ok(f.api.lastF==0,"opposing directions neutral");
            t.cancel(BACK);t.cancel(FORWARD);ok(!t.engaged(),"all cancel releases");
            f.sched.at(145_000_000L);f.pump();ok(f.api.lastF==0&&f.api.lastS==0,"no movement after cancel");
            Runnable stale=f.sched.pending;int old=f.api.calls;f.ticker.stop(Stop.USER);t.active(false);
            ok(!t.engaged()&&f.sched.pending==null&&f.manual.canEdit(f.v),"explicit quiescent stop; independent manual edit only");
            stale.run();ok(!t.up(FORWARD,11)&&!t.drag(13,10,10,320,240)&&!t.jump()&&f.api.calls==old,"late stopped touch/timer powerless");
            ok(f.ticker.start(),"explicit restart");t.active(true);f.sched.at(f.sched.now);f.pump();
            ok(!t.engaged()&&!t.up(BACK,14)&&!t.drag(13,0,0,320,240),"restart never inherits held pointer");
            f.sched.at(185_000_000L);f.pump();ok(f.api.lastS==0&&f.api.lastF==0&&f.api.jumps==1,"new run has neutral input");
            f.ticker.stop(Stop.LIFECYCLE);t.active(false);ok(!f.manual.canEdit(f.v),"lifecycle stop no current edit");f.clean();
        }
        System.out.println("PASS "+checks+" isolated touch-to-exact-ticker checks; explicit start/stop, pointer cancellation, diagonal input, stale input and zero automatic editing");
    }
}
