package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Arrays;
import static io.opencore.voxelpreview.EditableNativeContract.*;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;
import static io.opencore.voxelpreview.EditableHostEgl.*;

/** Actual new editable UI logic + canonical combined Rust JNI / provisional Mesa EGL. No Android device claim. */
public final class EditableRouteHostTest {
    static int checks;
    static void check(boolean b,String what){if(!b)throw new AssertionError("assertion "+checks+" "+what);checks++;}
    static final class ApiBridge implements Api {
        final Context ctx;ApiBridge(Path dir){ctx=new Context(dir.toFile());}
        public long open(boolean c,int x,int z){return nativeEditableOpen(ctx,c,x,z);}
        public int create(long s,long g){return nativeEditableRendererCreate(s,g);}
        public int frame(long s,long g,float dt,float x,float z,float yaw,float pitch,boolean j,int w,int h){return nativeEditableFrame(s,g,dt,x,z,yaw,pitch,j,w,h);}
        public int select(long s,long g,int m){return nativeEditableSelect(s,g,m);}
        public int edit(long s,long g,long r,long o,long w,int a){return nativeEditableEdit(s,g,r,o,w,a);}
        public int move(long s,long g,long r,long o,long w,int x,int z,int m){return nativeEditableMove(s,g,r,o,w,x,z,m);}
        public int save(long s,long g,long r,long o,byte[] d){return nativeEditableSave(s,g,r,o,d);}
        public int reconcile(long s,long g,long r,long o){return nativeEditableReconcile(s,g,r,o);}
        public int discard(long s,long g,long r,long o,boolean c,int x,int z){return nativeEditableDiscardReopen(s,g,r,o,c,x,z);}
        public int release(long s,long g){return nativeEditableRelease(s,g);}
        public int contextLost(long s,long g){return nativeEditableContextLost(s,g);}
        public int close(long s,long r,long o){return nativeEditableClose(s,r,o);}
        public long prepareAbandon(long s,long r,long o){return nativeEditablePrepareAbandon(s,r,o);}
        public int abandon(long s,long t,boolean c){return nativeEditableAbandon(s,t,c);}
        public long[] info(long s){return nativeEditableInfo(s);}
    }
    static EditableRoute.Context ready(EditableRoute r){r.allowAttach();check(create(0),"EGL");EditableRoute.Context c=r.attachContext();check(c!=null&&c.ready,"renderer");check(r.resize(c,160,120),"size");r.foreground(true);check(!r.canEdit(c),"first actual draw prerequisite");draw(r,c,0);check(r.canEdit(c),"fresh actual draw");return c;}
    static void draw(EditableRoute r,EditableRoute.Context c,float pitch){check(r.frame(c,0,0,0,0,pitch,false,true)==OK,"actual frame "+r.error());}
    static EditableRoute.Result op(EditableRoute r,EditableRoute.Context c,EditableRoute.Command cmd,int a,int x,int z,EditableRoute.Consent consent){
        EditableRoute.Request q=r.prepare(cmd,c,a,x,z,consent);check(q!=null,"prepared "+cmd);
        EditableRoute.Result result=r.execute(q);check(result.confirmed&&result.visible&&result.status==OK,"confirmed "+cmd+" "+result.status);return result;
    }
    static void park(EditableRoute r,EditableRoute.Context c){
        check(r.pause()==c,"exact old context");check(r.releaseGl(c),"actual GL owner release");check(destroy(0),"actual EGL teardown");r.knownStopped(c);check(r.parkWorker(),"exact CPU parked");
        check(r.canResumeParked()&&r.attachContext()==null,"late attach revoked until explicit resume");
    }
    static void closeClean(EditableRoute r,EditableRoute.Context c){check(r.requestClose(),"explicit clean close");check(r.pause()==c&&r.releaseGl(c)&&destroy(0),"release exact owner");r.knownStopped(c);check(r.closeWorker()&&r.closed(),"native strict close");}
    public static void main(String[] args)throws Exception{
        Path dir=Path.of(args[0]);Files.createDirectories(dir);Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwxrwx--x"));
        ApiBridge api=new ApiBridge(dir);EditableRoute empty=new EditableRoute(api);check(empty.openWorker(false,-1,-1)==EMPTY&&empty.session()==0,"explicit open empty never creates");
        EditableRoute r=new EditableRoute(api);check(r.openWorker(true,-1,-1)==OK&&r.info().saved==1,"exclusive actual create");
        EditableRoute.Context c=ready(r);draw(r,c,.5f);long initial=pixelDigest();
        op(r,c,EditableRoute.Command.SELECT,7,0,0,null);check(!r.canEdit(c),"selection invalidates frame epoch");draw(r,c,0);
        op(r,c,EditableRoute.Command.EDIT,PLACE,0,0,null);check(r.info().dirty&&r.info().receipt&&r.info().after==7&&r.info().live==2,"actual edit receipt and dirty");
        draw(r,c,0);long placed=pixelDigest();check(placed!=initial&&r.prepare(EditableRoute.Command.MOVE,c,KEEP_POSE,0,-1,null)==null,"dirty shift refuses without native call");
        check(!r.requestClose(),"dirty cannot close");park(r,c);check(r.info().dirty&&r.info().live==2&&r.info().saved==1,"park retains unsaved CPU no disk write");
        EditableRoute.Context second=ready(r);check(second.generation>c.generation&&pixelDigest()==placed,"same dirty scene exact restored");
        EditableRoute.Consent stale=r.consent(EditableRoute.Command.DISCARD,-1,-1);
        r.foreground(false);r.foreground(true);check(r.prepare(EditableRoute.Command.DISCARD,second,0,-1,-1,stale)==null,"focus-stale discard consent");draw(r,second,0);
        op(r,second,EditableRoute.Command.SAVE,0,0,0,null);check(r.info().live==2&&r.info().saved==2&&!r.info().dirty&&r.info().op==2,"actual durable ack");
        draw(r,second,0);closeClean(r,second);
        r=new EditableRoute(api);check(r.openWorker(false,-1,-1)==OK&&r.info().saved==2,"actual new exact reopen");c=ready(r);draw(r,c,.5f);check(pixelDigest()==placed,"actual saved pixel equality");
        op(r,c,EditableRoute.Command.EDIT,REMOVE,0,0,null);check(r.info().dirty&&r.info().entries==0,"actual remove saved original delta");draw(r,c,0);
        EditableRoute.Consent discard=r.consent(EditableRoute.Command.DISCARD,0,0);op(r,c,EditableRoute.Command.DISCARD,0,0,0,discard);
        check(!r.info().dirty&&r.info().live==2&&r.info().x==0&&r.info().z==0&&r.info().selected==1,"explicit chosen center exact discard");
        draw(r,c,0);op(r,c,EditableRoute.Command.MOVE,TELEPORT,-1,-1,null);draw(r,c,0);draw(r,c,.5f);check(pixelDigest()==placed,"saved block remained after discard/teleport");
        closeClean(r,c);
        System.out.println("PASS "+checks+" actual editable Android-route checks; explicit create/open, actual ray receipt, dirty park/strict close, CAS save, identical reopen pixels, exact chosen discard. No Android install or timing claim.");
    }
}
