// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.nio.file.Path;
import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.Scene3DTouchInput.*;
import static io.opencore.voxelpreview.EditableScene3DInteractiveTicker.*;
import static io.opencore.voxelpreview.EditableScene3DManualSession.Action;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;
import static io.opencore.voxelpreview.EditableScene3DOwnerGlueHostTest.*;

/** Actual host JNI/pbuffer, exact generated session and existing touch
 * adapter. Simulated main callbacks and explicit click, not MotionEvent,
 * Android presentation or real FPS. */
final class EditableInteractiveTouchHostTest {
    static int n;
    static void ok(boolean value,String why){n++;if(!value)throw new AssertionError(why+" @"+n);}
    public static void main(String[] args)throws Exception{
        try(var f=new EditableScene3DManualSessionHostTest.Fixture(folder(Path.of(args[0]),"actual-touch"))){
            f.open(true);byte[] saved=f.bytes();f.attach();f.action(Action.look(0,f.session.snapshot(f.v).local(4)+1.5f));
            var g=new EditableScene3DInteractiveHostTest.Play(f);
            Scene3DTouchInput t=new Scene3DTouchInput(new Scene3DTouchInput.Sink(){
                public void move(float x,float y){if(g.ticker.running())g.ticker.move(x,y);}
                public void look(float x,float y){if(g.ticker.running())g.ticker.look(x,y);}
                public void jump(){if(g.ticker.running())g.ticker.jump();}
            });
            ok(!t.down(FORWARD,1)&&!t.jump(),"no passive input before start");
            g.start();t.active(true);
            ok(g.ticker.stats().accepted==1&&!f.session.canEdit(f.v)&&edits==0,"current interactive accepted frame isn't edit authority");
            g.ticker.stop(Stop.USER);t.active(false);
            ok(f.session.canEdit(f.v),"quiescent deliberate stop allows distinct explicit click");
            f.action(Action.edit(1));ok(edits==1&&f.session.snapshot(f.v).dirty()&&Arrays.equals(saved,f.bytes()),"one actual block changed by deliberate click, no auto save");
            g.start();t.active(true);EditableScene3DInfo before=f.session.snapshot(f.v);
            ok(t.down(FORWARD,11)&&t.down(LEFT,12)&&t.beginLook(13,20,20)&&t.drag(13,31,25,320,240)&&t.jump(),"held independent diagonal look and jump");
            g.advance(40_000_000L);EditableScene3DInfo after=f.session.snapshot(f.v);
            ok(!after.samePose(before)&&after.live()==before.live()&&edits==1&&g.ticker.stats().steps==1&&g.ticker.stats().looks==1&&Arrays.equals(saved,f.bytes()),"actual fixed control updates pose only");
            ok(!t.up(FORWARD,12)&&t.up(LEFT,12)&&t.endLook(13),"exact pointer release");
            t.cancel(FORWARD);ok(!t.engaged(),"cancel all movement");
            g.armHold(Kind.PRESENT);g.schedule.at(75_000_000L);g.waitHeld();
            Runnable stale=g.schedule.pending;int old=nativeCalls;g.ticker.stop(Stop.USER);t.active(false);
            f.api.resume.countDown();f.pump();ok(!g.ticker.running()&&!g.ticker.busy()&&!f.session.canEdit(f.v),"late real accepted submission cannot enable edit after Stop");
            stale.run();ok(nativeCalls==old&&!t.down(BACK,14)&&!t.jump()&&edits==1,"queued old timer and gestures do not advance native");
            f.frame();ok(f.session.canEdit(f.v),"manual fresh explicit draw and present after late stop");
            ok(g.ticker.start(),"restart explicit dry");t.active(true);g.schedule.at(g.schedule.now);f.pump();
            int beforeDraw=draws,beforeSwap=swaps;
            g.armHold(Kind.CONTROL);ok(t.down(BACK,15),"held pointer in resumed run");g.schedule.at(110_000_000L);g.waitHeld();
            Runnable stale2=g.schedule.pending;g.ticker.stop(Stop.LIFECYCLE);t.active(false);f.session.foreground(f.v,false);
            f.api.resume.countDown();ok(f.loop.revokeAndDrain(f.lease).clean(),"actual lifecycle strict pbuffer drain");
            f.session.onRetired(f.lease,f.loop.drainProof(f.lease));f.pump();int nBefore=nativeCalls;stale2.run();
            ok(nativeCalls==nBefore&&draws==beforeDraw&&swaps==beforeSwap&&!g.ticker.running()&&!t.engaged()&&!f.session.hasPort(f.v)&&f.session.snapshot(f.v).dirty(),"focus/retirement stop no new command; unsaved private edit retained");
            f.session.foreground(f.v,true);
            ok(!g.ticker.start()&&!t.down(FORWARD,11)&&!f.session.canEdit(f.v)&&Arrays.equals(saved,f.bytes()),"no auto owner, auto restart, save or editing on foreground");
            var m=f.prepare(Kind.PREPARE_DISCARD);ok(f.session.confirm(f.v,m,true),"separate explicit discard");f.pump();ok(!f.session.hasCpu(f.v)&&Arrays.equals(saved,f.bytes()),"existing private saved file still exact");
            f.session.foreground(f.v,false);ok(f.session.detach(f.v)&&f.session.cleanNoLease(),"verified final shared authority eligible for release");
        }
        System.out.println("PASS "+n+" actual touch/session/pbuffer assertions, "+draws+" private draws, "+swaps+" accepted swaps, "+edits+" deliberate actual edit; no phone/FPS");
    }
}
