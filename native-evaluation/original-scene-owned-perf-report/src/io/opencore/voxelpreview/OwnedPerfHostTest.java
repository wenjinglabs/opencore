// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.util.*;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;
import static io.opencore.voxelpreview.Scene3DPresentHostEgl.*;
import static io.opencore.voxelpreview.OriginalScene3DPreview.nativeScenePresentInfo;

/** Exact host-route integration and adversarial bounded measurement.
 * Actual pbuffer/JNI, plus explicitly controlled deterministic clocks and
 * synthetic receipt mutations for arithmetic/counter/replay boundaries.
 */
public final class OwnedPerfHostTest {
    static int checks,invalidCases;
    static synchronized void ok(boolean v,String m){checks++;if(!v)throw new AssertionError(m);}
    static void has(String s,String p){ok(s!=null&&s.contains(p),"missing expected "+p);}
    static void reason(String s,String r){
        has(s,"\"status\":\"invalid\"");has(s,"\"reason\":\""+r+"\"");
        for(String p:new String[]{"window_wall_ns","successful_operations","\"accepted_swaps\":","distinct_source_fronts","timing\":","named_bytes","render_profile","buffer_width","upload_bytes","owner_thread_cpu_ns"})
            ok(!s.contains(p),"invalid report contains partial metric "+p);
        invalidCases++;
    }
    static void privacy(String s){
        for(String p:new String[]{"lease\":","generation\":","owner_id","route_serial","surface_id","config_id","source_sequence","epoch\":","revision\":","position","coordinate","device","fps","physical","thermal","identifier","http://","https://"})
            ok(!s.toLowerCase(Locale.ROOT).contains(p),"private/unsupported field "+p);
        ok(s.length()<=8192,"report bound");
    }
    static final class FakeClock implements OwnedEglPerfWindow.Clock {
        long wall=-1000,cpu;
        public long wallNs(){return wall;}
        public long threadCpuNs(){return cpu;}
        void advance(long w,long c){wall+=w;cpu+=c;}
    }
    static final class Host {
        final Scene3DRoute r;final Context c;final SurfaceScope surface;
        Host(int profile){
            r=new Scene3DRoute(new Scene3DPresentJniAdapter());r.foreground(true);
            OpenTicket o=r.prepareOpen(new OpenSpec(41,0,0,0,19.2f,14.001f,28,profile));
            ok(o!=null&&r.openWorker(o)>0,"actual open");
            surface=r.selectSurface(160,120);ok(surface!=null,"selected actual buffer");
            AttachTicket t=r.prepareAttach(surface);ok(t!=null&&create(false,160,120),"actual context");
            c=r.attachGl(t);ok(c!=null&&r.ownerContext()==c,"actual typed owner");
            Completion ac=run(Action.simple(DEFAULT_ACQUIRE));ok(ac.status>0,"actual strict route acquire");
            warm();
        }
        Completion run(Action a){Command q=r.prepare(a);ok(q!=null,"queued actual command "+a.kind);
            Completion x=r.takeCompletion(r.executeGl(q));ok(x!=null,"actual one-use completion "+a.kind);return x;}
        void warm(){ok(run(Action.simple(DRAW)).status==0,"warm actual draw");ok(run(Action.simple(PRESENT_DEFAULT)).status==0&&r.hasFreshAcceptedSwap(),"warm actual accepted swap");}
        Scene3DPresentInfo info(){return r.authoritative();}
        long[] raw(){long[] p=nativeScenePresentInfo(r.lease());ok(p!=null&&p.length==132,"actual raw strict snapshot");return p;}
        void close(boolean uncertain){
            r.foreground(false);ok(r.revokeSurface(surface),"revoke exact UI scope");
            if(uncertain){ok(r.contextActuallyLost(c)==-4&&destroy()&&r.contextActuallyLost(c)==0,"known actual context loss only");}
            else {ok(r.retireDefaultGl(c)==0&&r.releaseGl(c)==0&&destroy(),"retire route then EGL");}
            ok(r.surfaceActuallyDestroyed(surface),"ack actual destroyed surface");r.foreground(true);
            CpuTicket t=r.prepareClose();ok(t!=null&&r.executeCpu(t)==0&&r.takeCpuCompletion(t).status==0,"explicit CPU close");
        }
    }
    static final class Transition {
        final OwnedEglPerfWindow.Kind k;final Scene3DPresentInfo before,after;
        Transition(OwnedEglPerfWindow.Kind k,Scene3DPresentInfo a,Scene3DPresentInfo b){this.k=k;before=a;after=b;}
    }
    static OwnedEglPerfWindow.Config config(int target,int max){return new OwnedEglPerfWindow.Config(target,max,120_000_000_000L);}
    static OwnedEglPerfWindow start(Scene3DPresentInfo i,FakeClock c,int target,int max){return OwnedEglPerfWindow.start(config(target,max),new OwnedEglPerfWindow.Scope(),c,i);}
    static boolean play(OwnedEglPerfWindow w,FakeClock clk,Transition t,long wall,long cpu){
        OwnedEglPerfWindow.Op k=w.begin(t.k,t.before);ok(k!=null,"valid exact timing ticket");clk.advance(wall,cpu);return w.finish(k,0,t.after,true);
    }
    static Scene3DPresentInfo checked(long[] raw){Scene3DPresentInfo v=Scene3DPresentInfo.checked(raw,raw[1]);ok(v!=null,"strict immutable real-derived Info");return v;}
    static String deterministic(List<Transition> t){
        FakeClock c=new FakeClock();OwnedEglPerfWindow w=OwnedEglPerfWindow.start(new OwnedEglPerfWindow.Config(3,9,1000),new OwnedEglPerfWindow.Scope(),c,t.get(0).before);
        for(int i=0;i<t.size();i++){c.advance(2,1);ok(play(w,c,t.get(i),(i+1)*10L,(i+1)*3L),"exact controlled timing");}
        ok(w.done()&&!w.rejected(),"exact target complete");String report=w.seal(t.get(t.size()-1).after);ok(w.seal(t.get(t.size()-1).after)==null,"single report take");
        has(report,"\"status\":\"ok\"");has(report,"\"successful_operations\":9");has(report,"\"accepted_swaps\":3");has(report,"\"distinct_source_fronts\":2");
        has(report,"\"window_wall_ns\":468");has(report,"\"window_owner_thread_cpu_ns\":144");has(report,"\"sum_ns\":450");has(report,"\"p99_nearest_rank_ns\":90");privacy(report);return report;
    }
    static String maxWindow(long[] baseline){
        FakeClock c=new FakeClock();Scene3DPresentInfo prev=checked(baseline);
        OwnedEglPerfWindow w=start(prev,c,256,256);
        long[] work=baseline.clone();
        for(int i=1;i<=256;i++){
            for(int k:new int[]{120,127,128,129,130})work[k]++;
            Scene3DPresentInfo next=checked(work);
            ok(play(w,c,new Transition(OwnedEglPerfWindow.Kind.PRESENT_DEFAULT,prev,next),i,i/2),"max bounded synthetic repeat");prev=next;
        }
        String r=w.seal(prev);has(r,"\"accepted_swaps\":256");has(r,"\"distinct_source_fronts\":1");has(r,"\"draw_operations\":0");has(r,"\"p99_nearest_rank_ns\":254");has(r,"\"max_ns\":256");privacy(r);return r;
    }
    static void hostile(List<Transition> t,long[] baseline){
        Transition first=t.get(0),present=t.get(4);
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow.Scope s=new OwnedEglPerfWindow.Scope();OwnedEglPerfWindow w=OwnedEglPerfWindow.start(config(3,8),s,c,first.before);
            s.revoke();ok(w.begin(first.k,first.before)==null,"revoked before call");reason(w.seal(null),"scope_revoked");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow.Scope s=new OwnedEglPerfWindow.Scope();OwnedEglPerfWindow w=OwnedEglPerfWindow.start(config(3,8),s,c,first.before);
            OwnedEglPerfWindow.Op k=w.begin(first.k,first.before);s.revoke();c.advance(10,2);ok(!w.finish(k,0,first.after,true),"revoked during actual accepted call");reason(w.seal(null),"scope_revoked");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,3,8);OwnedEglPerfWindow.Op k=w.begin(first.k,first.before);
            c.advance(5,1);ok(!w.finish(k,-13,first.after,true),"actual error status cannot publish");reason(w.seal(null),"native_status");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,3,8);OwnedEglPerfWindow.Op k=w.begin(first.k,first.before);
            ok(!w.finish(k,0,first.after,false),"historical/nonfresh receipt no credit");reason(w.seal(null),"receipt");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,3,8);ok(play(w,c,first,3,1),"one success");
            ok(w.begin(first.k,first.before)==null,"stale exact before");reason(w.seal(null),"stale_chain");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,3,8);OwnedEglPerfWindow.Op k=w.begin(first.k,first.before);
            ok(!w.finish(k,0,first.before,true),"no actual step increment");reason(w.seal(null),"receipt");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(present.before,c,1,2);OwnedEglPerfWindow.Op k=w.begin(present.k,present.before);
            ok(!w.finish(k,0,present.before,true),"replayed accepted receipt no new swap");reason(w.seal(null),"receipt");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(present.after,c,1,2);OwnedEglPerfWindow.Op k=w.begin(present.k,present.after);
            ok(!w.finish(k,0,present.before,true),"counter reset stale result");reason(w.seal(null),"receipt");
        }
        {
            long[] raw=baseline.clone();raw[2]++;raw[3]++;Scene3DPresentInfo resized=checked(raw);
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(checked(baseline),c,2,3);
            ok(w.begin(OwnedEglPerfWindow.Kind.PRESENT_DEFAULT,resized)==null,"different active generation invalid");reason(w.seal(null),"stale_chain");
        }
        {
            long[] raw=baseline.clone();raw[114]++;Scene3DPresentInfo movedRoute=checked(raw);
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(checked(baseline),c,2,3);
            ok(w.begin(OwnedEglPerfWindow.Kind.PRESENT_DEFAULT,movedRoute)==null,"changed route invalid");reason(w.seal(null),"stale_chain");
        }
        {
            long[] raw=baseline.clone();raw[53]=2;raw[108]=0;raw[119]=0;Scene3DPresentInfo uncertain=checked(raw);
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(uncertain,c,2,3);reason(w.seal(null),"start_proof");
        }
        {
            FakeClock c=new FakeClock();c.cpu=-1;OwnedEglPerfWindow w=start(first.before,c,2,3);reason(w.seal(null),"clock");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,2,3);OwnedEglPerfWindow.Op k=w.begin(first.k,first.before);
            c.advance(-1,0);ok(!w.finish(k,0,first.after,true),"negative monotonic delta");reason(w.seal(null),"clock");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,2,3);OwnedEglPerfWindow.Op k=w.begin(first.k,first.before);
            c.advance(10,-1);ok(!w.finish(k,0,first.after,true),"CPU unsupported/reset");reason(w.seal(null),"clock");
        }
        {
            FakeClock c=new FakeClock();c.wall=Long.MIN_VALUE;OwnedEglPerfWindow w=start(first.before,c,2,3);c.wall=Long.MAX_VALUE;
            ok(w.begin(first.k,first.before)==null,"signed elapsed overflow");reason(w.seal(null),"clock");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=OwnedEglPerfWindow.start(new OwnedEglPerfWindow.Config(2,3,10),new OwnedEglPerfWindow.Scope(),c,first.before);
            OwnedEglPerfWindow.Op k=w.begin(first.k,first.before);c.advance(11,0);ok(!w.finish(k,0,first.after,true),"deadline before success");reason(w.seal(null),"deadline");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,2,2);
            ok(play(w,c,t.get(0),1,0),"first bounded op");ok(!play(w,c,t.get(1),1,0),"op cap before second accepted");reason(w.seal(null),"operation_cap");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,2,3);ok(play(w,c,first,1,0),"partial before user finish");reason(w.seal(null),"incomplete");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,2,3);w.unsupportedOperation();reason(w.seal(null),"operation_kind");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,2,3);OwnedEglPerfWindow.Op k=w.begin(first.k,first.before);
            ok(w.begin(first.k,first.before)==null,"overlapping measurement invalid");ok(!w.finish(k,0,first.after,true),"stale ticket no recovery");reason(w.seal(null),"ticket");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(first.before,c,2,3);AtomicReference<OwnedEglPerfWindow.Op> op=new AtomicReference<>();
            Thread q=new Thread(()->op.set(w.begin(first.k,first.before)));q.start();try{q.join(5000);}catch(InterruptedException e){throw new AssertionError(e);}
            ok(!q.isAlive()&&op.get()==null,"wrong owner thread no sample");reason(w.seal(null),"wrong_thread");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow.Scope s=new OwnedEglPerfWindow.Scope();OwnedEglPerfWindow w=OwnedEglPerfWindow.start(config(1,1),s,c,present.before);
            ok(play(w,c,present,1,1)&&w.done(),"one complete valid");s.revoke();reason(w.seal(null),"scope_revoked");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(present.before,c,1,1);
            OwnedEglPerfWindow.Op op=w.begin(present.k,present.before);c.advance(1,0);
            OwnedEglPerfWindow.Outcome stopped=w.stop(op,0,present.after,true);
            ok(stopped!=null&&!w.done(),"actual accepted source not yet outer result");
            ok(!w.confirm(stopped,false),"outer stale-after-execution gives no timing");reason(w.seal(null),"owner_delivery");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(present.before,c,1,1);
            OwnedEglPerfWindow.Op op=w.begin(present.k,present.before);c.advance(1,0);
            ok(w.stop(op,0,present.after,true)!=null,"awaiting final owner delivery");
            reason(w.seal(null),"incomplete");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=OwnedEglPerfWindow.start(new OwnedEglPerfWindow.Config(1,1,10),new OwnedEglPerfWindow.Scope(),c,present.before);
            OwnedEglPerfWindow.Op op=w.begin(present.k,present.before);c.advance(1,0);
            OwnedEglPerfWindow.Outcome outcome=w.stop(op,0,present.after,true);c.advance(10,0);
            ok(!w.confirm(outcome,true),"late final owner acknowledgement beyond deadline");reason(w.seal(null),"deadline");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(present.before,c,2,2);
            OwnedEglPerfWindow.Op op=w.begin(present.k,present.before);c.advance(1,0);
            OwnedEglPerfWindow.Outcome outcome=w.stop(op,0,present.after,true);
            ok(w.confirm(outcome,true),"first final owner acknowledgement");
            ok(!w.confirm(outcome,true),"duplicate final owner acknowledgement no credit");reason(w.seal(null),"ticket");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(present.before,c,2,2);
            OwnedEglPerfWindow.Op op=w.begin(present.k,present.before);c.advance(1,0);
            OwnedEglPerfWindow.Outcome outcome=w.stop(op,0,present.after,true);
            AtomicReference<Boolean> confirm=new AtomicReference<>();Thread q=new Thread(()->confirm.set(w.confirm(outcome,true)));q.start();
            try{q.join(5000);}catch(InterruptedException e){throw new AssertionError(e);}ok(!q.isAlive()&&Boolean.FALSE.equals(confirm.get()),"wrong thread final owner ack");reason(w.seal(null),"wrong_thread");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(present.before,c,1,1);
            OwnedEglPerfWindow.Op op=w.begin(present.k,present.before);c.advance(1,0);
            OwnedEglPerfWindow.Outcome outcome=w.stop(op,0,present.after,true);
            ok(w.confirm(outcome,true)&&w.done(),"target complete but not sealed");
            ok(!w.confirm(outcome,true),"duplicate final ack before exact seal invalidates");reason(w.seal(present.after),"ticket");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(present.before,c,1,1);
            ok(play(w,c,present,1,0)&&w.done(),"target complete unsealed");
            ok(w.begin(present.k,present.after)==null,"extra command before seal invalidates");reason(w.seal(present.after),"operation_kind");
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow w=start(present.before,c,1,1);
            ok(play(w,c,present,1,0)&&w.done(),"target complete exact last snapshot");
            reason(w.seal(t.get(5).after),"stale_chain"); // later valid accepted receipt is not this measurement frontier
        }
        {
            FakeClock c=new FakeClock();OwnedEglPerfWindow.Scope s=new OwnedEglPerfWindow.Scope();
            OwnedEglPerfWindow w=OwnedEglPerfWindow.start(config(1,1),s,c,present.before);
            OwnedEglPerfWindow.Op op=w.begin(present.k,present.before);c.advance(1,0);
            OwnedEglPerfWindow.Outcome outcome=w.stop(op,0,present.after,true);
            ok(w.confirm(outcome,true)&&w.done(),"target completed exact frontier");
            String sealed=w.seal(present.after);has(sealed,"\"status\":\"ok\"");has(sealed,"\"accepted_swaps\":1");
            s.revoke();ok(!w.confirm(outcome,true)&&w.begin(present.k,present.after)==null&&w.seal(present.after)==null&&!w.rejected(),"sealed history immutable; late commands/ack refused only");
            has(sealed,"\"status\":\"ok\"");privacy(sealed);
        }
        for(int[] a:new int[][]{{0,5},{257,300},{3,2},{3,1025}}){try{config(a[0],a[1]);throw new AssertionError("invalid config accepted");}catch(IllegalArgumentException good){checks++;}}
        try{new OwnedEglPerfWindow.Config(1,1,120_000_000_001L);throw new AssertionError("over deadline config");}catch(IllegalArgumentException good){checks++;}
    }
    static final class ActualClock implements OwnedEglPerfWindow.Clock{
        final ThreadMXBean bean=ManagementFactory.getThreadMXBean();
        ActualClock(){ok(bean.isCurrentThreadCpuTimeSupported(),"actual Java owner thread CPU clock");if(!bean.isThreadCpuTimeEnabled())bean.setThreadCpuTimeEnabled(true);}
        public long wallNs(){return System.nanoTime();}
        public long threadCpuNs(){return bean.getCurrentThreadCpuTime();}
    }
    static Completion measured(Host h,OwnerRoutePerfAdapter p,Action a){
        Command c=h.r.prepare(a);ok(c!=null,"actual measured route queued "+a.kind);
        OwnerRoutePerfAdapter.Applied result=p.execute(c);ok(result!=null&&p.confirm(result,true),"actual final synchronous owner result");Completion q=result.completion;ok(q!=null&&q.status==0,"actual measured receipt "+a.kind);
        ok(h.r.takeCompletion(q)==null,"one-use already consumed");return q;
    }
    static String actual(Host h,int profile){
        OwnedEglPerfWindow.Scope scope=new OwnedEglPerfWindow.Scope();OwnerRoutePerfAdapter p=OwnerRoutePerfAdapter.start(h.r,h.c,config(36,128),scope,new ActualClock());
        for(int i=0;i<30;i++){
            measured(h,p,Action.step(0.016f,0.2f,0.1f,false));
            if(i%8==0)measured(h,p,Action.look(0.02f,0));
            if(i%10==0)measured(h,p,Action.step(0.016f,0,0,true));
            measured(h,p,Action.simple(DRAW));measured(h,p,Action.simple(PRESENT_DEFAULT));
            if(i%5==0)measured(h,p,Action.simple(PRESENT_DEFAULT)); // explicit deliberate same front
        }
        ok(p.done()&&!p.rejected(),"actual exact accepted target");String out=p.seal();ok(p.seal()==null,"report one-use");
        has(out,"\"status\":\"ok\"");has(out,"\"render_profile\":"+profile);has(out,"\"accepted_swaps\":36");has(out,"\"distinct_source_fronts\":30");has(out,"\"draw_operations\":30");has(out,"\"successful_operations\":103");privacy(out);return out;
    }
    static String actualFault(Host h){
        OwnedEglPerfWindow.Scope s=new OwnedEglPerfWindow.Scope();OwnerRoutePerfAdapter p=OwnerRoutePerfAdapter.start(h.r,h.c,config(2,3),s,new ActualClock());
        measured(h,p,Action.simple(PRESENT_DEFAULT));
        long prev=h.info().swapsAccepted();ok(inject(h.r.lease(),h.c.generation(),h.info().routeSerial(),2)==0,"actual EGL swap error injection");
        Command cmd=h.r.prepare(Action.simple(PRESENT_DEFAULT));ok(cmd!=null,"actual failed command queued");OwnerRoutePerfAdapter.Applied result=p.execute(cmd);ok(result!=null&&!p.confirm(result,false),"failed actual outer result");Completion q=result.completion;
        ok(q!=null&&q.status==-13&&h.info().swapsAccepted()==prev&&h.info().fault()==2,"actual failed owner receipt");
        String r=p.seal();reason(r,"native_status");privacy(r);return r;
    }
    public static void main(String[] args){
        Host host=new Host(0);
        long[] raw=host.raw();List<Transition> t=new ArrayList<>();
        Action[] actions={Action.step(.016f,.2f,.1f,false),Action.look(.02f,0),Action.step(.016f,0,0,true),Action.simple(DRAW),Action.simple(PRESENT_DEFAULT),Action.simple(PRESENT_DEFAULT),Action.step(.016f,0,0,false),Action.simple(DRAW),Action.simple(PRESENT_DEFAULT)};
        OwnedEglPerfWindow.Kind[] kinds={OwnedEglPerfWindow.Kind.STEP,OwnedEglPerfWindow.Kind.LOOK,OwnedEglPerfWindow.Kind.JUMP,OwnedEglPerfWindow.Kind.DRAW,OwnedEglPerfWindow.Kind.PRESENT_DEFAULT,OwnedEglPerfWindow.Kind.PRESENT_DEFAULT,OwnedEglPerfWindow.Kind.STEP,OwnedEglPerfWindow.Kind.DRAW,OwnedEglPerfWindow.Kind.PRESENT_DEFAULT};
        for(int i=0;i<actions.length;i++){Scene3DPresentInfo before=host.info();ok(host.run(actions[i]).status==0,"actual exact transition fixture");t.add(new Transition(kinds[i],before,host.info()));}
        String controlled=deterministic(t),max=maxWindow(raw);hostile(t,raw);
        String a=actual(host,0);
        // Whole window completed but foreground lost before delivery.
        OwnedEglPerfWindow.Scope s=new OwnedEglPerfWindow.Scope();OwnerRoutePerfAdapter p=OwnerRoutePerfAdapter.start(host.r,host.c,config(1,1),s,new ActualClock());
        measured(host,p,Action.simple(PRESENT_DEFAULT));ok(p.done(),"actual window complete before pause");
        host.r.foreground(false);s.revoke();String paused=p.seal();reason(paused,"scope_revoked");host.r.foreground(true);host.warm();
        OwnedEglPerfWindow.Scope lostScope=new OwnedEglPerfWindow.Scope();OwnerRoutePerfAdapter lost=OwnerRoutePerfAdapter.start(host.r,host.c,config(1,1),lostScope,new ActualClock());
        Command late=host.r.prepare(Action.simple(PRESENT_DEFAULT));long oldAccepted=host.info().swapsAccepted();
        OwnerRoutePerfAdapter.Applied accepted=lost.execute(late);
        ok(accepted!=null&&accepted.completion!=null&&accepted.completion.status==0&&host.info().swapsAccepted()==oldAccepted+1&&!lost.done(),"actual native acceptance held before outer result");
        ok(!lost.confirm(accepted,false),"actual stale-after-execution final result discarded");String stale=lost.seal();reason(stale,"owner_delivery");
        // A newer real accepted repeat, without changing generation or
        // source, is still NOT the exact final acknowledged frontier.
        OwnedEglPerfWindow.Scope newerScope=new OwnedEglPerfWindow.Scope();OwnerRoutePerfAdapter newer=OwnerRoutePerfAdapter.start(host.r,host.c,config(1,1),newerScope,new ActualClock());
        measured(host,newer,Action.simple(PRESENT_DEFAULT));ok(newer.done(),"actual target complete unsealed");
        long prior=host.info().swapsAccepted();ok(host.run(Action.simple(PRESENT_DEFAULT)).status==0&&host.info().swapsAccepted()==prior+1,"actual newer fresh repeat outside gate");
        String lateNewer=newer.seal();reason(lateNewer,"stale_chain");
        OwnedEglPerfWindow.Scope dupScope=new OwnedEglPerfWindow.Scope();OwnerRoutePerfAdapter dup=OwnerRoutePerfAdapter.start(host.r,host.c,config(1,1),dupScope,new ActualClock());
        Command dupCmd=host.r.prepare(Action.simple(PRESENT_DEFAULT));OwnerRoutePerfAdapter.Applied dupRes=dup.execute(dupCmd);
        ok(dupRes!=null&&dup.confirm(dupRes,true)&&dup.done(),"actual final result complete unsealed");
        ok(!dup.confirm(dupRes,true),"duplicate actual final ack invalidates unsealed report");String duplicate=dup.seal();reason(duplicate,"receipt");
        String fault=actualFault(host);host.close(true);
        Host low=new Host(1);String b=actual(low,1);low.close(false);
        System.out.println("{\"type\":\"controlled_actual_transition_clocks\",\"report\":"+controlled+"}");
        System.out.println("{\"type\":\"synthetic_max_repeat_receipts\",\"report\":"+max+"}");
        System.out.println("{\"type\":\"actual_owned_host_profile0\",\"report\":"+a+"}");
        System.out.println("{\"type\":\"actual_owned_host_profile1\",\"report\":"+b+"}");
        System.out.println("{\"type\":\"actual_pause_before_delivery\",\"report\":"+paused+"}");
        System.out.println("{\"type\":\"actual_stale_outer_result\",\"report\":"+stale+"}");
        System.out.println("{\"type\":\"actual_newer_swap_before_seal\",\"report\":"+lateNewer+"}");
        System.out.println("{\"type\":\"actual_duplicate_ack_before_seal\",\"report\":"+duplicate+"}");
        System.out.println("{\"type\":\"actual_failed_swap_window\",\"report\":"+fault+"}");
        System.out.println("{\"type\":\"end\",\"status\":\"ok\",\"checks\":"+checks+",\"invalid_cases\":"+invalidCases+"}");
    }
}
