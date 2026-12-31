package io.opencore.voxelpreview;

import java.nio.file.*;
import java.util.Arrays;
import java.util.concurrent.TimeUnit;
import static io.opencore.voxelpreview.FiniteScene3DManualSessionHostTest.*;
import static io.opencore.voxelpreview.FiniteScene3DRoute.Kind;
import static io.opencore.voxelpreview.FiniteScene3DManualSession.Action;
import static io.opencore.voxelpreview.FiniteScene3DManualIntent.Next;

/** The actual staged UI's form and one-request sequencing with the exact
 * combined host JNI, not an Android Activity or window/display test. */
final class FiniteScene3DManualActivityFlowHostTest {
    static int assertions,oneShots,clicks,stageCalls;
    static void ok(boolean b,String why){assertions++;if(!b)throw new AssertionError(why+" @"+assertions);}
    static Next next(Fixture f,FiniteScene3DManualIntent p,Object scope){
        return p.next(scope,f.state(),true,f.session.currentGl(f.v),f.session.blocked(f.v),f.session.pending(f.v),
            f.session.can(f.v,Kind.DRAW),f.session.drawReady(f.v),f.session.can(f.v,Kind.PRESENT),f.session.can(f.v,Kind.STAGE));
    }
    static void drive(Fixture f,FiniteScene3DManualIntent p,Object scope)throws Exception{
        ok(p!=null,"explicit one-shot request");int count=0;
        while(count++<22){
            Next n=next(f,p,scope);
            if(n==Next.DONE){ok(next(f,p,scope)==Next.STOP,"terminal cannot mutate/replay");return;}
            ok(n!=Next.STOP&&n!=Next.WAIT,"exact continuation");
            Kind k=n==Next.DRAW?Kind.DRAW:n==Next.PRESENT?Kind.PRESENT:Kind.STAGE;
            if(k==Kind.STAGE)stageCalls++;
            f.act(Action.simple(k));
        }
        throw new AssertionError("bounded explicit request exceeded");
    }
    static void picture(Fixture f)throws Exception{
        Object scope=new Object();drive(f,FiniteScene3DManualIntent.frame(scope,f.state(),false,false),scope);oneShots++;
    }
    static void action(Fixture f,Action a)throws Exception{
        Object scope=new Object();FiniteScene3DManualIntent intent=FiniteScene3DManualIntent.frame(scope,f.state(),true,false);
        int front=swaps;long attempts=f.state().attempts();
        ok(a.kind!=Kind.EDIT&&a.kind!=Kind.CRAFT,"only non-stock action can request auto single refresh");
        f.act(a);drive(f,intent,scope);oneShots++;
        ok(swaps==front+1&&f.state().attempts()==attempts,"one accepted refresh, never a craft/edit");
    }
    static void stockClick(Fixture f,Action a)throws Exception{
        int front=swaps,draw=draws;long attempts=f.state().attempts();
        ok(a.kind==Kind.EDIT||a.kind==Kind.CRAFT,"exact user's stock action");clicks++;
        f.act(a);
        ok(swaps==front&&draws==draw&&f.state().attempts()==attempts+1&&!f.session.canEdit(f.v),"one attempt consumes receipt, no automatic redraw");
        ok(!f.session.command(f.v,a),"another click refused before separate refresh");
    }
    static void open(Fixture f,boolean create)throws Exception{
        ok(f.session.open(f.v,FiniteScene3DForm.open(create,"41","-1","-2","-1","8.2","16.001","12.2",0)),"explicit exact form");
        f.pump();ok(f.session.hasCpu(f.v)&&!f.session.blocked(f.v),"verified new/reopened pair");
    }
    static void play(Path p,StreamingEntryGate gate)throws Exception{
        try(Fixture f=new Fixture(p,gate)){
            open(f,true);byte[] original=f.bytes();
            ok(f.state().slate()==8&&f.state().amber()==0&&f.state().live()==1,"new authored finite stock");
            f.attach();picture(f);ok(f.session.canEdit(f.v),"current accepted receipt");
            stockClick(f,Action.craft());
            ok(f.state().slate()==6&&f.state().amber()==1&&f.state().live()==2&&f.state().deltaRevision()==1&&Arrays.equals(original,f.bytes()),"explicit craft modifies pair, not world/disk");
            f.aim();picture(f);stockClick(f,Action.edit(2));
            ok(f.state().amber()==0&&f.state().slate()==6&&f.state().live()==3&&f.state().deltaRevision()==2&&f.state().at(175)==7&&Arrays.equals(original,f.bytes()),"one explicit paid amber placement");
            ok(!f.session.command(f.v,Action.shift(0,1,0))&&!f.session.command(f.v,Action.simple(Kind.SAVE)),"dirty shift and active disk refused");
            f.drain();f.parkResume();ok(f.state().dirty()&&f.state().amber()==0,"exact resumed unsaved stock");
            f.act(Action.simple(Kind.SAVE));byte[] saved=f.bytes();
            ok(!Arrays.equals(original,saved)&&!f.state().dirty()&&f.state().saved()==3&&f.state().savedDelta()==2,"explicit paired CAS");
            f.act(Action.simple(Kind.CLOSE));open(f,false);
            ok(Arrays.equals(saved,f.bytes())&&f.state().slate()==6&&f.state().amber()==0&&f.state().live()==3,"reopen no stock refill");
            f.attach();f.aim();picture(f);stockClick(f,Action.edit(1));
            ok(f.state().at(174)==7&&f.state().at(175)==0&&f.state().amber()==0&&f.state().slate()==6&&f.state().live()==4&&f.state().deltaRevision()==3&&Arrays.equals(saved,f.bytes()),"one explicit no-drop removal");
            f.drain();f.act(Action.simple(Kind.SAVE));byte[] after=f.bytes();f.attach();
            Object scope=new Object();int x=f.state().x(),y=f.state().y(),z=f.state().z();
            FiniteScene3DForm.Target target=FiniteScene3DForm.target("101","62","-101","19.2","14.001","12.2");
            f.act(Action.teleport(target.x,target.y,target.z,target.fx,target.fy,target.fz));
            int stagesBefore=stageCalls;
            drive(f,FiniteScene3DManualIntent.stages(scope,f.state()),scope);
            ok(stageCalls==stagesBefore+18&&f.state().pending()&&f.state().staged()==18&&f.state().total()==18&&f.state().x()==x&&f.state().y()==y&&f.state().z()==z,"18 exact stages, no implicit commit");
            ok(Arrays.equals(after,f.bytes()),"staging no save");
            action(f,Action.simple(Kind.COMMIT));
            ok(!f.state().pending()&&f.state().x()==101&&f.state().y()==62&&f.state().z()==-101&&f.state().slate()==6&&f.state().amber()==0,"explicit signed vertical commit preserves pair");
            f.drain();f.act(Action.simple(Kind.CLOSE));f.finish();
        }
    }
    static void stale(Path p,StreamingEntryGate gate)throws Exception{
        try(Fixture f=new Fixture(p,gate)){
            open(f,true);byte[] original=f.bytes();f.attach();Object exact=new Object();
            FiniteScene3DManualIntent intent=FiniteScene3DManualIntent.frame(exact,f.state(),false,false);
            ok(next(f,intent,exact)==Next.DRAW,"explicit one draw starts");
            ok(f.session.command(f.v,Action.simple(Kind.DRAW)),"actual draw accepted");
            Runnable held=f.main.poll(15,TimeUnit.SECONDS);ok(held!=null,"hold actual callback");
            f.session.foreground(f.v,false);var proof=f.loop.revokeAndDrain(f.lease);ok(proof.clean(),"actual strict drain");f.session.onRetired(f.lease,proof);f.session.foreground(f.v,true);
            held.run();f.pump();
            ok(next(f,intent,new Object())==Next.STOP&&!f.session.canEdit(f.v)&&!f.session.drawReady(f.v)&&f.state().slate()==8&&f.state().amber()==0&&Arrays.equals(original,f.bytes()),"stale completion no second present/craft/edit");
            f.act(Action.simple(Kind.CLOSE));f.finish();
        }
    }
    public static void main(String[] args)throws Exception{
        Path root=Path.of(args[0]);StreamingEntryGate gate=new StreamingEntryGate();
        play(dir(root,"player"),gate);stale(dir(root,"held"),gate);
        ok(!gate.busy(),"shared mode released exactly");
        System.out.println("PASS "+assertions+" actual restored finite form/one-shot flow, "+oneShots+" bounded refreshes, "+clicks+" explicit craft/edit clicks, "+stageCalls+" explicit stages, "+draws+" private draws / "+swaps+" accepted pbuffer swaps; no Android runtime");
    }
}
