// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.FiniteScene3DRoute.*;
import static io.opencore.voxelpreview.FiniteScene3DManualSession.Action;
import static io.opencore.voxelpreview.FiniteScene3DInteractiveTicker.*;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.EditableScene3DInfoTest.*;
import static io.opencore.voxelpreview.FiniteScene3DInfoTest.finite;

final class FiniteScene3DInteractiveTickerTest {
    static int checks;
    static void yes(boolean ok,String why){checks++;if(!ok)throw new AssertionError(why+" @"+checks);}
    static final class Schedule implements Clock,Scheduler {
        long now,deadline;Runnable pending,last;int posts,removes;
        boolean badClock;
        int failure; // 1 reject, 2 inline, 3 throw after enqueue, 4 wrong thread
        public long now(){if(badClock)throw new IllegalStateException("test clock");return now;}
        public boolean post(Runnable callback,long ms){
            yes(pending==null&&ms>=0,"one exact timer ticket");
            if(failure==1)return false;
            pending=last=callback;deadline=now+ms*1_000_000L;posts++;
            if(failure==2){pending=null;callback.run();}
            if(failure==3)throw new RejectedExecutionException("test timer throw after queue");
            if(failure==4){pending=null;Thread t=new Thread(callback);t.start();try{t.join(1000);}catch(InterruptedException e){Thread.currentThread().interrupt();throw new AssertionError(e);}}
            return true;
        }
        public void remove(Runnable callback){removes++;if(pending==callback)pending=null;}
        void at(long time){yes(pending!=null&&time>=deadline,"due scheduled tick");now=time;Runnable r=pending;pending=null;r.run();}
    }
    // Structural exact synthetic F256 transitions separate from real native.
    static final class Native implements FiniteScene3DExecution.NativeCalls {
        long[] a;volatile int calls,steps,looks,jumps,draws,swaps,opens,closes;
        volatile float lastS,lastF,lastDt,lastYaw,lastPitch;
        volatile Kind loseInfo;boolean lose,mutateStockOnControl;
        public long invoke(Command c){
            calls++;
            switch(c.kind){
                case OPEN:opens++;a=finite(base(0));return 11;
                case ATTACH:a=finite(renderer(0));a[2]=a[3]=c.generation();return 0;
                case ACQUIRE:a[113]=a[114]=1;a[115]=160;a[116]=120;a[117]=17;return 1;
                case CONTROL:
                    if(mutateStockOnControl){
                        // Structurally valid stock-only craft receipt, but an
                        // unrelated mutation in a CONTROL command. Exact
                        // F256 transition proof must reject this result.
                        a=FiniteScene3DInfoTest.action(a,3,0);
                        mutateStockOnControl=false;
                    }
                    if(c.x==1){looks++;a[84]++;lastYaw=c.f3;lastPitch=c.f4;}
                    else{steps++;lastS=c.f1;lastF=c.f2;lastDt=c.f0;if(c.x==2){jumps++;a[85]++;}}
                    a[6]++;a[83]++;a[55]=a[108]=a[119]=a[152]=0;break;
                case DRAW:
                    draws++;a[54]=a[55]=a[108]=1;a[66]++;a[67]++;a[69]=a[67];a[70]++;
                    a[56]=a[67];a[57]=a[4];a[58]=a[5];a[59]=a[6];a[60]=1;a[61]=a[62]=a[64]=18;a[65]=432;
                    a[74]=FiniteScene3DInfo.SCRATCH;a[119]=a[152]=0;break;
                case PRESENT:
                    swaps++;a[118]=a[119]=a[152]=1;a[127]++;a[128]++;a[129]++;a[130]++;
                    a[120]=a[130];a[121]=1;a[122]=a[56];a[123]=a[4];a[124]=a[5];a[125]=a[6];a[126]=153600;break;
                case RETIRE:a[108]=a[152]=0;Arrays.fill(a,113,132,0);break;
                case RELEASE:case CONTEXT_LOST:a=retired(a);break;
                case CLOSE:closes++;a=null;break;
                default:throw new AssertionError("not part of synthetic interactive authority: "+c.kind);
            }
            if(c.kind==loseInfo){loseInfo=null;lose=true;}return 0;
        }
        public long[] info(long lease){if(lose){lose=false;return null;}return a==null?null:a.clone();}
    }
    static final class Fixture implements AutoCloseable {
        final ExecutorService cpu=Executors.newSingleThreadExecutor();final BlockingQueue<Runnable> queue=new LinkedBlockingQueue<>();
        final Native api=new Native();final EglOwnerLoop<Object> loop=new EglOwnerLoop<>(new FiniteScene3DManualSessionTest.FakeBackend(),1);
        final StreamingEntryGate gate=new StreamingEntryGate();final FiniteScene3DEntryHandoff handoff=new FiniteScene3DEntryHandoff(gate);final StreamingEntryGate.Entry entry;
        final FiniteScene3DManualSession<Object> manual;final FiniteScene3DManualSession.Visit v;
        final Schedule sched=new Schedule();final FiniteScene3DInteractiveTicker<Object> ticker;
        SurfaceLease<Object> lease;int reports;
        Fixture()throws Exception{
            Thread worker=cpu.submit(Thread::currentThread).get(10,TimeUnit.SECONDS);
            yes(handoff.offer(false)!=null,"explicit finite offer");entry=handoff.claim();yes(entry!=null,"one exact shared finite claim");
            manual=new FiniteScene3DManualSession<>(handoff,entry,worker,api,loop,queue::add,cpu,()->{});
            v=manual.claim(()->{});manual.foreground(v,true);
            ticker=new FiniteScene3DInteractiveTicker<>(manual,v,sched,sched,()->reports++);
        }
        void pump()throws Exception{long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(10);while(manual.pending(v)&&System.nanoTime()<end){Runnable r=queue.poll(20,TimeUnit.MILLISECONDS);if(r!=null)r.run();}yes(!manual.pending(v),"settled exact main result");}
        void one()throws Exception{Runnable r=queue.poll(10,TimeUnit.SECONDS);yes(r!=null,"one owner result posted");r.run();}
        void open()throws Exception{
            yes(manual.open(v,new Open(true,-193721,-101,-2,99,8.2f,16.001f,12.2f,0)),"explicit CPU");pump();
            lease=loop.availableSurface(new Object(),new Size(160,120));yes(lease!=null&&manual.attach(v,lease),"explicit same GL");pump();
        }
        void act(Action a)throws Exception{yes(manual.command(v,a),"manual "+a.kind);pump();}
        void drain()throws Exception{manual.onRevoking(lease);Retirement p=loop.revokeAndDrain(lease);manual.onRetired(lease,p);yes(p.clean(),"strict drain");pump();}
        void clean()throws Exception{drain();act(Action.simple(Kind.CLOSE));manual.foreground(v,false);yes(manual.detach(v)&&manual.cleanNoLease()&&handoff.detach(entry,manual)&&!gate.busy(),"clean exact lease released");}
        @Override public void close(){cpu.shutdownNow();if(loop.canDispose())yes(loop.shutdownClean(3000),"clean owner exit only");}
    }
    static void controls()throws Exception{
        try(Fixture f=new Fixture()){
            yes(!f.ticker.start()&&f.api.calls==0,"no owner/no run");
            f.open();int before=f.api.calls;
            // Direct opaque interactive token cannot mutably control the
            // world, save, teleport or submit non-fixed physics.
            var i=f.manual.beginInteractive(f.v);yes(i!=null&&f.manual.beginInteractive(f.v)==null,"one exact token");
            for(Action rejected:new Action[]{Action.edit(1),Action.craft(),Action.edit(2),Action.simple(Kind.COMMIT),Action.simple(Kind.STAGE),Action.simple(Kind.CANCEL),Action.simple(Kind.RECONCILE),Action.simple(Kind.RESET),Action.simple(Kind.CLOSE),Action.shift(1,0,0),Action.simple(Kind.SAVE),Action.step(.1f,0,0,false),Action.look(.75f,0)})
                yes(!f.manual.interactiveCommand(i,rejected,r->{}),"forbidden interactive action "+rejected.kind);
            f.manual.endInteractive(i,false);yes(!f.manual.interactiveCommand(i,Action.simple(Kind.DRAW),r->{}),"stale token");
            yes(f.ticker.start()&&!f.ticker.start()&&f.api.calls==before&&f.sched.posts==1,"explicit deferred start once");
            yes(!f.manual.can(f.v,Kind.CRAFT)&&!f.manual.command(f.v,Action.craft())&&!f.manual.command(f.v,Action.edit(1))&&!f.manual.command(f.v,Action.simple(Kind.DRAW))&&!f.manual.canEdit(f.v),"manual route fenced while running");
            Runnable old=f.sched.pending;f.sched.at(0);
            yes(f.ticker.busy()&&f.manual.pending(f.v),"one first chain");
            int oldPosts=f.sched.posts;old.run();yes(f.sched.posts==oldPosts,"stale duplicate does not consume new timer");
            f.sched.at(500_000_000L);yes(f.ticker.stats().missedSlots>=14&&f.ticker.stats().chains==1,"busy timer never queues new chain");f.pump();
            yes(f.ticker.stats().accepted==1&&f.ticker.stats().steps==0&&f.ticker.stats().acquires==1&&f.api.draws==1&&f.api.swaps==1,"one complete initial frame");
            yes(!f.ticker.move(Float.NaN,0)&&!f.ticker.look(1,0),"reject hostile input");
            yes(f.ticker.move(1,1)&&f.ticker.look(.4f,.3f)&&f.ticker.look(.4f,-.5f)&&f.ticker.jump()&&f.ticker.jump(),"bounded coalesced latest input");
            f.sched.at(600_000_000L);f.pump();
            Stats s=f.ticker.stats();yes(s.steps==1&&s.looks==1&&s.accepted==2&&s.completed==2&&s.droppedSteps>=15&&s.maxInFlight==1&&s.clampedLook==1&&s.coalescedJump==1,"no backlog, one fixed step and render");
            yes(f.api.steps==1&&f.api.jumps==1&&f.api.lastDt==STEP_SECONDS&&f.api.lastS==1&&f.api.lastF==1&&f.api.lastYaw==.5f&&Math.abs(f.api.lastPitch+.2f)<.00001f,"exact fixed and bounded native control");
            f.ticker.move(0,0);f.sched.at(650_000_000L);f.pump();
            yes(f.api.steps==2&&f.api.jumps==1&&f.api.lastS==0&&f.api.lastF==0&&f.api.swaps==3,"release and no auto repeat; exact new render even visually static");
            Runnable stale=f.sched.pending;int work=f.api.calls;f.ticker.stop(Stop.USER);
            yes(!f.ticker.running()&&!f.ticker.busy()&&f.manual.canEdit(f.v)&&f.sched.pending==null,"quiescent exact accepted frame after explicit Stop");
            stale.run();yes(f.api.calls==work&&!f.ticker.move(1,1)&&!f.ticker.jump(),"no stopped input or timer work");
            f.clean();
        }
    }
    static void stopRequiresCurrentRunReceipt()throws Exception{
        try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));f.act(Action.simple(Kind.DRAW));f.act(Action.simple(Kind.PRESENT));
            yes(f.manual.canEdit(f.v),"manual prior fresh frame");
            int calls=f.api.calls;
            yes(f.ticker.start(),"explicit start");Runnable stale=f.sched.pending;f.ticker.stop(Stop.USER);
            yes(!f.manual.canEdit(f.v)&&!f.manual.command(f.v,Action.craft())&&f.api.calls==calls,"zero accepted frames in this run cannot reuse old stock receipt");
            stale.run();yes(f.api.calls==calls,"stale initial tick cannot act");
            f.act(Action.simple(Kind.DRAW));f.act(Action.simple(Kind.PRESENT));yes(f.manual.canEdit(f.v),"another explicit new submit grants manual stock authority");f.clean();
        }
    }
    static void latePrivateDrawRequiresNewManualDraw()throws Exception{
        try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));yes(f.ticker.start(),"explicit Start late private draw");
            f.sched.at(0);Runnable held=f.queue.poll(10,TimeUnit.SECONDS);
            yes(held!=null&&f.api.draws==1&&f.api.swaps==0&&f.manual.pending(f.v),"native DRAW completed but UI reply held");
            f.ticker.stop(Stop.USER);held.run();f.pump();
            yes(!f.manual.drawReady(f.v)&&!f.manual.can(f.v,Kind.PRESENT)&&!f.manual.command(f.v,Action.simple(Kind.PRESENT))&&!f.manual.canEdit(f.v)&&f.api.swaps==0,"late private DRAW cannot be presented manually");
            f.act(Action.simple(Kind.DRAW));yes(f.manual.drawReady(f.v)&&f.manual.can(f.v,Kind.PRESENT),"explicit new manual draw proves latch");
            f.act(Action.simple(Kind.PRESENT));yes(f.manual.canEdit(f.v)&&f.api.swaps==1,"exact new manual accepted frame permits stock");
            f.act(Action.step(.1f,0,0,false));yes(!f.manual.canEdit(f.v)&&!f.manual.command(f.v,Action.simple(Kind.PRESENT)),"control mutation invalidates manual draw latch");
            f.act(Action.simple(Kind.DRAW));f.act(Action.simple(Kind.PRESENT));yes(f.manual.canEdit(f.v),"separate manual redraw after mutation");f.clean();
        }
    }
    static void lateAndFailures()throws Exception{
        // Stop with PRESENT dispatched but callback held; even if native
        // accepts it, no manual edit authority until explicit fresh frame.
        try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));yes(f.ticker.start(),"explicit start late test");f.sched.at(0);
            long until=System.nanoTime()+TimeUnit.SECONDS.toNanos(10);
            while(f.api.swaps==0&&System.nanoTime()<until){
                Runnable r=f.queue.poll(20,TimeUnit.MILLISECONDS);
                if(r!=null){if(f.api.swaps!=0){f.queue.add(r);break;}r.run();}
            }
            yes(f.api.swaps==1,"actual synthetic present dispatched");
            // ensure late result pending, callback not consumed
            yes(f.manual.pending(f.v),"present still pending main receipt");
            long accepted=f.ticker.stats().accepted;f.ticker.stop(Stop.USER);f.pump();
            yes(f.api.swaps==1&&!f.manual.canEdit(f.v)&&f.ticker.stats().accepted==accepted,"late accepted native swap not manual edit or run success");
            f.act(Action.simple(Kind.DRAW));f.act(Action.simple(Kind.PRESENT));yes(f.manual.canEdit(f.v),"deliberate new accepted frame grants current edit");
            f.clean();
        }
        for(int mode=1;mode<=4;mode++)try(Fixture f=new Fixture()){
            f.open();int n=f.api.calls;f.sched.failure=mode;
            yes(!f.ticker.start()&&!f.ticker.running()&&f.sched.pending==null&&f.api.calls==n,"timer rejection/inline/wrong-thread no native work "+mode);
            if(f.sched.last!=null)f.sched.last.run();yes(f.api.calls==n&&!f.manual.canEdit(f.v),"stale broken timer does not act");f.clean();
        }
        try(Fixture f=new Fixture()){
            f.open();yes(f.ticker.start(),"clock rollback test");f.sched.now=-1;Runnable r=f.sched.pending;f.sched.pending=null;r.run();
            yes(!f.ticker.running()&&f.ticker.stats().stopped==Stop.CLOCK&&f.api.draws==0,"clock rollback no draw");f.clean();
        }
        try(Fixture f=new Fixture()){
            f.open();f.sched.badClock=true;yes(!f.ticker.start()&&!f.ticker.running()&&f.api.draws==0,"throwing initial clock cannot acquire token");
            f.sched.badClock=false;yes(f.ticker.start(),"explicit start after repaired clock");f.sched.badClock=true;Runnable r=f.sched.pending;f.sched.pending=null;r.run();
            yes(!f.ticker.running()&&f.ticker.stats().stopped==Stop.CLOCK&&f.api.draws==0,"throwing active clock stops before work");f.clean();
        }
        try(Fixture f=new Fixture()){
            f.open();f.sched.now=Long.MAX_VALUE-STEP_NS;yes(f.ticker.start(),"near max clock start");f.sched.at(f.sched.now);f.pump();
            // At next deadline, advance beyond max checked and no new step.
            f.sched.now=Long.MAX_VALUE;Runnable tick=f.sched.pending;f.sched.pending=null;tick.run();
            yes(!f.ticker.running()&&f.ticker.stats().stopped==Stop.CLOCK&&f.api.steps==0,"overflow checked before control");f.clean();
        }
        try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));f.api.loseInfo=Kind.DRAW;yes(f.ticker.start(),"known result-loss test");f.sched.at(0);f.pump();
            yes(!f.ticker.running()&&f.api.draws==1&&f.api.swaps==0&&!f.manual.canEdit(f.v),"no fresh receipt no next present or retry");
            f.clean();
        }
        try(Fixture f=new Fixture()){
            f.open();yes(f.ticker.start(),"lifecycle tests");f.sched.at(0);Runnable timer=f.sched.pending;
            f.ticker.stop(Stop.LIFECYCLE);f.manual.foreground(f.v,false);f.drain();int n=f.api.calls;timer.run();
            yes(!f.ticker.running()&&!f.ticker.busy()&&f.api.calls==n&&!f.manual.canEdit(f.v)&&f.manual.hasCpu(f.v),"late old callback no next native; CPU retained");
            f.manual.foreground(f.v,true);f.act(Action.simple(Kind.CLOSE));f.manual.foreground(f.v,false);yes(f.manual.detach(f.v)&&f.manual.cleanNoLease()&&f.handoff.detach(f.entry,f.manual)&&!f.gate.busy(),"explicit clean close only");
        }
    }
    static void explicitReceiptTokenAuthority()throws Exception{
        try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));f.act(Action.simple(Kind.DRAW));f.act(Action.simple(Kind.PRESENT));
            yes(f.manual.canEdit(f.v),"exact prior manual accepted frame");
            var before=f.manual.beginInteractive(f.v);yes(before!=null,"new private run authority, zero receipt");
            f.manual.endInteractive(before,true);
            yes(!f.manual.canEdit(f.v)&&!f.manual.command(f.v,Action.craft()),"forged true cannot reuse pre-run accepted frame");
            f.act(Action.simple(Kind.DRAW));f.act(Action.simple(Kind.PRESENT));
            var next=f.manual.beginInteractive(f.v);yes(next!=null&&next!=before,"fresh exact token");
            f.manual.endInteractive(before,true);
            yes(f.manual.interactiveCurrent(next)&&!f.manual.canEdit(f.v),"stale accepted-ended token cannot release newer run");
            yes(f.manual.interactiveCommand(next,Action.simple(Kind.DRAW),r->yes(r!=null&&r.kind==Kind.DRAW,"new privately accepted draw only")),"direct token DRAW");f.pump();
            f.manual.endInteractive(next,true);
            yes(!f.manual.canEdit(f.v)&&!f.manual.command(f.v,Action.simple(Kind.PRESENT)),"DRAW alone and forged bool cannot authorize manual present/stock");
            var accepted=f.manual.beginInteractive(f.v);yes(accepted!=null,"next explicit token");
            yes(f.manual.interactiveCommand(accepted,Action.simple(Kind.DRAW),r->yes(r!=null,"actual token draw")),"authorized draw");f.pump();
            yes(f.manual.interactiveCommand(accepted,Action.simple(Kind.PRESENT),r->yes(r!=null&&r.status==0,"actual token accepted swap")),"authorized present");f.pump();
            f.manual.endInteractive(next,true);
            yes(f.manual.interactiveCurrent(accepted)&&!f.manual.canEdit(f.v),"stale token cannot release current accepted run");
            f.manual.endInteractive(accepted,true);
            yes(f.manual.canEdit(f.v),"legitimate current token's actual consumed accepted identity grants manual stock");
            var after=f.manual.beginInteractive(f.v);yes(after!=null,"another run starts fresh, previous token identity gone");
            f.manual.endInteractive(after,true);
            yes(!f.manual.canEdit(f.v),"previous run accepted swap not current token");
            var late=f.manual.beginInteractive(f.v);yes(late!=null,"explicit late present test");
            yes(f.manual.interactiveCommand(late,Action.simple(Kind.DRAW),r->yes(r!=null,"fresh draw")),"late fixture DRAW");f.pump();
            yes(f.manual.interactiveCommand(late,Action.simple(Kind.PRESENT),r->yes(r==null,"late consumed result never token receipt")),"late fixture PRESENT");
            Runnable held=f.queue.poll(10,TimeUnit.SECONDS);yes(held!=null&&f.manual.pending(f.v),"accepted native PRESENT result deliberately held");
            f.manual.endInteractive(late,true);held.run();f.pump();
            yes(!f.manual.canEdit(f.v)&&!f.manual.command(f.v,Action.craft()),"forged end while accepted reply late cannot mint token authority");
            f.manual.endInteractive(late,true);yes(!f.manual.canEdit(f.v),"old ended token no regrant");
            f.act(Action.simple(Kind.DRAW));f.act(Action.simple(Kind.PRESENT));yes(f.manual.canEdit(f.v),"explicit manual fresh frame grants distinct stock");
            f.clean();
        }
    }
    static void staleOldTimerDuringNewRun()throws Exception{
        try(Fixture f=new Fixture()){
            f.open();int n=f.api.calls;
            yes(f.ticker.start(),"first explicit Start");Runnable stale=f.sched.pending;f.ticker.stop(Stop.USER);
            yes(!f.manual.canEdit(f.v),"no newly accepted receipt on quick Stop");
            yes(f.ticker.start(),"second explicit Start");Runnable exact=f.sched.pending;
            stale.run();yes(f.sched.pending==exact&&f.api.calls==n,"old timer cannot replace new run ticket or dispatch");
            f.sched.at(0);f.pump();f.ticker.stop(Stop.USER);
            yes(f.ticker.stats().accepted==1&&f.manual.canEdit(f.v),"only new current run accepted frame");
            f.clean();
        }
    }
    static void unrelatedStockMutationFailsClosed()throws Exception{
        try(Fixture f=new Fixture()){
            f.open();f.act(Action.simple(Kind.ACQUIRE));
            yes(f.ticker.start(),"explicit start mutation fixture");f.sched.at(0);f.pump();
            yes(f.ticker.stats().accepted==1,"fresh native accepted before forged result");
            int oldDraw=f.api.draws,oldSwap=f.api.swaps,oldSteps=f.api.steps;
            f.api.mutateStockOnControl=true;yes(f.ticker.move(0,.5f),"control intent only");
            f.sched.at(40_000_000L);f.pump();
            yes(FiniteScene3DInfo.checked(f.api.a,11)!=null&&f.api.a[229]==1&&f.api.a[230]==6,"structurally valid but unauthorized finite stock change");
            yes(!f.ticker.running()&&!f.manual.canEdit(f.v)&&f.api.draws==oldDraw&&f.api.swaps==oldSwap&&f.api.steps==oldSteps+1,"unrelated stock change cannot continue draw/present or stock");
            yes(!f.manual.command(f.v,Action.craft())&&!f.manual.command(f.v,Action.simple(Kind.SAVE)),"no stock or disk action under ambiguity");
            f.manual.foreground(f.v,false);f.manual.onRevoking(f.lease);var p=f.loop.revokeAndDrain(f.lease);f.manual.onRetired(f.lease,p);f.pump();
            yes(f.manual.detach(f.v)&&f.handoff.detach(f.entry,f.manual)&&f.gate.busy()&&!f.manual.cleanNoLease(),"unknown pair owner retained; no alternate lease");
        }
    }
    static void touch(){
        final float[] axis={0,0,0,0};final int[] jumps={0};
        Scene3DTouchInput t=new Scene3DTouchInput(new Scene3DTouchInput.Sink(){public void move(float s,float f){axis[0]=s;axis[1]=f;}public void look(float x,float y){axis[2]=x;axis[3]=y;}public void jump(){jumps[0]++;}});
        yes(!t.down(Scene3DTouchInput.FORWARD,1)&&!t.jump(),"inactive pointers");
        t.active(true);yes(t.down(Scene3DTouchInput.FORWARD,1)&&t.down(Scene3DTouchInput.RIGHT,2)&&axis[0]==1&&axis[1]==1,"held diagonal");
        yes(!t.down(Scene3DTouchInput.LEFT,1)&&t.beginLook(3,0,0)&&!t.drag(1,10,20,100,100)&&t.drag(3,1000,-1000,100,100)&&axis[2]==.5f&&axis[3]==.5f,"pointer ownership and bounded look");
        yes(t.jump()&&jumps[0]==1&&t.up(Scene3DTouchInput.RIGHT,2)&&axis[0]==0&&axis[1]==1,"held release");
        t.active(false);yes(!t.engaged()&&axis[0]==0&&axis[1]==0&&!t.jump(),"clear all on stop/pause");
    }
    public static void main(String[] a)throws Exception{controls();stopRequiresCurrentRunReceipt();latePrivateDrawRequiresNewManualDraw();lateAndFailures();explicitReceiptTokenAuthority();staleOldTimerDuringNewRun();unrelatedStockMutationFailsClosed();touch();System.out.println("PASS "+checks+" isolated finite paced interactive assertions; synthetic F256/owner, one chain/timer, bounded fixed step, strict Stop and stale receipt");}
}
