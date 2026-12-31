package io.opencore.voxelpreview;

import java.util.*;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.Scene3DHostEgl.*;
import static io.opencore.voxelpreview.OriginalScene3DPreview.nativeSceneInfo;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;

final class Scene3DRouteHostTest {
    static int checks,parsed,malformed,commands;
    static void ok(boolean b){checks++;if(!b)throw new AssertionError("3D route host "+checks);}
    static final class Adapter implements Scene3DRoute.Native {
        final Scene3DJniAdapter real=new Scene3DJniAdapter();
        Scene3DRoute route;boolean drop,dropAfterCommand,dropAfterCreate,dropAfterOpen,dropAfterRelease,dropAfterLost,beforePause,afterPause,mutateCreate,mutateRelease;int mutant;
        int calls;
        public long open(OpenSpec s){long v=real.open(s);if(dropAfterOpen){dropAfterOpen=false;drop=true;}return v;}
        public int create(long s,long g,int w,int h){int v=real.create(s,g,w,h);if(dropAfterCreate){dropAfterCreate=false;drop=true;}if(mutateCreate){mutateCreate=false;mutant=1;}return v;}
        public long command(long s,long g,Scene3DInfo before,Action a){
            calls++;commands++;long v=real.command(s,g,before,a);
            if(dropAfterCommand){dropAfterCommand=false;drop=true;}
            if(afterPause){afterPause=false;route.foreground(false);}
            return v;
        }
        public int release(long s,long g){int code=real.release(s,g);if(dropAfterRelease){dropAfterRelease=false;drop=true;}if(mutateRelease){mutateRelease=false;mutant=2;}return code;}
        public int knownLost(long s,long g){int code=real.knownLost(s,g);if(dropAfterLost){dropAfterLost=false;drop=true;}return code;}
        public int close(long s,long rev){return real.close(s,rev);}
        public long[] info(long s){
            if(drop){drop=false;return null;}
            long[] v=real.info(s);
            if(v!=null&&mutant==1){mutant=0;v[54]=v[55]=v[56]=1;v[57]=v[4];v[58]=v[5];v[59]=v[6];v[60]=1;v[61]=18;v[62]=18;v[64]=18;v[65]=144;v[66]=v[67]=v[69]=v[70]=v[72]=v[108]=1;}
            if(v!=null&&mutant==2){mutant=0;v[50]++;v[73]=v[50]*v[51]*16;}
            if(v!=null){parsed++; Scene3DInfo b=Scene3DInfo.checked(v,s);if(b==null)throw new AssertionError("native vector refused "+Arrays.toString(v));}
            if(beforePause){beforePause=false;route.foreground(false);}
            return v;
        }
    }
    static Scene3DRoute start(Adapter a,int profile,boolean lose){
        Scene3DRoute r=a.route=new Scene3DRoute(a);r.foreground(true);
        OpenTicket t=r.prepareOpen(new OpenSpec(41,0,0,0,19.2f,14.001f,28,profile));ok(t!=null&&r.prepareOpen(t.spec)==null);
        a.dropAfterOpen=lose;
        ok(r.openWorker(t)>0&&r.openWorker(t)<0);
        if(lose){ok(r.blocked()&&r.authoritative()==null&&r.prepareAttach(160,120)==null);ok(r.refreshOpen()&&!r.blocked());}
        ok(r.authoritative().revision()==1&&r.authoritative().generation()==0);
        return r;
    }
    static Context attach(Scene3DRoute r,Adapter a,int slot,boolean lose){
        ok(create(slot));
        AttachTicket t=r.prepareAttach(160,120);ok(t!=null&&r.prepareAttach(160,120)==null);
        a.dropAfterCreate=lose;
        Context c=r.attachGl(t);ok(c!=null&&r.ownerContext()==c);
        if(lose){ok(r.blocked()&&r.prepare(Action.simple(DRAW))==null&&r.reconcileAttach()&&!r.blocked());}
        ok(r.authoritative().generation()==c.generation()&&r.authoritative().fault()==0&&!r.hasFreshOffscreen());return c;
    }
    static Completion run(Scene3DRoute r,Action action,long expected){
        Command c=r.prepare(action);ok(c!=null);
        Completion q=r.executeGl(c);
        if(q==null)throw new AssertionError("no completion "+action.kind+" before="+c.before.revision()+" blocked="+r.blocked());
        ok(expected==Long.MAX_VALUE?q.status>0:q.status==expected);ok(q.snapshot==r.authoritative()&&r.takeCompletion(q)==q&&r.takeCompletion(q)==null);return q;
    }
    static void draw(Scene3DRoute r,Context c){
        Completion q=run(r,Action.simple(DRAW),0);ok(r.hasFreshOffscreen()&&q.snapshot.frontEligible());
        byte[] a=snapshot(r.lease(),c.generation(),false),b=snapshot(r.lease(),c.generation(),true);ok(a!=null&&a.length==153600&&Arrays.equals(a,b));
    }
    static void copy(Scene3DRoute r,Context c){
        run(r,Action.simple(COPY),0);ok(r.authoritative().copyCurrent());
        ok(Arrays.equals(snapshot(r.lease(),c.generation(),false),snapshotCopy(r.lease(),c.generation())));
    }
    static void malformed(long s){
        long[] v=nativeSceneInfo(s);Scene3DInfo good=Scene3DInfo.checked(v,s);ok(good!=null);
        ok(Scene3DInfo.checked(v,s+1)==null&&Scene3DInfo.checked(Arrays.copyOf(v,111),s)==null&&Scene3DInfo.checked(Arrays.copyOf(v,113),s)==null);
        int[] exact={0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,
            32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50,51,52,53,54,55,56,57,58,59,60,61,62,63,64,65,
            66,67,68,69,70,71,72,73,74,75,76,77,78,79,80,81,82,83,84,85,86,87,88,89,90,91,92,93,94,95,96,97,98,99,100,
            101,102,103,104,105,106,107,108,109,110,111};
        for(int i:exact){
            long[] m=v.clone();m[i]=Long.MIN_VALUE;
            // Some F64 bits can be signed, but Long.MIN_VALUE = -0, which
            // contradicts the exact min-anchor + F32 representation here.
            ok(Scene3DInfo.checked(m,s)==null);malformed++;
        }
        for(int i:new int[]{0,14,15,16,17,18,22,32,33,38,39,40,41,43,50,51,54,55,61,66,67,73,93,94,95,96,98,99,100,101,108,109,110,111}){
            long[] m=v.clone();m[i]=Long.MAX_VALUE;ok(Scene3DInfo.checked(m,s)==null);malformed++;
        }
        for(int i=22;i<28;i++){long[] m=v.clone();m[i]=0x7fc00000L;ok(Scene3DInfo.checked(m,s)==null);malformed++;}
        v[0]=999;ok(good.at(0)==1&&good.lease()==s);
    }
    static void actual(int profile)throws Exception{
        Adapter a=new Adapter();Scene3DRoute r=start(a,profile,true);Context c=attach(r,a,0,true);
        ok(r.prepare(Action.simple(COPY))==null);
        draw(r,c);run(r,Action.copyTarget(153600),Long.MAX_VALUE);copy(r,c);malformed(r.lease());
        run(r,Action.look(.01f,-.02f),0);ok(!r.hasFreshOffscreen()&&r.prepare(Action.simple(COPY))==null);draw(r,c);copy(r,c);
        // Explicit pending old committed geometry and no ordinary movement.
        Scene3DInfo committed=r.authoritative();
        Completion begin=run(r,Action.teleport(-11,-2,23,19.2f,14.001f,12f),Long.MAX_VALUE);
        ok(begin.snapshot.pending()&&begin.snapshot.sameCommitted(committed)&&r.prepare(Action.simple(COMMIT))==null&&r.prepare(Action.step(.01f,1,0,false))==null);
        run(r,Action.simple(STAGE),0);draw(r,c);copy(r,c);run(r,Action.simple(CANCEL),0);ok(r.authoritative().sameCommitted(committed));
        // Actual overlap shift (all incoming staged separately, no auto commit).
        Scene3DInfo old=r.authoritative();run(r,Action.shift(1,0,0),Long.MAX_VALUE);
        int count=r.authoritative().total();ok(count==6);
        for(int i=0;i<count;i++)run(r,Action.simple(STAGE),0);run(r,Action.simple(STAGE),1);
        run(r,Action.simple(COMMIT),0);ok(r.authoritative().sameGlobal(old)&&r.authoritative().epoch()==old.epoch()+1&&!r.hasFreshOffscreen());
        draw(r,c);copy(r,c);
        // Explicit far signed teleport, checked staging and actual exact chosen feet.
        old=r.authoritative();run(r,Action.teleport(1_874_999,-64,-1_874_999,19.2f,14.001f,12f),Long.MAX_VALUE);
        count=r.authoritative().total();ok(count==18);
        for(int i=0;i<count;i++)run(r,Action.simple(STAGE),0);
        run(r,Action.simple(COMMIT),0);Scene3DInfo far=r.authoritative();
        ok(far.x()==1_874_999&&far.layer()==-64&&far.z()==-1_874_999&&far.localFeet(19.2f,14.001f,12f)&&old.sameAngles(far)&&far.at(27)==0);
        draw(r,c);copy(r,c);
        // Validated blocked cell: no fallback/false success.
        run(r,Action.teleportCurrent(8.5f,2.5f,8.5f),-9);ok(r.authoritative().sameCommitted(far));
        run(r,Action.teleport(0,0,0,8.5f,2.5f,8.5f),Long.MAX_VALUE);
        count=r.authoritative().total();
        for(int i=0;i<count;i++)run(r,Action.simple(STAGE),0);
        run(r,Action.simple(COMMIT),-9);ok(r.authoritative().pending()&&r.authoritative().sameCommitted(far));run(r,Action.simple(CANCEL),0);
        // Actual current-window valid teleport and read-only native control.
        run(r,Action.teleportCurrent(r.authoritative().local(0),r.authoritative().local(1),r.authoritative().local(2)),0);
        run(r,Action.step(.016f,0f,0f,false),0);run(r,Action.step(.016f,0f,0f,true),0);draw(r,c);
        // Recoverable failure: historical front can be CPU-current but is not fresh/eligible.
        ok(inject(r.lease(),c.generation(),1)==0);run(r,Action.simple(DRAW),-11);
        ok(r.authoritative().frontCpuCurrent()&&!r.hasFreshOffscreen()&&!r.authoritative().frontEligible());
        run(r,Action.simple(RESET),0);ok(!r.hasFreshOffscreen());draw(r,c);copy(r,c);
        // Before-dispatch focus invalidation: no native command invoked.
        Command queued=r.prepare(Action.look(.02f,.01f));int calls=a.calls;
        a.beforePause=true;ok(r.executeGl(queued)==null&&a.calls==calls&&!r.hasFreshOffscreen());r.foreground(true);
        ok(r.executeGl(queued)==null);
        // Wrong GL thread must not consume queued actual command.
        queued=r.prepare(Action.look(.02f,.01f));final Command foreign=queued;AtomicReference<Completion> other=new AtomicReference<>();
        Thread th=new Thread(()->other.set(r.executeGl(foreign)));th.start();th.join();ok(other.get()==null&&r.cancelQueued(queued)&&a.calls==calls);
        // Focus loss after committed native mutation: keep exact CPU, no stale UI.
        Scene3DInfo before=r.authoritative();queued=r.prepare(Action.look(.02f,.01f));a.afterPause=true;
        ok(r.executeGl(queued)==null&&r.authoritative().revision()==before.revision()+1&&!r.hasFreshOffscreen());r.foreground(true);
        // Lost exact post-command report: read-only exact reconciliation, no fresh draw or replay.
        queued=r.prepare(Action.simple(DRAW));a.dropAfterCommand=true;ok(r.executeGl(queued)==null&&r.blocked()&&r.prepare(Action.simple(DRAW))==null);
        ok(r.reconcileMissing()&&!r.blocked()&&!r.hasFreshOffscreen());draw(r,c);copy(r,c);
        // Copy target explicitly closed; prior source still valid.
        run(r,Action.simple(COPY_CLOSE),0);ok(!r.authoritative().targetPresent());
        // Real ambiguous inside-draw GL fault then exact actual context destruction only.
        ok(inject(r.lease(),c.generation(),2)==0);run(r,Action.simple(DRAW),-13);
        ok(r.authoritative().fault()==2&&!r.hasFreshOffscreen()&&r.prepare(Action.simple(RESET))==null);
        r.foreground(false);ok(r.releaseGl(c)==-4&&r.contextActuallyLost(c)==-4);ok(destroy(0));a.dropAfterLost=true;ok(r.contextActuallyLost(c)==-14&&r.blocked()&&r.ownerContext()==c);
        ok(r.reconcileRetirement()&&r.ownerContext()==null&&!r.blocked());
        r.foreground(true);Context c2=attach(r,a,0,false);ok(c2.generation()>c.generation()&&r.contextActuallyLost(c)==-4);draw(r,c2);
        // Explicit pending token survives ordinary retirement; no implicit cancellation.
        run(r,Action.teleport(-9,2,9,19.2f,14.001f,12),Long.MAX_VALUE);run(r,Action.simple(STAGE),0);
        long ticket=r.authoritative().ticket();r.foreground(false);a.dropAfterRelease=true;ok(r.releaseGl(c2)==-14&&r.blocked()&&r.ownerContext()==c2);
        ok(r.reconcileRetirement()&&!r.blocked()&&r.ownerContext()==null);ok(destroy(0));r.foreground(true);
        ok(r.authoritative().pending()&&r.authoritative().ticket()==ticket&&r.prepareClose()==null&&r.prepareCancelRetired(ticket+1)==null);
        CpuTicket staleCancel=r.prepareCancelRetired(ticket);ok(staleCancel!=null);r.foreground(false);r.foreground(true);ok(r.executeCpu(staleCancel)==-4&&r.authoritative().pending());
        CpuTicket cancel=r.prepareCancelRetired(ticket);ok(cancel!=null&&r.executeCpu(cancel)==0&&!r.authoritative().pending());
        ok(r.takeCpuCompletion(cancel).status==0&&r.takeCpuCompletion(cancel)==null);
        CpuTicket close=r.prepareClose();ok(close!=null&&r.executeCpu(close)==0&&r.executeCpu(close)==-4&&r.lease()==0);
        r.foreground(false);r.foreground(true);ok(r.takeCpuCompletion(close)==null);
    }
    static void tiny()throws Exception{
        Adapter a=new Adapter();Scene3DRoute r=start(a,2,false);Context c=attach(r,a,0,false);Scene3DInfo old=r.authoritative();
        Command q=r.prepare(Action.teleport(1_874_999,-64,-1_874_999,19.2f,14.001f,12));
        ok(q!=null);Completion result=r.executeGl(q);ok(result!=null&&r.takeCompletion(result)==result);
        if(result.status>0){run(r,Action.simple(STAGE),-10);run(r,Action.simple(CANCEL),0);}else ok(result.status==-10);
        ok(r.authoritative().sameCommitted(old)&&r.authoritative().at(38)==18L*8192+2L*8252);
        draw(r,c);r.foreground(false);ok(r.releaseGl(c)==0&&destroy(0));r.foreground(true);CpuTicket close=r.prepareClose();ok(close!=null&&r.executeCpu(close)==0);
    }
    static void contradictory()throws Exception{
        Adapter a=new Adapter();Scene3DRoute r=start(a,0,false);ok(create(0));AttachTicket t=r.prepareAttach(160,120);a.mutateCreate=true;
        ok(r.attachGl(t)==null&&r.blocked()&&r.ownerContext()==null&&r.prepareAttach(160,120)==null);
        // Test harness owns exact actual EGL and lease; discard synthetic inconsistent
        // adapter instance only after explicit raw test cleanup. No production recovery path.
        long s=r.lease();ok(OriginalScene3DPreview.nativeSceneRelease(s,1)==0&&destroy(0)&&OriginalScene3DPreview.nativeSceneClose(s,1)==0);
        a=new Adapter();r=start(a,0,false);Context c=attach(r,a,0,false);ok(create(1)&&makeCurrent(1));r.foreground(false);a.mutateRelease=true;
        ok(r.releaseGl(c)==-14&&r.blocked()&&r.ownerContext()==c);
        s=r.lease();ok(makeCurrent(0)&&destroy(1)&&OriginalScene3DPreview.nativeSceneRelease(s,1)==0&&destroy(0)&&OriginalScene3DPreview.nativeSceneClose(s,1)==0);
    }
    public static void main(String[] args)throws Exception{actual(0);actual(1);tiny();contradictory();System.out.println("PASS "+checks+" actual source-only 3D route checks, "+commands+" native commands, "+parsed+" exact Info112 reports, "+malformed+" malformed vectors rejected; actual offscreen source/copy pixel oracle; no screen or Android");}
}
