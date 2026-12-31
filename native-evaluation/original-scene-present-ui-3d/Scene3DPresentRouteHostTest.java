package io.opencore.voxelpreview;
import java.util.*;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.OriginalScene3DPreview.nativeScenePresentInfo;
import static io.opencore.voxelpreview.Scene3DPresentHostEgl.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;

final class Scene3DPresentRouteHostTest {
    static int checks,parsed,commands,accepted,pixels,malformed;
    static void ok(boolean condition){checks++;if(!condition)throw new AssertionError("present route "+checks);}
    static final class Adapter implements Scene3DRoute.Native {
        final Scene3DPresentJniAdapter real=new Scene3DPresentJniAdapter();Scene3DRoute route;
        boolean lose,loseAfterCommand,loseAfterCreate,throwAfterCommand,revokeBefore,revokeAfter,revokeDuringAttach;SurfaceScope revoke;
        int calls;long lastStatus;
        public long open(OpenSpec o){return real.open(o);}
        public int create(long s,long g,int w,int h){
            int status=real.create(s,g,w,h);
            if(loseAfterCreate){loseAfterCreate=false;lose=true;}
            if(revokeDuringAttach){revokeDuringAttach=false;ok(route.revokeSurface(revoke));}
            return status;
        }
        public long command(long s,long g,Scene3DPresentInfo before,Action action){
            calls++;commands++;long status=real.command(s,g,before,action);lastStatus=status;
            if(loseAfterCommand){loseAfterCommand=false;lose=true;}
            if(revokeAfter){revokeAfter=false;ok(route.revokeSurface(revoke));}
            if(throwAfterCommand){throwAfterCommand=false;throw new IllegalStateException("synthetic lost native return");}
            return status;
        }
        public int release(long s,long g){return real.release(s,g);}
        public int knownLost(long s,long g){return real.knownLost(s,g);}
        public int close(long s,long rev){return real.close(s,rev);}
        public long[] info(long s){
            if(lose){lose=false;return null;}
            long[] v=real.info(s);
            if(v!=null){parsed++;if(Scene3DPresentInfo.checked(v,s)==null)throw new AssertionError("invalid Info132 "+Arrays.toString(v));}
            if(revokeBefore){revokeBefore=false;ok(route.revokeSurface(revoke));}
            return v;
        }
    }
    static Scene3DRoute open(Adapter a,int profile){
        Scene3DRoute r=a.route=new Scene3DRoute(a);r.foreground(true);
        OpenTicket o=r.prepareOpen(new OpenSpec(41,0,0,0,19.2f,14.001f,28,profile));
        ok(o!=null&&r.openWorker(o)>0&&!r.blocked()&&r.authoritative().generation()==0);return r;
    }
    static final class Active {
        final SurfaceScope surface;final Context context;
        Active(SurfaceScope s,Context c){surface=s;context=c;}
    }
    static Active attach(Scene3DRoute r,Adapter a,boolean depth,int actualW,int selectedW,int h,boolean revokeDuring){
        SurfaceScope s=r.selectSurface(selectedW,h);ok(s!=null&&r.selectSurface(selectedW,h)==null);
        a.revoke=s;a.revokeDuringAttach=revokeDuring;
        AttachTicket t=r.prepareAttach(s);ok(t!=null&&r.prepareAttach(s)==null);
        ok(create(depth,actualW,h));
        Context c=r.attachGl(t);ok(c!=null&&c.surface()==s&&r.ownerContext()==c&&!r.blocked()&&r.authoritative().width()==selectedW);
        return new Active(s,c);
    }
    static Completion run(Scene3DRoute r,Action a,long expected){
        Command c=r.prepare(a);ok(c!=null);Completion q=r.executeGl(c);
        if(q==null)throw new AssertionError("no completion "+a.kind+" blocked="+r.blocked()+" state="+r.authoritative().revision());
        ok(expected==Long.MAX_VALUE?q.status>0:q.status==expected);ok(q.snapshot==r.authoritative()&&r.takeCompletion(q)==q&&r.takeCompletion(q)==null);
        return q;
    }
    static void draw(Scene3DRoute r,Active a){
        run(r,Action.simple(DRAW),0);ok(r.hasFreshOffscreen());
        byte[] off=Scene3DHostEgl.snapshot(r.lease(),a.context.generation(),false),ref=Scene3DHostEgl.snapshot(r.lease(),a.context.generation(),true);
        ok(off!=null&&Arrays.equals(off,ref));
    }
    static void present(Scene3DRoute r,Active a){
        Scene3DPresentInfo b=r.authoritative();long route=b.routeSerial(),prev=b.swapsAccepted();
        ok(inject(r.lease(),a.context.generation(),route,0)==0);
        Completion c=run(r,Action.simple(PRESENT_DEFAULT),0);ok(r.hasFreshAcceptedSwap()&&c.snapshot.swapsAccepted()==prev+1&&c.snapshot.swapCpuCurrent());
        byte[] src=Scene3DHostEgl.snapshot(r.lease(),a.context.generation(),false);
        byte[] actual=color(r.lease(),a.context.generation(),route);
        ok(src!=null&&actual!=null&&Arrays.equals(Arrays.copyOf(src,actual.length),actual));
        accepted++;pixels+=actual.length/4;
    }
    static void retire(Scene3DRoute r,Active a,boolean actualLost){
        r.foreground(false);ok(r.revokeSurface(a.surface));
        ok(!r.surfaceActuallyDestroyed(a.surface)&&r.selectSurface(160,120)==null);
        if(actualLost){
            ok(r.contextActuallyLost(a.context)==-4);ok(destroy());ok(r.contextActuallyLost(a.context)==0);
        }else{
            if(r.authoritative().routePresent()){
                ok(r.releaseGl(a.context)==-3&&r.retireDefaultGl(a.context)==0&&!r.authoritative().routePresent());
            }
            ok(r.releaseGl(a.context)==0);
            // Native Release != actual destroyed EGL. No new scope even while foreground until exact proof.
            r.foreground(true);ok(r.selectSurface(160,120)==null&&r.prepareClose()==null);r.foreground(false);ok(destroy());
        }
        ok(r.ownerContext()==null&&r.surfaceActuallyDestroyed(a.surface)&&!r.surfaceActuallyDestroyed(a.surface));
        r.foreground(true);
    }
    static void close(Scene3DRoute r){
        CpuTicket close=r.prepareClose();ok(close!=null&&r.executeCpu(close)==0&&r.takeCpuCompletion(close).status==0&&r.lease()==0);
    }
    static void corrupt(Scene3DRoute r){
        long s=r.lease();long[] raw=nativeScenePresentInfo(s);ok(raw!=null&&raw.length==132);
        Scene3DPresentInfo frozen=Scene3DPresentInfo.checked(raw,s);ok(frozen!=null&&frozen.swapReceiptPresent());
        for(int i=112;i<132;i++){long[] a=raw.clone();a[i]=Long.MIN_VALUE;ok(Scene3DPresentInfo.checked(a,s)==null);malformed++;}
        for(int i:new int[]{112,113,115,116,117,118,119,120,122,123,124,125,126,127,128,129,130,131}){
            long[] a=raw.clone();a[i]=Long.MAX_VALUE;ok(Scene3DPresentInfo.checked(a,s)==null);malformed++;
        }
        long[] a=raw.clone();a[119]=0;ok(Scene3DPresentInfo.checked(a,s)==null);malformed++;
        a=raw.clone();a[120]--;ok(Scene3DPresentInfo.checked(a,s)==null);malformed++;
        a=raw.clone();a[126]+=4;ok(Scene3DPresentInfo.checked(a,s)==null);malformed++;
        a=raw.clone();a[113]=0;ok(Scene3DPresentInfo.checked(a,s)==null);malformed++;
        ok(Scene3DPresentInfo.checked(Arrays.copyOf(raw,112),s)==null&&Scene3DPresentInfo.checked(Arrays.copyOf(raw,133),s)==null);
        raw[112]=999;ok(frozen.at(112)==1);
    }
    static void actual(int profile)throws Exception{
        Adapter n=new Adapter();Scene3DRoute r=open(n,profile);
        // Actual unsupported depth config and actual wrong size; no fallback.
        Active depth=attach(r,n,true,160,160,120,false);run(r,Action.simple(DEFAULT_ACQUIRE),-17);
        ok(r.prepare(Action.simple(DRAW))==null);retire(r,depth,false);
        Active size=attach(r,n,false,161,160,120,false);run(r,Action.simple(DEFAULT_ACQUIRE),-1);
        ok(r.prepare(Action.simple(DEFAULT_ACQUIRE))==null);retire(r,size,false);
        Active a=attach(r,n,false,160,160,120,false);
        ok(!r.revokeSurface(size.surface)); // stale old holder callback cannot revoke new actual scope
        ok(r.prepare(Action.simple(PRESENT_DEFAULT))==null);
        long serial=run(r,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE).status;
        ok(r.prepare(Action.simple(DEFAULT_ACQUIRE))==null&&r.prepare(Action.simple(PRESENT_DEFAULT))==null);
        draw(r,a);present(r,a);corrupt(r);
        // Deliberate same-front present gets a new CAS expected count; stale queued
        // attempt object and stale callback do not cause second acceptance.
        Command c=r.prepare(Action.simple(PRESENT_DEFAULT));ok(c!=null);
        Completion receipt=r.executeGl(c);ok(receipt!=null&&receipt.status==0&&r.executeGl(c)==null);
        r.foreground(false);r.foreground(true);ok(r.takeCompletion(receipt)==null&&!r.hasFreshAcceptedSwap()&&r.prepare(Action.simple(PRESENT_DEFAULT))==null);
        draw(r,a);present(r,a);
        // Actual foreign thread cannot invoke native adapter through model.
        Command q=r.prepare(Action.simple(PRESENT_DEFAULT));int calls=n.calls;AtomicReference<Completion> wrong=new AtomicReference<>();
        final Command foreign=q;Thread th=new Thread(()->wrong.set(r.executeGl(foreign)));th.start();th.join();ok(wrong.get()==null&&n.calls==calls&&r.cancelQueued(q));
        run(r,Action.look(.03f,0),0);ok(!r.hasFreshAcceptedSwap()&&!r.hasFreshOffscreen()&&r.prepare(Action.simple(PRESENT_DEFAULT))==null);
        draw(r,a);present(r,a);
        // Existing private RGBA+D24 copy still independent of live default route.
        run(r,Action.copyTarget(153600),Long.MAX_VALUE);run(r,Action.simple(COPY),0);
        ok(Arrays.equals(Scene3DHostEgl.snapshot(r.lease(),a.context.generation(),false),Scene3DHostEgl.snapshotCopy(r.lease(),a.context.generation())));
        run(r,Action.simple(COPY_CLOSE),0);ok(r.hasFreshAcceptedSwap());
        // Existing pending transaction remains private; still same committed frame.
        run(r,Action.shift(1,0,0),Long.MAX_VALUE);run(r,Action.simple(STAGE),0);
        present(r,a);run(r,Action.simple(CANCEL),0);
        // Lost result of real accepted swap: exact read-only accepted+1,
        // no repeated swap/receipt success callback, explicit fresh draw needed.
        draw(r,a);long before=r.authoritative().swapsAccepted();
        q=r.prepare(Action.simple(PRESENT_DEFAULT));n.loseAfterCommand=true;
        ok(r.executeGl(q)==null&&r.blocked()&&!r.hasFreshAcceptedSwap()&&n.lastStatus==0);
        ok(r.reconcileMissing()&&!r.blocked()&&r.authoritative().swapsAccepted()==before+1&&!r.hasFreshAcceptedSwap());
        ok(r.prepare(Action.simple(PRESENT_DEFAULT))==null);draw(r,a);present(r,a);
        before=r.authoritative().swapsAccepted();q=r.prepare(Action.simple(PRESENT_DEFAULT));n.throwAfterCommand=true;
        ok(r.executeGl(q)==null&&n.lastStatus==0&&!r.blocked()&&r.authoritative().swapsAccepted()==before+1&&!r.hasFreshAcceptedSwap());
        ok(r.prepare(Action.simple(PRESENT_DEFAULT))==null);draw(r,a);present(r,a);
        // Resize/SurfaceDestroyed before final authorization prevents send.
        q=r.prepare(Action.simple(PRESENT_DEFAULT));calls=n.calls;n.revokeBefore=true;
        ok(r.executeGl(q)==null&&n.calls==calls&&!r.hasFreshAcceptedSwap()&&!r.hasFreshOffscreen());
        ok(r.selectSurface(320,240)==null&&r.prepare(Action.simple(DRAW))==null&&!r.surfaceActuallyDestroyed(a.surface));
        retire(r,a,false);
        // Different actual surface scope; old callback cannot invalidate it.
        Active b=attach(r,n,false,160,160,120,false);
        ok(!r.revokeSurface(a.surface));long serial2=run(r,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE).status;ok(serial2>serial);
        draw(r,b);present(r,b);
        // Actual foreign draw/read surface mismatch, refusal no swap and
        // invalidated current receipt. No same-generation auto rebind retry.
        before=r.authoritative().swapsAccepted();ok(bind(1,0));run(r,Action.simple(PRESENT_DEFAULT),-16);
        ok(r.authoritative().swapsAccepted()==before&&!r.hasFreshAcceptedSwap()&&r.prepare(Action.simple(PRESENT_DEFAULT))==null);
        ok(bind(0,0));retire(r,b,false);
        Active d=attach(r,n,false,160,160,120,false);run(r,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE);draw(r,d);present(r,d);
        // Scope revocation after actual authorization can complete exactly
        // once in native but must not publish late accepted swap.
        before=r.authoritative().swapsAccepted();q=r.prepare(Action.simple(PRESENT_DEFAULT));n.revokeAfter=true;
        ok(r.executeGl(q)==null&&r.authoritative().swapsAccepted()==before+1&&!r.hasFreshAcceptedSwap()&&r.prepare(Action.simple(DRAW))==null);
        retire(r,d,false);
        Active e=attach(r,n,false,160,160,120,false);long route=run(r,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE).status;draw(r,e);present(r,e);
        // Actual GL ambiguity after blit: refuse, no accepted new receipt, no reset/retry/default retire.
        before=r.authoritative().swapsAccepted();ok(inject(r.lease(),e.context.generation(),route,1)==0);
        run(r,Action.simple(PRESENT_DEFAULT),-13);ok(!r.hasFreshAcceptedSwap()&&r.authoritative().swapsAccepted()==before&&r.authoritative().fault()==2&&r.retireDefaultGl(e.context)==-4);
        retire(r,e,true);
        Active f=attach(r,n,false,160,160,120,false);route=run(r,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE).status;draw(r,f);present(r,f);
        // Actual failed EGL call after color-copy: accepted unchanged, no false physical presentation.
        before=r.authoritative().swapsAccepted();ok(inject(r.lease(),f.context.generation(),route,2)==0);
        run(r,Action.simple(PRESENT_DEFAULT),-13);ok(r.authoritative().swapsAccepted()==before&&!r.authoritative().swapReceiptPresent()&&r.authoritative().fault()==2);
        retire(r,f,true);close(r);
    }
    static void lateAttach(){
        Adapter n=new Adapter();Scene3DRoute r=open(n,0);
        Active a=attach(r,n,false,160,160,120,true);
        ok(r.prepare(Action.simple(DEFAULT_ACQUIRE))==null&&!r.hasFreshOffscreen()&&r.selectSurface(320,240)==null);
        retire(r,a,false);close(r);
    }
    static void lostRetire(){
        Adapter n=new Adapter();Scene3DRoute r=open(n,0);Active a=attach(r,n,false,160,160,120,false);
        run(r,Action.simple(DEFAULT_ACQUIRE),Long.MAX_VALUE);draw(r,a);present(r,a);
        r.foreground(false);ok(r.revokeSurface(a.surface));n.loseAfterCommand=true;
        ok(r.retireDefaultGl(a.context)==-14&&r.blocked()&&r.releaseGl(a.context)==-4);
        ok(r.reconcileDefaultRetire()&&!r.blocked()&&!r.authoritative().routePresent());
        ok(r.releaseGl(a.context)==0&&destroy()&&r.surfaceActuallyDestroyed(a.surface));
        r.foreground(true);close(r);
    }
    public static void main(String[] args)throws Exception{
        actual(0);actual(1);lateAttach();lostRetire();
        System.out.println("PASS "+checks+" actual Info132/presentation-route assertions, "+commands+" JNI commands, "+parsed+" atomic strict reports, "+malformed+" hostile vector rejects, "+accepted+" actual accepted pbuffer swaps and "+pixels+" exact pre-swap RGBA pixels; no display claim");
    }
}
