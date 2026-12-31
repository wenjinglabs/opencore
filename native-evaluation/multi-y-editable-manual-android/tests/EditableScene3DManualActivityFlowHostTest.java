package io.opencore.voxelpreview;

import java.nio.file.*;
import java.util.Arrays;
import static io.opencore.voxelpreview.EditableScene3DManualSessionHostTest.*;
import static io.opencore.voxelpreview.EditableScene3DOwnerGlueHostTest.folder;
import static io.opencore.voxelpreview.EditableScene3DManualSession.Action;
import static io.opencore.voxelpreview.EditableScene3DRoute.Kind;

/** Host proof of actual Activity's pure one-shot sequencing against the
 * reviewed real session/owned pbuffer; no Android Activity/Surface/phone. */
final class EditableScene3DManualActivityFlowHostTest {
    static int assertions,oneShots,explicitEditClicks,stageCalls;
    static void ok(boolean b,String why){assertions++;if(!b)throw new AssertionError(why+" @"+assertions);}
    static EditableScene3DManualIntent.Next next(Fixture f,EditableScene3DManualIntent p,Object scope){
        return p.next(scope,f.session.snapshot(f.v),true,f.session.currentGl(f.v),f.session.blocked(f.v),f.session.pending(f.v),
                f.session.can(f.v,Kind.DRAW),f.session.drawReady(f.v),f.session.can(f.v,Kind.PRESENT),f.session.can(f.v,Kind.STAGE));
    }
    static void drive(Fixture f,EditableScene3DManualIntent p,Object scope)throws Exception{
        ok(p!=null,"explicit single request");int bound=0;
        while(bound++<22){
            EditableScene3DManualIntent.Next n=next(f,p,scope);
            if(n==EditableScene3DManualIntent.Next.DONE)return;
            ok(n!=EditableScene3DManualIntent.Next.STOP&&n!=EditableScene3DManualIntent.Next.WAIT,"exact next");
            Kind k=n==EditableScene3DManualIntent.Next.DRAW?Kind.DRAW:n==EditableScene3DManualIntent.Next.PRESENT?Kind.PRESENT:Kind.STAGE;
            if(k==Kind.STAGE)stageCalls++;
            f.action(Action.simple(k));
        }
        throw new AssertionError("intent exceeded bounded actions");
    }
    static void frame(Fixture f)throws Exception{Object scope=new Object();drive(f,EditableScene3DManualIntent.frame(scope,f.session.snapshot(f.v),false,false),scope);oneShots++;}
    static void actionWithFrame(Fixture f,Action a)throws Exception{
        Object scope=new Object();EditableScene3DManualIntent p=EditableScene3DManualIntent.frame(scope,f.session.snapshot(f.v),true,false);
        if(a.kind==Kind.EDIT)explicitEditClicks++;
        f.action(a);drive(f,p,scope);oneShots++;
    }
    static void aim(Fixture f,float yaw,float pitch)throws Exception{
        EditableScene3DInfo s=f.session.snapshot(f.v);float y=yaw-s.local(3);if(y>(float)Math.PI)y-=2*(float)Math.PI;if(y<-(float)Math.PI)y+=2*(float)Math.PI;
        actionWithFrame(f,Action.look(y,s.local(4)-pitch));
    }
    static void actual(Path root)throws Exception{
        try(Fixture f=new Fixture(root)){
            ok(f.session.open(f.v,EditableScene3DForm.open(true,"-193721","-101","-2","99","8.2","16.001","12.2",0)),"exact explicit form create");
            f.pump();byte[] original=f.bytes();f.attach();frame(f);
            aim(f,0,-1.5f);ok(f.session.canEdit(f.v),"current fresh accepted frame");
            long before=f.session.snapshot(f.v).attempts();actionWithFrame(f,Action.edit(1));
            EditableScene3DInfo after=f.session.snapshot(f.v);ok(after.attempts()==before+1&&after.dirty()&&after.at(157)==0&&Arrays.equals(original,f.bytes()),"one explicit remove and no autosave");
            // All seven explicit material buttons are backed by actual native
            // accepted selection, not just Java palette state.
            for(int id=1;id<=7;id++){actionWithFrame(f,Action.select(id));ok(f.session.snapshot(f.v).material()==id&&f.session.canEdit(f.v),"actual selected material "+id);}
            // Authored host interaction: each attempt is separately explicit,
            // never the Activity's refresh chain generating edits.
            boolean placed=false;
            outer:for(float x:new float[]{4.2f,8.2f,12.2f})for(float yaw:new float[]{0,1.57f,3.14f,4.71f})for(float pitch:new float[]{-.3f,-.6f,-.9f}){
                float y=14+(int)x/4+.001f;actionWithFrame(f,Action.teleportCurrent(x,y,12.2f));
                if(!f.session.snapshot(f.v).localFeet(x,y,12.2f))continue;
                aim(f,yaw,pitch);
                long attempt=f.session.snapshot(f.v).attempts();
                actionWithFrame(f,Action.edit(2));EditableScene3DInfo s=f.session.snapshot(f.v);
                ok(s.attempts()==attempt+1,"one explicit placement attempt");
                if(s.at(157)==0){ok(s.at(175)==7,"actual amber placement");placed=true;break outer;}
            }
            ok(placed,"actual selected placement from one explicit host action");
            ok(Arrays.equals(original,f.bytes()),"no implicit save");
            ok(f.drain().clean(),"strict owner cleanup before explicit save");f.action(Action.simple(Kind.SAVE));ok(!f.session.snapshot(f.v).dirty()&&!Arrays.equals(original,f.bytes()),"explicit durable save");
            f.attach();Object scope=new Object();int x=f.session.snapshot(f.v).x(),y=f.session.snapshot(f.v).y(),z=f.session.snapshot(f.v).z();
            EditableScene3DForm.Target t=EditableScene3DForm.target("101","62","-101","19.2","14.001","12.2");
            f.action(Action.teleport(t.x,t.y,t.z,t.fx,t.fy,t.fz));
            drive(f,EditableScene3DManualIntent.stages(scope,f.session.snapshot(f.v)),scope);
            EditableScene3DInfo staged=f.session.snapshot(f.v);ok(staged.pending()&&staged.staged()==staged.total()&&staged.total()==18&&staged.x()==x&&staged.y()==y&&staged.z()==z,"explicit stage-all bounded, no auto commit");
            actionWithFrame(f,Action.simple(Kind.COMMIT));EditableScene3DInfo committed=f.session.snapshot(f.v);ok(!committed.pending()&&committed.x()==101&&committed.y()==62&&committed.z()==-101,"separate explicit vertical target commit");
            f.drain();f.closeClean();
        }
    }
    static void stale(Path root)throws Exception{
        try(Fixture f=new Fixture(root)){
            f.open(true);f.attach();Object original=new Object();var p=EditableScene3DManualIntent.frame(original,f.session.snapshot(f.v),false,false);
            ok(next(f,p,original)==EditableScene3DManualIntent.Next.DRAW,"old explicit draw proposal");
            ok(f.session.command(f.v,Action.simple(Kind.DRAW)),"native draw starts");Runnable held=f.held();
            f.session.foreground(f.v,false);var proof=f.loop.revokeAndDrain(f.lease);ok(proof.clean(),"actual prior owner drain");f.session.onRetired(f.lease,proof);f.session.foreground(f.v,true);
            held.run();f.pump();
            ok(next(f,p,new Object())==EditableScene3DManualIntent.Next.STOP&&!f.session.canEdit(f.v)&&!f.session.drawReady(f.v),"old response cannot trigger next present or edit");
            f.closeClean();
        }
    }
    public static void main(String[] args)throws Exception{
        Path root=Path.of(args[0]);actual(folder(root,"actual-form-flow"));stale(folder(root,"stale-frame-flow"));
        System.out.println("PASS "+assertions+" actual session/one-shot form player flow assertions, "+oneShots+" deliberate bounded refreshes, "+explicitEditClicks+" explicit edit clicks, "+stageCalls+" bounded stages; actual native remove/amber placement/all seven selections/save/vertical commit/no auto commit and stale receipt stop; no Android screen");
    }
}
