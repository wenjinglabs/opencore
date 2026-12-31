// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.OriginalScene3DPreview.*;
import static io.opencore.voxelpreview.Scene3DPresentHostEgl.*;

/** Test-only actual Mesa/JDK pbuffer seam. The backend uses the trusted host
 * EGL helper; not Android EGL14, not a real window or physical display. */
public final class EglOwnerHostTest {
    static int checks,swaps,pixels;
    static synchronized void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why);}
    static void eq(long a,long b,String why){ok(a==b,why+" got="+a+" expected="+b);}
    static <T>T get(CompletableFuture<T> f)throws Exception{return f.get(15,TimeUnit.SECONDS);}
    static long[] info(long s){long[] v=nativeScenePresentInfo(s);ok(v!=null&&v.length==132&&v[1]==s,"actual Info132");return v;}
    static final class Backend implements EglOwnerLoop.Backend<String> {
        Thread owner;boolean live,destroyed;
        static final class H implements EglOwnerLoop.EglHandle{}
        H active;
        void thread(){if(owner==null)owner=Thread.currentThread();ok(owner==Thread.currentThread(),"exact owner thread");}
        public EglOwnerLoop.Creation create(String nominal,EglOwnerLoop.Size size){thread();ok(!live&&active==null,"no duplicate actual EGL");destroyed=false;
            if(!Scene3DPresentHostEgl.create(false,size.width,size.height))return EglOwnerLoop.Creation.uncertain("host creation unknown");live=true;active=new H();return EglOwnerLoop.Creation.ready(active);}
        // Host helper has no standalone exact current getter. The actual
        // native renderer/default route separately verifies actual current EGL.
        public boolean current(EglOwnerLoop.EglHandle h,String nominal,EglOwnerLoop.Size size){thread();return live&&h==active;}
        public EglOwnerLoop.Teardown destroy(EglOwnerLoop.EglHandle h){thread();ok(live&&h==active,"exact owned actual handle");boolean ended=Scene3DPresentHostEgl.destroy();destroyed=ended;if(ended){live=false;active=null;}return ended?EglOwnerLoop.Teardown.proved():EglOwnerLoop.Teardown.failed("host EGL teardown unknown");}
    }
    static final class Attachment implements EglOwnerLoop.NativeAttachment {
        final Backend e;final long s,g;long route;int releases,losts,scopes;
        Attachment(Backend e,long s,long g){this.e=e;this.s=s;this.g=g;}
        public boolean releaseWhileCurrent(){e.thread();ok(e.live,"normal release before actual context destroy");releases++;if(route>0&&nativeSceneDefaultRetire(s,g,route)!=0)return false;
            if(nativeSceneRelease(s,g)!=0)return false;long[] v=info(s);return v[2]==0&&v[113]==0;}
        public boolean afterKnownContextDestroyed(){e.thread();ok(e.destroyed&&!e.live,"actual context proof before native lost");losts++;if(info(s)[2]==g&&nativeSceneContextLost(s,g)!=0)return false;long[]v=info(s);return v[2]==0&&v[113]==0;}
        public boolean afterCleanEglTeardown(){e.thread();scopes++;return e.destroyed&&!e.live&&info(s)[2]==0;}
        EglOwnerLoop.NativeAttach attach(EglOwnerLoop.Size z){e.thread();int r=nativeSceneRendererCreate(s,g,z.width,z.height);if(r==0&&info(s)[2]==g)return EglOwnerLoop.NativeAttach.ready(this);if(info(s)[2]==g)return EglOwnerLoop.NativeAttach.reservedUnusable(this);return EglOwnerLoop.NativeAttach.unknown();}
    }
    static EglOwnerLoop.OwnerToken attach(EglOwnerLoop<String> l,EglOwnerLoop.SurfaceLease<String> lease,Attachment a)throws Exception{EglOwnerLoop.AttachOutcome x=get(l.attach(lease,a::attach));ok(x.state==EglOwnerLoop.AttachState.ATTACHED&&l.currentOwner(x.owner),"real attach");return x.owner;}
    static void acquire(EglOwnerLoop<String> l,EglOwnerLoop.OwnerToken t,Attachment a,EglOwnerLoop.Size z)throws Exception{
        EglOwnerLoop.CommandResult<Long> r=get(l.command(t,()->{a.e.thread();a.route=nativeSceneDefaultAcquire(a.s,a.g,z.width,z.height);return EglOwnerLoop.CommandReply.keep(a.route);}));
        ok(r.state==EglOwnerLoop.CommandState.RESULT&&r.value>0&&l.currentOwner(t),"one explicit default lease");}
    static void drawPresent(EglOwnerLoop<String> l,EglOwnerLoop.OwnerToken t,Attachment a,EglOwnerLoop.Size z)throws Exception{
        EglOwnerLoop.CommandResult<Integer> d=get(l.command(t,()->{long[]v=info(a.s);return EglOwnerLoop.CommandReply.keep(nativeSceneDraw(a.s,a.g,v[6]));}));
        ok(d.state==EglOwnerLoop.CommandState.RESULT&&d.value==0&&l.currentOwner(t),"explicit draw complete");
        EglOwnerLoop.CommandResult<Boolean> p=get(l.command(t,()->{long[]v=info(a.s);byte[]b=Scene3DHostEgl.snapshot(a.s,a.g,false);ok(b!=null&&b.length==z.width*z.height*8,"actual source bytes");
            eq(inject(a.s,a.g,a.route,0),0,"capture exact pre-swap");eq(nativeScenePresentDefault(a.s,a.g,v[6],v[56],a.route,v[130]),0,"actual one swap");long[]after=info(a.s);eq(after[130],v[130]+1,"one accepted sequence");eq(after[129],v[129]+1,"one EGL attempt");eq(after[119],1,"exact CPU-current source receipt");
            byte[] color=color(a.s,a.g,a.route);ok(Arrays.equals(color,Arrays.copyOf(b,z.width*z.height*4)),"default pre-swap color exact");pixels+=color.length/4;swaps++;return EglOwnerLoop.CommandReply.keep(true);}));
        ok(p.state==EglOwnerLoop.CommandState.RESULT&&p.value&&l.currentOwner(t),"current owner receipt usable for route (not display)");}
    public static void main(String[]args)throws Exception{
        long s=nativeSceneOpen(41,0,0,0,19.2f,14.001f,28,0);ok(s>0,"actual CPU session");Backend b=new Backend();EglOwnerLoop<String> l=new EglOwnerLoop<>(b,2);EglOwnerLoop.Size z=new EglOwnerLoop.Size(160,120);
        EglOwnerLoop.SurfaceLease<String> lease=l.availableSurface("pbuffer-A",z);Attachment a=new Attachment(b,s,1);EglOwnerLoop.OwnerToken t=attach(l,lease,a);acquire(l,t,a,z);drawPresent(l,t,a,z);
        EglOwnerLoop.CommandResult<Long> shift=get(l.command(t,()->{long[]v=info(s);return EglOwnerLoop.CommandReply.keep(nativeSceneBeginShift(s,a.g,v[6],1,0,0));}));ok(shift.state==EglOwnerLoop.CommandState.RESULT&&shift.value>0,"actual CPU pending shift");
        long[] pending=info(s);EglOwnerLoop.Retirement r=get(l.release(t));ok(r.clean()&&r.mode==EglOwnerLoop.RetireMode.VERIFIED_RELEASE&&a.releases==1&&a.losts==0&&a.scopes==1,"normal actual release then full context cleanup");long[]reopened=info(s);eq(reopened[6],pending[6],"CPU scene unchanged"); 
        // Explicit reopen, no implicit cancel/commit or second engine.
        Attachment a2=new Attachment(b,s,2);EglOwnerLoop.OwnerToken t2=attach(l,lease,a2);eq(get(l.command(t,()->{throw new AssertionError("old owner ran");})).state.ordinal(),EglOwnerLoop.CommandState.REFUSED_BEFORE_EXECUTION.ordinal(),"stale exact owner");
        EglOwnerLoop.CommandResult<Integer> cancel=get(l.command(t2,()->EglOwnerLoop.CommandReply.keep(nativeSceneCancel(s,a2.g,shift.value))));ok(cancel.state==EglOwnerLoop.CommandState.RESULT&&cancel.value==0,"explicit old pending token retained, user cancel only");
        acquire(l,t2,a2,z);drawPresent(l,t2,a2,z);
        EglOwnerLoop.CommandResult<Integer> fail=get(l.command(t2,()->{long[]v=info(s);eq(inject(s,a2.g,a2.route,1),0,"actual GL failure injection");int code=nativeScenePresentDefault(s,a2.g,v[6],v[56],a2.route,v[130]);long[]after=info(s);eq(code,-13,"actual ambiguous GL failure");eq(after[130],v[130],"no accepted swap");eq(after[129],v[129],"no EGL call after GL failure");return EglOwnerLoop.CommandReply.retire(code,true);}));
        ok(fail.state==EglOwnerLoop.CommandState.RESULT&&fail.value==-13&&!l.currentOwner(t2),"real fault revokes owner before UI publication");
        for(int i=0;i<300&&!l.canSelectSize();i++)Thread.sleep(10);r=l.lastRetirement();ok(r!=null&&r.clean()&&r.mode==EglOwnerLoop.RetireMode.KNOWN_CONTEXT_DESTROYED&&a2.releases==0&&a2.losts==1&&a2.scopes==1,"real explicit EGL destroy before known native context loss");
        ok(l.canDispose()&&l.shutdownClean(2000),"actual no owner resources before shutdown");eq(nativeSceneClose(s,info(s)[6]),0,"explicit CPU close");ok(nativeScenePresentInfo(s)==null,"closed");
        System.out.println("PASS actual JDK/Mesa owner-thread JNI pbuffer seam checks="+checks+" swaps="+swaps+" exactPreSwapPixels="+pixels+"; pending retained, stale refused, GL fault actual known loss; no Android window/display");
    }
}
