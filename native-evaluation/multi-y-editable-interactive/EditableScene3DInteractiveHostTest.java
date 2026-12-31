// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.nio.file.Path;
import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EditableScene3DInteractiveTicker.*;
import static io.opencore.voxelpreview.EditableScene3DManualSession.Action;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;
import static io.opencore.voxelpreview.EditableScene3DOwnerGlueHostTest.*;

/** Actual frozen original D224/JNI, Mesa pbuffer, and exact new pacing
 * coordinator. No physical Android rendering/game/driver performance. */
final class EditableScene3DInteractiveHostTest {
    static int assertions;
    static void yes(boolean x,String why){assertions++;if(!x)throw new AssertionError(why+" @"+assertions);}
    static final class Play {
        final EditableScene3DManualSessionHostTest.Fixture f;
        final EditableScene3DInteractiveTickerTest.Schedule schedule=new EditableScene3DInteractiveTickerTest.Schedule();
        final EditableScene3DInteractiveTicker<TestSurface> ticker;
        int reports;
        Play(EditableScene3DManualSessionHostTest.Fixture f){this.f=f;ticker=new EditableScene3DInteractiveTicker<>(f.session,f.v,schedule,schedule,()->reports++);}
        void start()throws Exception{yes(ticker.start()&&ticker.running(),"explicit Start same exact owner");schedule.at(schedule.now);f.pump();}
        void advance(long now)throws Exception{schedule.at(now);f.pump();}
        void armHold(Kind kind){
            f.api.invoked=new CountDownLatch(1);f.api.resume=new CountDownLatch(1);f.api.hold=kind;
        }
        void waitHeld()throws Exception{
            long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(15);
            while(f.api.invoked.getCount()!=0&&System.nanoTime()<end){
                Runnable r=f.main.poll(20,TimeUnit.MILLISECONDS);
                if(r!=null)r.run();
            }
            yes(f.api.invoked.getCount()==0&&f.session.pending(f.v),"actual owner command executed before UI receipt");
        }
    }
    static void play(Path p)throws Exception{
        try(var f=new EditableScene3DManualSessionHostTest.Fixture(p)){
            f.open(true);byte[] saved=f.bytes();f.attach();
            f.action(Action.look(0,f.session.snapshot(f.v).local(4)+1.5f));
            Play g=new Play(f);int calls=nativeCalls;
            g.start();yes(g.ticker.stats().accepted==1&&g.ticker.stats().steps==0&&g.ticker.stats().maxInFlight==1,"actual first complete accepted frame");
            yes(!f.session.canEdit(f.v)&&!f.session.command(f.v,Action.edit(1))&&!f.session.command(f.v,Action.simple(Kind.SAVE))&&edits==0&&nativeCalls==calls+2,"no automatic placement/save while running");
            g.ticker.stop(Stop.USER);yes(f.session.canEdit(f.v)&&!g.ticker.busy(),"exact quiescent Stop grants deliberate current edit");
            f.action(Action.edit(1));yes(f.session.snapshot(f.v).dirty()&&edits==1&&Arrays.equals(saved,f.bytes()),"actual explicit one block edit only; persisted bytes unchanged");
            // Restart interaction with unsaved world retained, no auto save
            // or replacement. Every fixed physics step receives actual draw
            // and current accepted swap before next interactive chain.
            g.start();EditableScene3DInfo first=f.session.snapshot(f.v);
            yes(first.dirty()&&g.ticker.move(.2f,.6f)&&g.ticker.look(.08f,-.08f)&&g.ticker.jump(),"dirty native world remains interactively usable");
            g.advance(40_000_000L);EditableScene3DInfo after=f.session.snapshot(f.v);
            yes(g.ticker.stats().steps==1&&g.ticker.stats().looks==1&&g.ticker.stats().accepted==2&&after.at(83)==first.at(83)+2&&after.at(84)==first.at(84)+1&&after.at(85)==first.at(85)+1,"actual fixed physics/look/jump and accepted current revision");
            yes(!after.samePose(first)&&after.live()==first.live()&&after.dirty()&&edits==1&&Arrays.equals(saved,f.bytes()),"actual pose changed but no extra edit/disk action");
            // Hold a known actual PRESENT. Backlog cannot queue more native
            // work; explicit Stop invalidates late receipt for manual edit.
            g.ticker.move(0,0);g.armHold(Kind.PRESENT);g.schedule.at(75_000_000L);g.waitHeld();
            int pendingCalls=nativeCalls;g.schedule.at(500_000_000L);
            yes(nativeCalls==pendingCalls&&g.ticker.stats().missedSlots>0,"busy real owner has no hidden queue/backlog");
            g.ticker.stop(Stop.USER);f.api.resume.countDown();f.pump();
            yes(!g.ticker.running()&&!g.ticker.busy()&&!f.session.canEdit(f.v)&&f.session.snapshot(f.v).dirty()&&edits==1,"late actual swap cannot publish manual edit or next chain");
            f.frame();yes(f.session.canEdit(f.v),"explicit fresh private render+actual swap only");
            yes(f.drain().clean()&&f.session.snapshot(f.v).dirty()&&Arrays.equals(saved,f.bytes()),"strict actual retirement preserves dirty CPU and old file");
            var modal=f.prepare(Kind.PREPARE_DISCARD);yes(f.session.confirm(f.v,modal,true),"separate explicit consent; never auto discard");f.pump();
            yes(!f.session.hasCpu(f.v)&&Arrays.equals(saved,f.bytes()),"discard releases only volatile unsaved changes");
            f.session.foreground(f.v,false);yes(f.session.detach(f.v)&&f.session.cleanNoLease(),"exact final exclusion release");
        }
    }
    static void lifecycle(Path p)throws Exception{
        try(var f=new EditableScene3DManualSessionHostTest.Fixture(p)){
            f.open(true);f.attach();Play g=new Play(f);g.start();
            int beforeDraw=draws,beforeSwap=swaps;g.armHold(Kind.CONTROL);
            yes(g.ticker.move(0,.5f),"held move");g.schedule.at(40_000_000L);g.waitHeld();
            Runnable oldTimer=g.schedule.pending;
            g.ticker.stop(Stop.LIFECYCLE);f.session.foreground(f.v,false);f.api.resume.countDown();
            yes(f.loop.revokeAndDrain(f.lease).clean(),"actual strict old EGL retirement");
            f.session.onRetired(f.lease,f.loop.drainProof(f.lease));f.pump();int n=nativeCalls;oldTimer.run();
            yes(!g.ticker.running()&&!g.ticker.busy()&&draws==beforeDraw&&swaps==beforeSwap&&nativeCalls==n&&!f.session.hasPort(f.v)&&f.session.hasCpu(f.v),"late authoritative control no new render/owner after pause");
            f.session.foreground(f.v,true);f.closeClean();
        }
    }
    public static void main(String[] args)throws Exception{
        Path root=Path.of(args[0]);play(folder(root,"interactive-dirty"));lifecycle(folder(root,"interactive-pause"));
        System.out.println("PASS "+assertions+" actual editable interactive assertions, "+nativeCalls+" native calls, "+created+"/"+destroyed+" EGL creates/destroys, "+draws+" private draws, "+swaps+" accepted pbuffer swaps, "+edits+" deliberate actual edits; no phone/FPS/production");
    }
}
