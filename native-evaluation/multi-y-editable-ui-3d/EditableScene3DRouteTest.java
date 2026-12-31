package io.opencore.voxelpreview;

import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EditableScene3DInfoTest.*;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;

/** Fake owner/CPU ports. No actual EGL, JNI, disk or UI. */
final class EditableScene3DRouteTest {
    static int count;
    static void yes(boolean x){count++;if(!x)throw new AssertionError("route "+count);}
    static final class Fixture implements AutoCloseable {
        final ExecutorService cpu=Executors.newSingleThreadExecutor(),gl=Executors.newSingleThreadExecutor();
        final Thread cpuThread,glThread;final EditableScene3DRoute r;Surface s;
        Fixture()throws Exception{
            cpuThread=cpu.submit(Thread::currentThread).get();glThread=gl.submit(Thread::currentThread).get();
            r=new EditableScene3DRoute(cpuThread);r.foreground(true);
        }
        <T>T onCpu(Callable<T> c)throws Exception{return cpu.submit(c).get();}
        <T>T onGl(Callable<T> c)throws Exception{return gl.submit(c).get();}
        Dispatch auth(Command c)throws Exception{
            yes(c!=null&&r.authorize(c)==null);
            Dispatch d=(c.surface==null?onCpu(()->r.authorize(c)):onGl(()->r.authorize(c)));
            yes(d!=null&&d.command==c);return d;
        }
        Completion settle(Dispatch d,long code,long[] a)throws Exception{
            yes(r.settle(d,code,a)==null); // UI can't consume worker result
            return d.command.surface==null?onCpu(()->r.settle(d,code,a)):onGl(()->r.settle(d,code,a));
        }
        Completion call(Command c,long code,long[] a)throws Exception{
            Completion out=settle(auth(c),code,a);yes(out!=null&&out.nativeStatus==code);yes(onCpu(()->r.takeCompletion(out))==null);yes(r.takeCompletion(out)==out&&r.takeCompletion(out)==null);return out;
        }
        void open()throws Exception{
            call(r.open(spec()),11,base(0));yes(r.hasLease()&&r.state().lease()==11&&r.open(spec())==null);
        }
        void attach()throws Exception{
            s=r.reserveSurface(glThread,160,120);yes(s!=null&&r.reserveSurface(glThread,160,120)==null);
            call(r.attach(s),0,renderer(0));call(r.acquire(),1,acquired(0));
        }
        void swap()throws Exception{
            yes(r.present()==null&&r.edit(1)==null);call(r.draw(),0,drawn(0));call(r.present(),0,swapped(0));yes(r.canEdit()&&r.present()==null);
        }
        void teardown(long[] from)throws Exception{
            yes(r.revokeSurface(s)&&r.reserveSurface(glThread,160,120)==null&&r.contextLost(s)==null);
            long[] a=from.clone();a[108]=0;Arrays.fill(a,113,132,0);a[152]=0;
            Command c=onGl(()->r.retire(s));yes(c!=null);
            yes(settle(auth(c),0,a)==null);yes(r.state().generation()==1&&!r.state().route());
            c=onGl(()->r.release(s));yes(c!=null);yes(settle(auth(c),0,retired(a))==null);
            yes(r.reserveSurface(glThread,160,120)==null&&r.close()==null);
            yes(onGl(()->r.afterActualTeardown(s)));yes(r.state().generation()==0);
        }
        @Override public void close(){cpu.shutdownNow();gl.shutdownNow();}
    }
    static Open spec(){return new Open(true,-193721,-101,-2,99,8.2f,16.001f,12.2f,0);}
    static void ordinary()throws Exception{
        try(Fixture f=new Fixture()){
            f.open();f.attach();f.swap();
            Command e=f.r.edit(1);yes(e!=null&&f.r.edit(1)==null&&!f.r.canEdit());
            f.call(e,0,edited(0));yes(f.r.state().dirty()&&f.r.state().live()==2&&f.r.shift(1,0,0)==null&&f.r.edit(1)==null);
            Command save=f.r.save();yes(save!=null&&Arrays.equals(save.exactPriorDigest(),f.r.state().priorDigest()));
            byte[] copy=save.exactPriorDigest();copy[0]^=1;yes(!Arrays.equals(copy,save.exactPriorDigest()));
            Dispatch d=f.auth(save);yes(f.settle(d,0,null)==null&&f.r.blockedByUnknown()&&f.r.save()==null);
            long[] bad=saved(0);bad[198]=3;yes(!f.onGl(()->f.r.readback(d,bad)));
            yes(f.onGl(()->f.r.readback(d,saved(0)))&&!f.r.blockedByUnknown()&&!f.r.state().dirty()&&!f.r.canEdit());
            f.teardown(saved(0));f.call(f.r.close(),0,null);yes(!f.r.hasLease());
        }
    }
    static void stale()throws Exception{
        try(Fixture f=new Fixture()){
            f.open();f.attach();
            Command stale=f.r.draw();yes(stale!=null);f.r.foreground(false);f.r.foreground(true);
            yes(f.onGl(()->f.r.authorize(stale))==null);
            f.call(f.r.draw(),0,drawn(0));
            Dispatch p=f.auth(f.r.present());f.r.foreground(false);f.r.foreground(true);
            yes(f.settle(p,0,swapped(0))==null&&f.r.state().editMetadataEligible()&&!f.r.canEdit()&&f.r.edit(2)==null&&f.r.present()==null);
            // New completed draw + separately accepted transfer is required.
            long[] d=swapped(0);d[56]=d[67]=d[66]=d[70]=2;d[119]=d[152]=0;f.call(f.r.draw(),0,d);
            long[] s=d.clone();s[119]=s[152]=1;s[120]=s[122]=s[127]=s[128]=s[129]=s[130]=2;
            Command present=f.r.present();Dispatch sd=f.auth(present);long[] lie=s.clone();lie[127]=4;
            yes(f.settle(sd,0,lie)==null&&f.r.blockedByUnknown()&&f.r.edit(2)==null);
            yes(f.onGl(()->f.r.readback(sd,s))&&!f.r.canEdit()&&f.r.present()==null);
        }
        try(Fixture f=new Fixture()){
            Dispatch o=f.auth(f.r.open(spec()));yes(f.settle(o,11,null)==null&&f.r.hasLease()&&f.r.blockedByUnknown());
            long[] wrong=base(0);wrong[205]=99;
            yes(!f.onCpu(()->f.r.readback(o,wrong))&&f.r.open(spec())==null);
            yes(f.onCpu(()->f.r.readback(o,base(0)))&&!f.r.blockedByUnknown()&&f.r.hasLease());
            f.call(f.r.close(),0,null);
        }
        try(Fixture f=new Fixture()){
            f.open();f.s=f.r.reserveSurface(f.glThread,160,120);
            long[] fault=renderer(0);fault[53]=2;fault[73]=fault[75]=0;
            f.call(f.r.attach(f.s),-13,fault);
            yes(f.r.revokeSurface(f.s)&&f.onGl(()->f.r.release(f.s))==null&&f.onGl(()->f.r.contextLost(f.s))==null);
            yes(f.onGl(()->f.r.afterActualTeardown(f.s)));
            Command lost=f.onGl(()->f.r.contextLost(f.s));yes(lost!=null&&f.settle(f.auth(lost),0,retired(fault))==null);
            yes(f.r.state().generation()==0&&f.r.close()!=null);
        }
        try(Fixture f=new Fixture()){
            f.open();f.attach();f.swap();
            Dispatch d=f.auth(f.r.edit(1));f.onGl(()->{f.r.missingStatus(d);return true;});
            yes(f.r.blockedByUnknown()&&f.r.edit(1)==null&&f.r.save()==null&&f.r.revokeSurface(f.s)&&f.r.reserveSurface(f.glThread,160,120)==null);
            yes(f.onGl(()->f.r.afterActualTeardown(f.s))&&f.r.blockedByUnknown()&&f.r.hasLease()&&f.r.close()==null);
        }
    }
    static void discardConsent()throws Exception{
        try(Fixture f=new Fixture()){
            f.open();f.attach();f.swap();f.call(f.r.edit(1),0,edited(0));f.teardown(edited(0));
            yes(f.r.close()==null);
            long[] d=retired(edited(0));d[182]=d[183]=1;d[184]=d[185]=d[189]=2;d[186]=d[187]=1;d[190]=41;
            f.call(f.r.prepareDiscard(),1,d);yes(f.onCpu(()->f.r.takeConsent())==null);Consent c=f.r.takeConsent();yes(c!=null&&!c.cleanRecovery&&f.r.takeConsent()==null);
            long[] no=d.clone();Arrays.fill(no,182,191,0);
            f.call(f.r.confirm(c,false),-22,no);yes(f.r.confirm(c,true)==null&&f.r.hasLease());
            d[183]=2;f.call(f.r.prepareDiscard(),2,d);Consent stale=f.r.takeConsent();
            f.r.foreground(false);f.r.foreground(true);yes(f.r.confirm(stale,true)==null);
            d[183]=3;f.call(f.r.prepareDiscard(),3,d);Consent current=f.r.takeConsent();
            Command conf=f.r.confirm(current,true);yes(conf!=null&&f.r.confirm(current,true)==null);f.call(conf,0,null);yes(!f.r.hasLease());
        }
    }
    static void cleanRecovery()throws Exception{
        try(Fixture f=new Fixture()){
            f.open();long[] bad=base(0);bad[209]=bad[210]=1;bad[211]=-21;
            bad[212]=bad[213]=bad[214]=bad[215]=1;bad[216]=41;System.arraycopy(bad,142,bad,217,4);
            f.call(f.r.close(),-21,bad);yes(f.r.hasLease()&&f.r.prepareDiscard()==null);
            long[] token=bad.clone();token[221]=token[222]=token[223]=1;f.call(f.r.prepareRecovery(),1,token);yes(f.onGl(()->f.r.takeConsent())==null);
            Consent c=f.r.takeConsent();yes(c!=null&&c.cleanRecovery);
            f.call(f.r.confirm(c,false),-22,bad);yes(f.r.hasLease()&&f.r.confirm(c,true)==null);
            token[222]=2;f.call(f.r.prepareRecovery(),2,token);c=f.r.takeConsent();
            f.call(f.r.confirm(c,true),-25,base(0));yes(f.r.hasLease()&&f.r.prepareRecovery()==null);
            f.call(f.r.close(),0,null);yes(!f.r.hasLease());
        }
    }
    public static void main(String[] args)throws Exception{
        ordinary();stale();discardConsent();cleanRecovery();
        System.out.println("PASS "+count+" source-only typed route/owner/thread/consent/stale/unknown assertions; fake ports only");
    }
}
