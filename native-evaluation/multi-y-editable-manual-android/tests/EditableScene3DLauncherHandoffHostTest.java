package io.opencore.voxelpreview;

import java.nio.file.*;
import java.util.Arrays;
import java.util.concurrent.TimeUnit;
import static io.opencore.voxelpreview.EditableScene3DManualSessionHostTest.*;
import static io.opencore.voxelpreview.EditableScene3DOwnerGlueHostTest.folder;
import static io.opencore.voxelpreview.EditableScene3DManualSession.Action;
import static io.opencore.voxelpreview.EditableScene3DRoute.Kind;

/** Actual CPU/store/owned EGL coordinator plus exact Launcher gate/handoff
 * model, no Android Activity launch or device. */
final class EditableScene3DLauncherHandoffHostTest {
    static int checks;
    static void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why+" @"+checks);}
    static final class Launcher {
        final StreamingEntryGate shared=new StreamingEntryGate();
        final WorldSlotGate slot=new WorldSlotGate();
        final EditableScene3DEntryHandoff entry=new EditableScene3DEntryHandoff(shared);
        Launcher(){slot.beginVisit();}
        WorldSlotGate.Token authorize(){WorldSlotGate.Token t=slot.beginOpenPreview();ok(t!=null&&slot.authorizeOpen(t),"same visit preview reservation before launch");return t;}
        StreamingEntryGate.Entry claim(boolean resume){
            authorize();EditableScene3DEntryHandoff.Offer o=entry.offer(resume);ok(o!=null,"exact explicit offer");
            StreamingEntryGate.Entry e=entry.claim();ok(e!=null&&shared.active(e)&&entry.claim()==null,"one exact Activity claim");
            slot.endVisit();return e;
        }
        void returned(StreamingEntryGate.Entry e,Fixture f){
            ok(entry.detach(e,f.session.cleanNoLease()),"exact session detach proof");slot.beginVisit();
        }
        void noOther(){
            ok(shared.busy(),"retained own mode");
            for(StreamingEntryGate.Mode mode:StreamingEntryGate.Mode.values())ok(shared.offer(mode)==null,"no second mode "+mode);
        }
        void failedLaunch(){
            WorldSlotGate.Token t=authorize();EditableScene3DEntryHandoff.Offer o=entry.offer(false);ok(o!=null,"offer");
            entry.cancel(o);ok(slot.launchFailed(t)&&!slot.launchFailed(t)&&!shared.busy()&&slot.canOpenPreview(),"exact rollback failed Activity start");
        }
    }
    static void actualRetained(Path dir)throws Exception{
        Launcher l=new Launcher();l.failedLaunch();StreamingEntryGate.Entry first=l.claim(false);
        try(Fixture f=new Fixture(dir)){
            f.open(true);byte[] original=f.bytes();f.attach();f.dirty();l.noOther();
            f.session.foreground(f.v,false);ok(f.drain().clean()&&f.session.detach(f.v),"actual strict EGL drain then detach");
            ok(!f.session.cleanNoLease(),"dirty CPU survives return");l.returned(first,f);ok(l.entry.canResume(),"explicit resume available");
            l.noOther();long live=2;
            // An interrupted/canceled resume leaves original active lease.
            WorldSlotGate.Token delayed=l.authorize();EditableScene3DEntryHandoff.Offer offer=l.entry.offer(true);ok(offer!=null,"resume offer");
            l.entry.cancel(offer);ok(l.slot.launchFailed(delayed)&&l.entry.canResume(),"resume cancellation retains owner");
            StreamingEntryGate.Entry again=l.claim(true);ok(again==first,"same shared mode entry, not a new lease");
            f.claim();ok(f.session.snapshot(f.v).dirty()&&f.session.snapshot(f.v).live()==live&&Arrays.equals(original,f.bytes()),"actual same dirty volatile CPU, no implicit save/open");
            f.action(Action.simple(Kind.SAVE));ok(!f.session.snapshot(f.v).dirty()&&!Arrays.equals(original,f.bytes()),"explicit save while retired");
            f.closeClean();l.returned(again,f);
            ok(!l.shared.busy()&&!l.entry.hasLease()&&!l.entry.canResume(),"actual clean close and return release shared mode");
            StreamingEntryGate.Entry old=l.shared.offer(StreamingEntryGate.Mode.ROAM);ok(old!=null,"other original preview allowed after proof");l.shared.cancel(old);
        }
    }
    static void delayedOpen(Path dir)throws Exception{
        Launcher l=new Launcher();StreamingEntryGate.Entry first=l.claim(false);
        try(Fixture f=new Fixture(dir)){
            ok(f.session.open(f.v,EditableScene3DForm.open(true,"-193721","-101","-2","99","8.2","16.001","12.2",0)),"explicit actual open before delayed result");
            Runnable late=f.held();f.session.foreground(f.v,false);ok(f.session.detach(f.v),"return while CPU result pending");
            ok(!f.session.cleanNoLease(),"pending worker cannot be treated as clean");l.returned(first,f);l.noOther();late.run();
            ok(!l.entry.releaseParked(l.entry.parked(),f.session.cleanNoLease()),"positive actual open retained, no silent release");
            StreamingEntryGate.Entry again=l.claim(true);ok(again==first,"exact pending lease resume");f.claim();f.pump();
            ok(f.session.hasCpu(f.v)&&f.session.snapshot(f.v).seed()==-193721,"same actual explicit open result after resume");
            f.closeClean();l.returned(again,f);ok(!l.shared.busy(),"explicit close release");
        }
        // Actual create-existing negative result held until after returning.
        first=l.claim(false);
        try(Fixture f=new Fixture(dir)){
            ok(f.session.open(f.v,EditableScene3DForm.open(true,"-193721","-101","-2","99","8.2","16.001","12.2",0)),"explicit actual create existing");
            Runnable late=f.held();f.session.foreground(f.v,false);ok(f.session.detach(f.v),"detach before failed create result");
            l.returned(first,f);late.run();
            long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(5);
            while(!f.session.cleanNoLease()&&System.nanoTime()<end){Runnable wake=f.main.poll(50,TimeUnit.MILLISECONDS);if(wake!=null)wake.run();}
            ok(f.session.cleanNoLease(),"actual negative create no lease after settlement");
            ok(l.entry.releaseParked(l.entry.parked(),f.session.cleanNoLease())&&!l.shared.busy(),"parked callback releases only actual clean result");
        }
    }
    public static void main(String[] args)throws Exception{
        Path root=Path.of(args[0]);actualRetained(folder(root,"launch-retained"));delayedOpen(folder(root,"launch-delayed"));
        System.out.println("PASS "+checks+" actual host launcher handoff/resume-return assertions; failed launch rollback, dirty lease retained, old modes blocked, explicit save/close release, delayed actual open positive/negative; no Android launch");
    }
}
