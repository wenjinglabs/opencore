package io.opencore.voxelpreview;

import android.content.Context;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.EditableScene3DHostEgl.*;
import static io.opencore.voxelpreview.OriginalScene3DPreview.*;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;

/** Real host pbuffer + exact existing owner loop/route/unchanged JNI, and
 * directed synthetic delivery/proof failures. No Android Surface/phone.
 */
final class EditableScene3DOwnerGlueHostTest {
    static int checks,created,destroyed,draws,swaps,edits,nativeCalls;
    static synchronized void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why+" @"+checks);}
    static <T>T await(Future<T> f)throws Exception{ok(f!=null,"exact future");return f.get(20,TimeUnit.SECONDS);}
    static void gate(CountDownLatch l,String why){try{ok(l.await(10,TimeUnit.SECONDS),why);}catch(InterruptedException e){Thread.currentThread().interrupt();throw new AssertionError(e);}}
    static Path folder(Path dir,String name)throws Exception{Path p=Files.createDirectory(dir.resolve(name));Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxrwx--x"));return p;}
    static final int SEED=-193721,X=-101,Y=-2,Z=99;static final float FX=8.2f,FY=16.001f,FZ=12.2f;
    static final Size SIZE=new Size(160,120);
    static final class TestSurface{final boolean depth;TestSurface(boolean depth){this.depth=depth;}}
    static final class HostBackend implements Backend<TestSurface> {
        final class Handle implements EglHandle {final TestSurface s;final Size size;Handle(TestSurface s,Size size){this.s=s;this.size=size;}}
        Thread actual;Handle handle;boolean live;volatile boolean partialProof;
        volatile CountDownLatch createEntered,createResume;
        void owner(){if(actual==null)actual=Thread.currentThread();ok(actual==Thread.currentThread(),"one exact host EGL worker");}
        @Override public Creation create(TestSurface s,Size z){
            owner();ok(!live&&handle==null,"one actual EGL lifetime");
            if(!EditableScene3DHostEgl.create(s.depth,z.width,z.height))return Creation.uncertain("actual create");
            created++;live=true;handle=new Handle(s,z);
            if(createEntered!=null){createEntered.countDown();gate(createResume,"held create resume");}
            return Creation.ready(handle);
        }
        // Host fixture has no independent current getter. Track exact
        // real helper lifetime/thread/surface; native commands recheck actual
        // EGL. Android backend remains frozen and independently reviewed.
        @Override public boolean current(EglHandle h,TestSurface s,Size z){owner();return live&&h==handle&&handle.s==s&&handle.size.equals(z);}
        @Override public Teardown destroy(EglHandle h){
            owner();ok(live&&h==handle,"actual owned context cleanup");
            if(!EditableScene3DHostEgl.destroy())return Teardown.failed("actual destroy failed");
            destroyed++;live=false;handle=null;
            // Directed synthetic proof withholding, not manufactured
            // resource failure. Actual host EGL resources were destroyed.
            return partialProof?new Teardown(true,false,"injected unverified full cleanup"):Teardown.proved();
        }
    }
    static final class Instrumented implements EditableScene3DExecution.NativeCalls {
        final EditableScene3DJniCalls actual;volatile Kind hold,loseInfo,entryFault;volatile CountDownLatch invoked,resume;
        private final ThreadLocal<Boolean> lose=ThreadLocal.withInitial(()->false);
        Instrumented(Path p){actual=new EditableScene3DJniCalls(new Context(p.toFile()));}
        @Override public long invoke(Command c){
            if(entryFault==c.kind){entryFault=null;ok(rawEglError(),"actual EGL entry error");}
            long code=actual.invoke(c);nativeCalls++;
            if(c.kind==Kind.DRAW&&code==0)draws++;if(c.kind==Kind.PRESENT&&code==0)swaps++;if(c.kind==Kind.EDIT&&code==0)edits++;
            if(loseInfo==c.kind){loseInfo=null;lose.set(true);}
            if(hold==c.kind){hold=null;invoked.countDown();gate(resume,"held known actual native response");}
            return code;
        }
        @Override public long[] info(long s){if(lose.get()){lose.set(false);return null;}return actual.info(s);}
    }
    static final class Session implements AutoCloseable {
        final Path dir;final ExecutorService worker=Executors.newSingleThreadExecutor();final Thread cpu;
        final EditableScene3DRoute route;final Instrumented api;final EditableScene3DExecution exec;final EditableScene3DCpuPort port;
        final HostBackend backend=new HostBackend();final EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(backend,2);
        SurfaceLease<TestSurface> lease;EditableScene3DOwnerPort<TestSurface> gl;OwnerToken owner;
        Session(Path dir)throws Exception{this.dir=dir;cpu=await(worker.submit(Thread::currentThread));route=new EditableScene3DRoute(cpu);route.foreground(true);
            api=new Instrumented(dir);exec=new EditableScene3DExecution(route,api);port=new EditableScene3DCpuPort(route,exec,cpu);}
        Path primary(){return dir.resolve("opencore-swd-private-v2-3d/streaming-world-delta-v2-3d/world.swd2");}
        byte[] bytes()throws Exception{return Files.readAllBytes(primary());}
        void mode(String m)throws Exception{Files.setPosixFilePermissions(primary().getParent(),PosixFilePermissions.fromString(m));}
        Completion cpu(Command c,long want)throws Exception{
            ok(c!=null&&port.execute(c)==null,"no CPU command from main");
            EditableScene3DExecution.Reply result=await(worker.submit(()->port.execute(c)));
            ok(result!=null&&result.dispatched&&result.known&&(want==Long.MAX_VALUE?result.status>0:result.status==want),"actual CPU "+c.kind);
            ok(await(worker.submit(()->port.takeForUi(c,result)))==null,"foreign CPU delivery");
            Completion done=port.takeForUi(c,result);ok(done!=null&&port.takeForUi(c,result)==null,"exact CPU delivery");return done;
        }
        void open(boolean create,int profile)throws Exception{cpu(route.open(new Open(create,SEED,X,Y,Z,FX,FY,FZ,profile)),Long.MAX_VALUE);}
        void prepare(TestSurface surface)throws Exception{
            lease=loop.availableSurface(surface,SIZE);ok(lease!=null,"exact lease");
            Thread id=loop.ownerThreadForLease(lease);ok(id!=null&&id!=Thread.currentThread()&&id!=cpu,"private actual existing worker identity only");
            gl=EditableScene3DOwnerPort.prepare(route,exec,loop,lease);ok(gl!=null&&EditableScene3DOwnerPort.prepare(route,exec,loop,lease)==null,"one Java surface reservation");
            ok(await(worker.submit(()->gl.start()))==null,"foreign thread cannot start attach");
        }
        void attach()throws Exception{
            prepare(new TestSurface(false));CompletableFuture<AttachOutcome> f=gl.start();ok(f!=null&&gl.start()==null,"one attach start");
            AttachOutcome a=await(f);ok(a.state==AttachState.ATTACHED&&loop.currentOwner(a.owner),"real attached existing owner");
            ok(loop.ownerThreadForLease(lease)==null,"accessor refuses active run");
            ok(await(worker.submit(()->gl.takeAttachForUi(a)))==null,"foreign attach delivery rejected");
            ok(gl.takeAttachForUi(a)!=null&&gl.takeAttachForUi(a)==null,"one exact attach main delivery");owner=a.owner;
            call(route.acquire(),Long.MAX_VALUE);
        }
        Completion call(Command c,long want)throws Exception{
            ok(c!=null,"GL command "+(c==null?"null":c.kind));
            ok(await(worker.submit(()->gl.submit(c)))==null,"foreign submit refused");
            CompletableFuture<CommandResult<EditableScene3DExecution.Reply>> future=gl.submit(c);ok(future!=null&&gl.submit(c)==null,"one queued GL command");
            CommandResult<EditableScene3DExecution.Reply> result=await(future);
            ok(result.state==CommandState.RESULT&&result.value!=null&&result.value.status==(want==Long.MAX_VALUE?result.value.status:want)&&(want!=Long.MAX_VALUE||result.value.status>0),"actual GL "+c.kind);
            ok(await(worker.submit(()->gl.takeForUi(loop,owner,c,result)))==null,"foreign result no consume");
            Completion done=gl.takeForUi(loop,owner,c,result);ok(done!=null&&gl.takeForUi(loop,owner,c,result)==null,"one exact owner UI completion");return done;
        }
        void aim(float direction)throws Exception{call(route.control(1,0,0,0,0,route.state().local(4)-direction),0);}
        void frame()throws Exception{call(route.draw(),0);call(route.present(),0);ok(route.canEdit()&&route.present()==null,"fresh exact accepted edit only");}
        Retirement drain()throws Exception{
            ok(!await(worker.submit(()->gl.revokeLease(lease))),"foreign lease revoke refused");
            ok(gl.revokeLease(lease),"synchronous exact UI revoke");route.foreground(false);
            Retirement proof=loop.revokeAndDrain(lease);ok(proof.clean()&&!proof.quarantined&&proof==loop.drainProof(lease),"actual strict owner drain proof");
            ok(gl.cleanScope()&&route.state().generation()==0,"native gen and exact surface scope retired");route.foreground(true);return proof;
        }
        void closeClean()throws Exception{cpu(route.close(),0);ok(!route.hasLease(),"strict CPU close only");}
        @Override public void close(){worker.shutdownNow();if(loop.canDispose())ok(loop.shutdownClean(3000),"verified owner loop shutdown");}
    }
    static void normal(Path dir)throws Exception{
        try(Session s=new Session(dir)){
            s.open(true,0);byte[] old=s.bytes();s.attach();
            s.aim(-1.5f);s.frame();s.call(s.route.edit(1),0);ok(s.route.state().dirty(),"actual stamped edit");
            Retirement a=s.drain();ok(a.mode==RetireMode.VERIFIED_RELEASE,"normal release before EGL destruction");
            s.api.loseInfo=Kind.SAVE;Command save=s.route.save();ok(save!=null,"explicit retired disk save");
            EditableScene3DExecution.Reply lost=await(s.worker.submit(()->s.port.execute(save)));
            ok(lost.known&&lost.status==0&&lost.readbackOnly&&s.port.takeForUi(save,lost)==null&&!s.route.blockedByUnknown(),"known save readback no manufactured success");
            byte[] changed=s.bytes();ok(!Arrays.equals(old,changed)&&!s.route.state().dirty(),"actual durable saved bytes");
            s.closeClean();
            s.cpu(s.route.open(new Open(true,SEED,X,Y,Z,FX,FY,FZ,0)),-24);ok(!s.route.hasLease(),"explicit create existing refuses no fallback");
            s.cpu(s.route.open(new Open(false,SEED+1,X,Y,Z,FX,FY,FZ,0)),-20);ok(!s.route.hasLease(),"wrong seed open no fallback");
            s.open(false,0);ok(s.route.state().live()==2&&Arrays.equals(changed,s.bytes()),"explicit same-process reopen exact store");
            s.attach();s.call(s.route.teleport(101,62,-101,19.2f,14.001f,12.2f),Long.MAX_VALUE);
            s.call(s.route.stage(),0);s.call(s.route.draw(),0);s.call(s.route.present(),0);ok(!s.route.canEdit()&&s.route.edit(2)==null,"pending display not edit");
            s.drain();s.cpu(s.route.cancelMove(),0);s.closeClean();
        }
    }
    static void heldEdit(Path dir)throws Exception{
        try(Session s=new Session(dir)){
            s.open(true,0);byte[] old=s.bytes();s.attach();s.aim(-1.5f);s.frame();
            s.api.hold=Kind.EDIT;s.api.invoked=new CountDownLatch(1);s.api.resume=new CountDownLatch(1);
            Command edit=s.route.edit(1);CompletableFuture<CommandResult<EditableScene3DExecution.Reply>> result=s.gl.submit(edit);
            gate(s.api.invoked,"actual native edit occurred, reply held");
            ok(s.gl.revokeLease(s.lease),"UI revoke before drain");s.route.foreground(false);ok(s.loop.beginRevoke(s.lease),"exact async owner stop");
            ExecutorService drainer=Executors.newSingleThreadExecutor();CountDownLatch drainEntered=new CountDownLatch(1);Future<Retirement> stopped=drainer.submit(()->{drainEntered.countDown();return s.loop.revokeAndDrain(s.lease);});gate(drainEntered,"mandatory drain caller entered");
            try{stopped.get(70,TimeUnit.MILLISECONDS);throw new AssertionError("drain returned while reply outstanding");}catch(TimeoutException expected){ok(true,"mandatory barrier waits actual owner");}
            ok(s.loop.drainProof(s.lease)==null&&s.route.reserveSurface(Thread.currentThread(),160,120)==null&&s.route.close()==null,"no premature proof or takeover");
            s.api.resume.countDown();Retirement p=await(stopped);drainer.shutdown();ok(p.clean()&&s.gl.cleanScope(),"actual drain and verified scope after held reply");
            CommandResult<EditableScene3DExecution.Reply> late=await(result);ok(late.state==CommandState.STALE_AFTER_EXECUTION&&s.gl.takeForUi(s.loop,s.owner,edit,late)==null,"late actual edit no UI success");
            ok(s.route.state().dirty()&&s.route.state().live()==2&&Arrays.equals(old,s.bytes()),"authoritative dirty CPU survives, no autosave");
            s.route.foreground(true);s.cpu(s.route.prepareDiscard(),Long.MAX_VALUE);Consent c=s.route.takeConsent();
            ok(c!=null&&!c.cleanRecovery,"explicit distinct dirty discard modal");s.cpu(s.route.confirm(c,false),-22);ok(s.route.confirm(c,true)==null,"canceled token not replayable");
            s.cpu(s.route.prepareDiscard(),Long.MAX_VALUE);c=s.route.takeConsent();s.cpu(s.route.confirm(c,true),0);
            ok(Arrays.equals(old,s.bytes())&&!s.route.hasLease(),"explicit discard only volatile state");
        }
    }
    static void noNativeAndFault(Path dir)throws Exception{
        try(Session s=new Session(dir)){
            s.open(true,0);
            HostBackend otherBackend=new HostBackend();EglOwnerLoop<TestSurface> other=new EglOwnerLoop<>(otherBackend,1);
            SurfaceLease<TestSurface> alien=other.availableSurface(new TestSurface(false),SIZE);
            ok(s.loop.ownerThreadForLease(alien)==null,"foreign lease accessor refuses");
            ok(other.revokeAndDrain(alien).clean()&&other.shutdownClean(2000),"foreign fixture clean");
            s.prepare(new TestSurface(false));s.backend.createEntered=new CountDownLatch(1);s.backend.createResume=new CountDownLatch(1);
            CompletableFuture<AttachOutcome> first=s.gl.start();gate(s.backend.createEntered,"actual created but native attach not begun");
            int before=nativeCalls;ok(s.gl.revokeLease(s.lease)&&s.loop.beginRevoke(s.lease),"revoke while EGL create in flight");
            s.backend.createResume.countDown();Retirement p=s.loop.revokeAndDrain(s.lease);AttachOutcome a=await(first);
            ok(a.state!=AttachState.ATTACHED&&nativeCalls==before&&p.mode==RetireMode.NO_NATIVE&&p.clean()&&s.gl.finishCleanNoNative(p),"exact actual EGL only cleanup");
            ok(!s.gl.finishCleanNoNative(p)&&s.loop.ownerThreadForLease(s.lease)==null,"one-use no-native proof and revoked accessor");
            s.backend.createEntered=s.backend.createResume=null;s.attach();s.aim(-1.5f);s.frame();
            s.api.entryFault=Kind.EDIT;Command e=s.route.edit(1);CommandResult<EditableScene3DExecution.Reply> fail=await(s.gl.submit(e));
            ok(fail.state==CommandState.RESULT&&fail.value.status==-13&&!s.loop.currentOwner(s.owner)&&s.gl.takeForUi(s.loop,s.owner,e,fail)==null,"actual uncertain command cannot mint UI edit");
            // Owner loop automatically retires unhealthy route. Strict drain
            // still observes exact actual destruction and native loss.
            p=s.loop.revokeAndDrain(s.lease);
            ok(p.clean()&&p.mode==RetireMode.KNOWN_CONTEXT_DESTROYED&&s.gl.cleanScope()&&s.route.state().generation()==0&&s.route.state().attempts()==0,"real context destruction before known native loss");
            s.attach();s.aim(-1.5f);s.frame();s.call(s.route.edit(1),0);s.drain();
            s.cpu(s.route.save(),0);s.mode("rwxr-xr-x");s.cpu(s.route.close(),-21);s.cpu(s.route.prepareRecovery(),Long.MAX_VALUE);
            Consent c=s.route.takeConsent();ok(c!=null&&c.cleanRecovery,"distinct actual clean obstruction consent");
            s.mode("rwx------");s.cpu(s.route.confirm(c,true),-25);ok(s.route.hasLease(),"repair retains CPU before separate normal close");s.closeClean();
        }
    }
    static void partialProof(Path dir)throws Exception{
        try(Session s=new Session(dir)){
            s.open(true,0);s.attach();s.aim(-1.5f);s.frame();s.backend.partialProof=true;s.api.entryFault=Kind.EDIT;
            Command e=s.route.edit(1);CommandResult<EditableScene3DExecution.Reply> fail=await(s.gl.submit(e));
            ok(fail.state==CommandState.RESULT&&fail.value.status==-13,"actual EGL fault");
            Retirement p=s.loop.revokeAndDrain(s.lease);
            ok(!p.clean()&&p.quarantined&&p.mode==RetireMode.UNVERIFIED&&p.nativeClear&&!p.eglClean&&s.route.state().generation()==0,"context destroyed native clear, full EGL cleanup proof withheld");
            ok(!s.gl.cleanScope()&&!s.loop.canSelectSize()&&s.route.close()==null&&s.route.open(new Open(true,SEED,X,Y,Z,FX,FY,FZ,0))==null,"no CPU close or takeover after incomplete cleanup proof");
            // Intentionally retained native CPU lease in this last test:
            // don't manufacture cleanup or force a process-restart fallback.
        }
    }
    static byte[] oldDigest(long[] v){ByteBuffer b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=11;i<15;i++)b.putLong(v[i]);return b.array();}
    static SortedMap<String,byte[]> files(Path p)throws Exception{
        SortedMap<String,byte[]> out=new TreeMap<>();try(var paths=Files.walk(p)){for(Path f:paths.toArray(Path[]::new))if(Files.isRegularFile(f))out.put(p.relativize(f).toString(),Files.readAllBytes(f));}return out;
    }
    static void oldIsolation(Path dir)throws Exception{
        System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");
        ok(TypedSectionViewerActivity.nativeHostStart()&&MainActivity.nativeSurfaceCreated(),"old legacy actual");MainActivity.nativeResize(160,120);
        ok(MainActivity.nativeSetMaterial(6),"old legacy selection");byte[] vxl=MainActivity.nativeSave();TypedSectionViewerActivity.nativeHostStop();
        long old=nativeEditableOpen(new Context(dir.toFile()),true,-1,-1);
        ok(old>0&&EditableHostEgl.create(0)&&nativeEditableRendererCreate(old,1)==0,"old actual SWD1 owner");
        ok(nativeEditableFrame(old,1,0,0,0,0,.5f,false,160,120)==0,"old SWD1 aim");
        long[] oa=nativeEditableInfo(old);ok(nativeEditableSelect(old,1,7)==0&&nativeEditableEdit(old,1,oa[5],oa[4],oa[23],2)==0,"old SWD1 actual amber edit");
        oa=nativeEditableInfo(old);ok(nativeEditableSave(old,1,oa[5],oa[4],oldDigest(oa))==0,"old SWD1 exact save");
        ok(nativeEditableRelease(old,1)==0&&EditableHostEgl.destroy(0),"old SWD1 parked");long[] oldState=nativeEditableInfo(old);
        SortedMap<String,byte[]> oldFiles=files(dir.resolve("opencore-swd-private-v1"));
        long ro=nativeSceneOpen(41,0,0,0,19.2f,14.001f,28,0);ok(ro>0&&Scene3DPresentHostEgl.create(false,160,120),"old read-only actual owner");
        ok(nativeSceneRendererCreate(ro,1,160,120)==0,"old read-only create");long rr=nativeSceneDefaultAcquire(ro,1,160,120);long[] ra=nativeScenePresentInfo(ro);
        ok(rr>0&&nativeSceneDraw(ro,1,ra[6])==0,"old read-only draw");ra=nativeScenePresentInfo(ro);
        ok(nativeScenePresentDefault(ro,1,ra[6],ra[56],rr,0)==0,"old actual read-only swap");byte[] priorPixels=Scene3DHostEgl.snapshot(ro,1,false);
        ok(nativeSceneDefaultRetire(ro,1,rr)==0&&nativeSceneRelease(ro,1)==0&&Scene3DPresentHostEgl.destroy(),"old read-only CPU parked");long[] roState=nativeScenePresentInfo(ro);
        normal(dir);
        ok(Arrays.equals(oldState,nativeEditableInfo(old))&&Arrays.equals(roState,nativeScenePresentInfo(ro)),"old parked owners unchanged across repeated glue open/close");
        SortedMap<String,byte[]> later=files(dir.resolve("opencore-swd-private-v1"));
        ok(oldFiles.keySet().equals(later.keySet()),"old file set unchanged");for(String k:oldFiles.keySet())ok(Arrays.equals(oldFiles.get(k),later.get(k)),"old exact bytes");
        ok(nativeEditableClose(old,oldState[5],oldState[4])==0,"old SWD1 strict close");
        ok(Scene3DPresentHostEgl.create(false,160,120)&&nativeSceneRendererCreate(ro,2,160,120)==0,"old read-only resume");
        rr=nativeSceneDefaultAcquire(ro,2,160,120);ra=nativeScenePresentInfo(ro);
        ok(rr>0&&nativeSceneDraw(ro,2,ra[6])==0&&Arrays.equals(priorPixels,Scene3DHostEgl.snapshot(ro,2,false)),"old read-only exact same-camera RGBA+D24");
        ok(nativeSceneDefaultRetire(ro,2,rr)==0&&nativeSceneRelease(ro,2)==0&&Scene3DPresentHostEgl.destroy(),"old read-only strict retire");ra=nativeScenePresentInfo(ro);ok(nativeSceneClose(ro,ra[6])==0,"old read-only strict close");
        ok(TypedSectionViewerActivity.nativeHostStart()&&MainActivity.nativeSurfaceCreated(),"old legacy resumes");MainActivity.nativeResize(160,120);
        ok(MainActivity.nativeActiveSlot()==0&&MainActivity.nativeGetMaterial()==6&&Arrays.equals(vxl,MainActivity.nativeSave()),"old unchanged VXL/material");TypedSectionViewerActivity.nativeHostStop();
    }
    public static void main(String[] args)throws Exception{
        Path root=Path.of(args[0]);oldIsolation(folder(root,"coexist"));heldEdit(folder(root,"held"));noNativeAndFault(folder(root,"fault"));partialProof(folder(root,"partial"));
        System.out.println("PASS "+checks+" actual owner glue checks, "+nativeCalls+" exact native calls, "+created+"/"+destroyed+" EGL creates/destroys, "+draws+" private draws, "+swaps+" accepted pbuffer swaps, "+edits+" stamped edits; includes directed synthetic proof withholding; no phone");
    }
}
