package io.opencore.voxelpreview;

import android.content.Context;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;
import static io.opencore.voxelpreview.EditableScene3DPreview.*;
import static io.opencore.voxelpreview.EditableScene3DHostEgl.*;

/** Actual isolated combined JNI/Mesa pbuffer host route test. No Android
 * runtime/SurfaceView, screen attestation, user world or production edits.
 */
final class EditableScene3DHostRouteTest {
    static int checks,calls,edits,draws,swaps;static synchronized void ok(boolean b,String s){checks++;if(!b)throw new AssertionError(s);}
    static final int SEED=-193721,X=-101,Y=-2,Z=99;static final float FX=8.2f,FY=16.001f,FZ=12.2f;
    static final class Result {long status;long[] raw;Result(long s,long[] a){status=s;raw=a;}}
    static final class Fixture implements AutoCloseable {
        final ExecutorService cpu=Executors.newSingleThreadExecutor(),gl=Executors.newSingleThreadExecutor();
        final Thread cpuThread,glThread;final EditableScene3DRoute r;final Path dir;Surface surface;
        Fixture(Path root,String name)throws Exception{
            dir=Files.createDirectory(root.resolve(name));Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwxrwx--x"));
            cpuThread=cpu.submit(Thread::currentThread).get();glThread=gl.submit(Thread::currentThread).get();
            r=new EditableScene3DRoute(cpuThread);r.foreground(true);
        }
        <T>T cpu(Callable<T> c)throws Exception{return cpu.submit(c).get();}
        <T>T gl(Callable<T> c)throws Exception{return gl.submit(c).get();}
        <T>T owner(Command c,Callable<T> task)throws Exception{return c.surface==null?cpu(task):gl(task);}
        Dispatch authorize(Command c)throws Exception{
            ok(c!=null,"typed command exists");ok(r.authorize(c)==null,"UI not owner");
            Dispatch d=owner(c,()->r.authorize(c));ok(d!=null,"exact one-use "+c.kind);
            ok(owner(c,()->r.authorize(c))==null,"no second dispatch");return d;
        }
        Result nativeCall(Dispatch d)throws Exception{return owner(d.command,()->{
            Command c=d.command;EditableScene3DInfo b=c.before;long s=c.lease(),g=c.generation(),q=b==null?0:b.scene(),v=b==null?0:b.live(),o=b==null?0:b.operation(),sel=b==null?0:b.selection();
            long status;
            switch(c.kind){
                case OPEN:{Open x=c.open;status=nativeEditable3DOpen(new Context(dir.toFile()),x.create,x.seed,x.x,x.y,x.z,x.fx,x.fy,x.fz,x.profile);if(status>0)s=status;break;}
                case ATTACH:status=nativeEditable3DRendererCreate(s,g,c.surface.width,c.surface.height);break;
                case ACQUIRE:status=nativeEditable3DDefaultAcquire(s,g,c.surface.width,c.surface.height);break;
                case CONTROL:status=nativeEditable3DControl(s,g,q,v,o,c.x,c.f0,c.f1,c.f2,c.f3,c.f4);break;
                case SELECT:status=nativeEditable3DSelect(s,g,q,v,o,sel,c.x);break;
                case BEGIN_SHIFT:status=nativeEditable3DBeginShift(s,g,q,v,o,c.x,c.y,c.z);break;
                case BEGIN_TELEPORT:status=nativeEditable3DBeginTeleport(s,g,q,v,o,c.x,c.y,c.z,c.f0,c.f1,c.f2);break;
                case STAGE:status=nativeEditable3DStage(s,g,b.ticket(),b.staged());break;
                case COMMIT:status=nativeEditable3DCommit(s,g,b.ticket(),b.staged());break;
                case CANCEL:status=nativeEditable3DCancel(s,g,b.ticket());break;
                case TELEPORT_CURRENT:status=nativeEditable3DTeleportCurrent(s,g,q,v,o,c.f0,c.f1,c.f2);break;
                case DRAW:status=nativeEditable3DDraw(s,g,q,v,o,sel);if(status==0)draws++;break;
                case PRESENT:status=nativeEditable3DPresentDefault(s,g,q,v,o,sel,b.front(),b.routeId(),b.completedSwaps());if(status==0)swaps++;break;
                case EDIT:status=nativeEditable3DEdit(s,g,q,v,o,sel,b.material(),b.front(),b.routeId(),b.swap(),b.attempts(),c.x);if(status==0)edits++;break;
                case SAVE:status=nativeEditable3DSave(s,g,q,v,o,c.exactPriorDigest());break;
                case RECONCILE:status=nativeEditable3DReconcile(s,g,q,v,o);break;
                case RESET:status=nativeEditable3DReset(s,g);break;
                case RETIRE:status=nativeEditable3DDefaultRetire(s,g,b.routeId());break;
                case RELEASE:status=nativeEditable3DRelease(s,g);break;
                case CONTEXT_LOST:status=nativeEditable3DContextLost(s,g);break;
                case CLOSE:status=nativeEditable3DClose(s,q,v,o);break;
                case PREPARE_DISCARD:status=nativeEditable3DPrepareDiscard(s,q,v,o);break;
                case CONFIRM_DISCARD:status=nativeEditable3DConfirmDiscard(s,b.discardToken(),c.confirmed);break;
                case PREPARE_RECOVERY:status=nativeEditable3DPrepareCloseRecovery(s,q,v,o,b.closeRejection());break;
                case CONFIRM_RECOVERY:status=nativeEditable3DConfirmCloseRecovery(s,b.recoveryToken(),c.confirmed);break;
                default:throw new AssertionError("unhandled");
            }
            calls++;
            long[] a=s>0?nativeEditable3DInfo(s):null;
            ok(a==null||EditableScene3DInfo.checked(a,s)!=null,"actual D224 "+c.kind+" status "+status);
            return new Result(status,a);
        });}
        Completion settle(Dispatch d,Result result)throws Exception{
            Completion c=owner(d.command,()->r.settle(d,result.status,result.raw));
            if(r.blockedByUnknown()){
                StringBuilder fields=new StringBuilder();if(d.command.before!=null&&result.raw!=null)for(int i=0;i<224;i++)if(d.command.before.at(i)!=result.raw[i]&&!(i>=142&&i<150)&&!(i>=217&&i<221))fields.append(i).append(':').append(d.command.before.at(i)).append("→").append(result.raw[i]).append(' ');
                throw new AssertionError("route rejected actual "+d.command.kind+" status "+result.status+" fields "+fields);
            }
            return c;
        }
        long call(Command c,long want)throws Exception{
            Dispatch d=authorize(c);Result n=nativeCall(d);
            ok(want==Long.MAX_VALUE?n.status>0:n.status==want,"actual "+c.kind+" got "+n.status+" want "+want);
            Completion out=settle(d,n);
            if(c.teardown)ok(out==null,"no teardown UI completion");
            else ok(out!=null&&r.takeCompletion(out)==out&&r.takeCompletion(out)==null,"exact UI completion "+c.kind);
            return n.status;
        }
        void open(boolean create,int profile)throws Exception{call(r.open(new Open(create,SEED,X,Y,Z,FX,FY,FZ,profile)),Long.MAX_VALUE);}
        void attach()throws Exception{
            surface=r.reserveSurface(glThread,160,120);ok(surface!=null,"reserved owner");
            ok(gl(()->create(false,160,120)),"real pbuffer");
            call(r.attach(surface),0);call(r.acquire(),Long.MAX_VALUE);
        }
        void aim(float pitch)throws Exception{
            float delta=r.state().local(4)-pitch;call(r.control(1,0,0,0,0,delta),0);
        }
        void frame()throws Exception{
            ok(r.present()==null&&r.edit(1)==null,"no stale draw authority");
            call(r.draw(),0);call(r.present(),0);
            ok(r.present()==null&&r.canEdit()==(!r.state().pending()&&r.state().blocked()==0),"fresh accepted source only");
        }
        void remove()throws Exception{aim(-1.5f);frame();call(r.edit(1),0);ok(r.state().dirty()&&!r.canEdit(),"changed stamped dirty");}
        Path primary(){return dir.resolve("opencore-swd-private-v2-3d/streaming-world-delta-v2-3d/world.swd2");}
        byte[] bytes()throws Exception{return Files.readAllBytes(primary());}
        void mode(String m)throws Exception{Files.setPosixFilePermissions(primary().getParent(),PosixFilePermissions.fromString(m));}
        void normalTeardown()throws Exception{
            ok(r.revokeSurface(surface),"synchronous revoke");
            Command retire=gl(()->r.retire(surface));call(retire,0);
            Command release=gl(()->r.release(surface));call(release,0);
            ok(r.reserveSurface(glThread,160,120)==null&&r.close()==null,"no takeover before actual destroy");
            ok(gl(()->destroy()&&r.afterActualTeardown(surface)),"actual whole owner context/surfaces destroyed");
            ok(r.state().generation()==0,"native retired state");
        }
        void knownLoss()throws Exception{
            ok(r.revokeSurface(surface)&&gl(()->r.contextLost(surface))==null,"no guessed context loss");
            ok(gl(()->destroy()&&r.afterActualTeardown(surface)),"actual destroy before loss notification");
            call(gl(()->r.contextLost(surface)),0);ok(r.state().generation()==0,"exact loss retirement");
        }
        @Override public void close(){cpu.shutdownNow();gl.shutdownNow();}
    }
    static void successful(Path root)throws Exception{
        try(Fixture f=new Fixture(root,"saved")){
            f.open(true,0);byte[] old=f.bytes();f.attach();f.aim(-1.5f);f.frame();
            Dispatch ed=f.authorize(f.r.edit(1));Result en=f.nativeCall(ed);
            ok(en.status==0,"native edit changed");
            ok(f.owner(ed.command,()->f.r.settle(ed,en.status,null))==null&&f.r.blockedByUnknown()&&f.r.edit(1)==null,"lost edit post-info no retry");
            ok(f.owner(ed.command,()->f.r.readback(ed,nativeEditable3DInfo(ed.command.lease())))&&f.r.state().dirty()&&!f.r.canEdit(),"exact actual stamped edit readback no fresh UI");
            // Native save actually committed; deliberately lose only postcall info.
            Dispatch sd=f.authorize(f.r.save());Result sn=f.nativeCall(sd);
            ok(sn.status==0,"actual accepted save");
            ok(f.owner(sd.command,()->f.r.settle(sd,sn.status,null))==null&&f.r.blockedByUnknown()&&f.r.save()==null,"missing report fail closed");
            ok(f.owner(sd.command,()->f.r.readback(sd,nativeEditable3DInfo(sd.command.lease())))&&!f.r.blockedByUnknown()&&!f.r.state().dirty(),"exact known-result authoritative save readback");
            byte[] changed=f.bytes();ok(!Arrays.equals(old,changed),"actual changed exact durable bytes");
            f.call(f.r.teleport(101,62,-101,19.2f,14.001f,12.2f),Long.MAX_VALUE);
            f.call(f.r.stage(),0);f.frame();ok(!f.r.canEdit()&&f.r.edit(2)==null,"pending presents no edit");
            f.normalTeardown();f.call(f.r.cancelMove(),0);ok(!f.r.state().pending(),"retired explicit cancel");
            f.call(f.r.close(),0);ok(!f.r.hasLease(),"native close exact");
            f.open(false,0);ok(f.r.state().live()==2&&Arrays.equals(changed,f.bytes()),"reopen exact existing saved wire");
            f.attach();f.call(f.r.teleport(101,62,-101,19.2f,14.001f,12.2f),Long.MAX_VALUE);
            for(int i=0;i<18;i++)f.call(f.r.stage(),0);
            f.call(f.r.stage(),1);f.call(f.r.commit(),0);ok(f.r.state().x()==101&&f.r.state().y()==62,"actual signed vertical commit");
            f.normalTeardown();f.call(f.r.close(),0);
        }
    }
    static void recover(Path root)throws Exception{
        try(Fixture f=new Fixture(root,"recover")){
            f.open(true,0);f.attach();f.remove();byte[] old=f.bytes();
            f.mode("rwxr-xr-x");f.call(f.r.save(),-19);ok(f.r.state().blocked()!=0&&f.r.edit(1)==null&&f.r.save()==null,"blocked prevents edit/retry");
            f.mode("rwx------");f.call(f.r.reconcile(),1);ok(f.r.state().dirty()&&Arrays.equals(old,f.bytes()),"old authoritative still dirty");
            ok(f.gl(()->inject(f.r.state().lease(),f.r.state().generation(),11,false))==0,"post publication injected failure");
            f.call(f.r.save(),-19);byte[] published=f.bytes();ok(!Arrays.equals(old,published),"actual candidate primary");
            f.call(f.r.reconcile(),0);ok(!f.r.state().dirty()&&Arrays.equals(published,f.bytes()),"candidate exact no rewrite");
            f.normalTeardown();f.mode("rwxr-xr-x");f.call(f.r.close(),-21);ok(f.r.hasLease()&&f.r.state().closeRejection()>0,"actual clean disk obstruction");
            f.call(f.r.prepareRecovery(),Long.MAX_VALUE);Consent c=f.r.takeConsent();ok(c!=null&&c.cleanRecovery,"distinct modal");
            f.call(f.r.confirm(c,false),-22);ok(f.r.confirm(c,true)==null,"canceled one-use");
            f.call(f.r.prepareRecovery(),Long.MAX_VALUE);c=f.r.takeConsent();f.mode("rwx------");
            f.call(f.r.confirm(c,true),-25);ok(f.r.hasLease()&&f.r.state().closeRejection()==0,"repair normal close precedence");
            f.call(f.r.close(),0);
            f.open(false,0);f.mode("rwxr-xr-x");f.call(f.r.close(),-21);f.call(f.r.prepareRecovery(),Long.MAX_VALUE);
            c=f.r.takeConsent();f.call(f.r.confirm(c,true),0);ok(!f.r.hasLease(),"same actual clean disk failure explicit release");
            f.mode("rwx------");ok(Arrays.equals(published,f.bytes()),"clean relinquish no write");f.open(false,0);f.call(f.r.close(),0);
        }
    }
    static void staleAndSurface(Path root)throws Exception{
        try(Fixture f=new Fixture(root,"surface")){
            f.open(true,0);byte[] old=f.bytes();f.attach();f.aim(-1.5f);
            f.call(f.r.draw(),0);Dispatch pd=f.authorize(f.r.present());Result pr=f.nativeCall(pd);ok(pr.status==0,"actual swap before stale delivery");
            f.r.foreground(false);f.r.foreground(true);ok(f.settle(pd,pr)==null&&!f.r.canEdit()&&f.r.present()==null,"no stale presentation edit");
            f.call(f.r.draw(),0);ok(f.gl(()->bind(1,0)),"actual wrong drawable before Present");
            f.call(f.r.present(),-16);ok(!f.r.canEdit()&&f.r.present()==null,"failed actual swap consumes fresh draw");
            ok(f.gl(()->bind(0,0)),"restore initial drawable");f.frame();
            ok(f.gl(()->bind(1,0)),"actual wrong drawable pair");
            f.call(f.r.edit(1),-16);ok(f.r.state().attempts()==0&&!f.r.canEdit(),"wrong actual pair no accepted attempt");
            ok(f.gl(()->bind(0,0)),"actual original drawable");f.frame();
            ok(f.gl(()->rawEglError()),"actual EGL entry error");f.call(f.r.edit(1),-13);
            ok(f.r.state().fault()==2&&f.r.state().attempts()==0&&!f.r.canEdit(),"uncertain no attempt");
            f.knownLoss();f.attach();f.remove();f.normalTeardown();
            f.call(f.r.prepareDiscard(),Long.MAX_VALUE);Consent c=f.r.takeConsent();ok(c!=null&&!c.cleanRecovery,"dirty consent");
            f.call(f.r.confirm(c,true),0);ok(Arrays.equals(old,f.bytes()),"dirty discard no disk write");
        }
    }
    static void residue(Path root)throws Exception{
        try(Fixture f=new Fixture(root,"residue")){
            f.open(true,1);byte[] old=f.bytes();f.attach();f.remove();
            ok(f.gl(()->inject(f.r.state().lease(),f.r.state().generation(),10,false))==0,"actual pending fsync failure injection");
            f.call(f.r.save(),-19);Path pending=f.primary().resolveSibling(".world.swd2.pending");byte[] frozen=Files.readAllBytes(pending);
            f.call(f.r.reconcile(),-19);ok(f.r.state().blocked()!=0,"failed reconcile advances exact op but no fake save");
            f.normalTeardown();f.call(f.r.prepareDiscard(),Long.MAX_VALUE);Consent c=f.r.takeConsent();f.call(f.r.confirm(c,true),0);
            ok(Arrays.equals(old,f.bytes())&&Arrays.equals(frozen,Files.readAllBytes(pending)),"blocked discard preserves exact primary and residue, no fallback");
        }
    }
    static void tiny(Path root)throws Exception{
        try(Fixture f=new Fixture(root,"tiny")){
            f.open(true,2);f.attach();f.frame();
            f.call(f.r.teleport(101,62,-101,19.2f,14.001f,12.2f),-10);
            ok(!f.r.state().pending()&&!f.r.canEdit(),"tiny backpressure not stale edit");
            f.normalTeardown();f.call(f.r.close(),0);
        }
    }
    public static void main(String[] args)throws Exception{
        Path root=Path.of(args[0]);successful(root);recover(root);staleAndSurface(root);residue(root);tiny(root);
        System.out.println("PASS "+checks+" actual isolated combined D224/JNI/EGL route checks, "+calls+" exact native commands, "+draws+" complete private draws, "+swaps+" accepted pbuffer swaps, "+edits+" stamped edits; host only");
    }
}
