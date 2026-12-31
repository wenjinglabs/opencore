// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Consumer;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.FiniteScene3DRoute.*;

/** Main-side process-held editable original multi-Y session. Exactly one
 * F256 authority, CPU owner, and existing strict EGL owner. No JNI/Android
 * or file path here. No automatically scheduled draw, save, discard,
 * retry, reopen, alternate spawn, renderer or native takeover. */
final class FiniteScene3DManualSession<S> {
    static final class Visit {private Visit(){}}
    interface Observer {void refresh();}
    /** Current UI-consumed exact native prepare receipt. UI must visibly
     * display the distinction and offer independent yes/no actions. This
     * object grants nothing after focus/lifecycle invalidation. */
    static final class Modal {
        private final Visit visit;private final Object focus;private final Consent consent;
        final boolean cleanRecovery;
        final long live,saved,operation;
        final int blocked;
        private Modal(Visit v,Object epoch,Consent c,FiniteScene3DInfo s){
            visit=v;focus=epoch;consent=c;cleanRecovery=c.cleanRecovery;
            live=s.live();saved=s.saved();operation=s.operation();blocked=s.blocked();
        }
    }
    /** Only typed UI proposals; no raw native Command exposure. */
    static final class Action {
        final Kind kind;final int x,y,z;final float a,b,c,d,e;
        private Action(Kind k,int x,int y,int z,float a,float b,float c,float d,float e){kind=k;this.x=x;this.y=y;this.z=z;this.a=a;this.b=b;this.c=c;this.d=d;this.e=e;}
        static Action simple(Kind k){
            if(k==null)throw new IllegalArgumentException("action");
            switch(k){case ACQUIRE:case DRAW:case PRESENT:case STAGE:case COMMIT:case CANCEL:case SAVE:case RECONCILE:case RESET:case CLOSE:case PREPARE_DISCARD:case PREPARE_RECOVERY:return new Action(k,0,0,0,0,0,0,0,0);default:throw new IllegalArgumentException("explicit typed action required");}
        }
        static Action step(float dt,float strafe,float forward,boolean jump){return new Action(Kind.CONTROL,jump?2:0,0,0,dt,strafe,forward,0,0);}
        static Action look(float yaw,float pitch){return new Action(Kind.CONTROL,1,0,0,0,0,0,yaw,pitch);}
        static Action craft(){return new Action(Kind.CRAFT,1,0,0,0,0,0,0,0);}
        static Action shift(int dx,int dy,int dz){return new Action(Kind.BEGIN_SHIFT,dx,dy,dz,0,0,0,0,0);}
        static Action teleport(int x,int y,int z,float fx,float fy,float fz){return new Action(Kind.BEGIN_TELEPORT,x,y,z,fx,fy,fz,0,0);}
        static Action teleportCurrent(float x,float y,float z){return new Action(Kind.TELEPORT_CURRENT,0,0,0,x,y,z,0,0);}
        static Action edit(int action){return new Action(Kind.EDIT,action,0,0,0,0,0,0,0);}
    }
    private final Thread ui=Thread.currentThread();
    private final FiniteScene3DRoute route;private final FiniteScene3DExecution execution;private final FiniteScene3DCpuPort cpuPort;
    final EglOwnerLoop<S> loop;
    private final Executor main,cpu;private final Runnable parkedCheck;
    private final FiniteScene3DEntryHandoff handoff;private final StreamingEntryGate.Entry entry;
    private Visit visit;private Observer observer;private Object focus;private boolean foreground;
    private Object pending;private boolean retireRequested,authorityUnknown;
    // Main dispatch failures conservatively freeze the process-held session.
    // A missing UI callback is not permission to create another route.
    private volatile boolean deliveryLost;
    private FiniteScene3DOwnerPort<S> port;private SurfaceLease<S> lease;private OwnerToken owner;
    private Modal modal;
    private Interactive interactive;
    // A stop with in-flight work cannot turn a late historical receipt into
    // manual edit authority. Require another explicitly accepted frame.
    private boolean manualFrameRequired,manualDrawProved;
    private String notice="请选择原创新存档的明确打开/创建参数。";
    /** Build one exact route+execution+CPU port together on the UI owner:
     * no caller-supplied foreign route/port mix. CPU Thread identity is
     * obtained by the trusted process executor before this construction. */
    FiniteScene3DManualSession(FiniteScene3DEntryHandoff handoff,StreamingEntryGate.Entry entry,Thread cpuWorker,FiniteScene3DExecution.NativeCalls calls,EglOwnerLoop<S> loop,Executor main,Executor cpu,Runnable parkedCheck){
        if(handoff==null||entry==null||cpuWorker==null||calls==null||loop==null||main==null||cpu==null||parkedCheck==null)throw new IllegalArgumentException("trusted exact adapters");
        route=new FiniteScene3DRoute(cpuWorker);execution=new FiniteScene3DExecution(route,calls);cpuPort=new FiniteScene3DCpuPort(route,execution,cpuWorker);
        this.loop=loop;this.main=main;this.cpu=cpu;this.parkedCheck=parkedCheck;this.handoff=handoff;this.entry=entry;
        if(!handoff.bind(entry,this))throw new IllegalStateException("one exact finite process binding");
    }
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("main thread only");}
    private boolean current(Visit v){return v!=null&&visit==v;}
    private boolean active(Visit v){return current(v)&&foreground&&handoff.current(entry,this);}
    private boolean sameFocus(Visit v,Object epoch){return active(v)&&epoch!=null&&epoch==focus;}
    private void notifyUi(){ui();Observer o=observer;if(o!=null)o.refresh();else parkedCheck.run();}
    private void say(Visit v,Object epoch,String text){if(sameFocus(v,epoch))notice=text;}
    /** Fresh result may publish only after acceptance of its initial main
     * submission. Same-main inline/wrong-thread/throw-after-enqueue cannot
     * consume a result. A real another-thread post can run early: it marks
     * that wakeup consumed without publishing. Once the initial execute
     * returns successfully, one replacement wakeup may consume the already
     * acknowledged result. It does not need a second acknowledgement (which
     * would permit the same early race indefinitely). One gate CAS permits
     * either delivery or failure, never both; no native action is retried. */
    private void post(Runnable r){
        Thread sender=Thread.currentThread();
        // 0 submitting, 1 acknowledged, 2 early async, 3 failed, 4 delivered
        AtomicInteger gate=new AtomicInteger();
        Runnable deliver=()->{
            if(Thread.currentThread()!=ui||deliveryLost){
                for(;;){
                    int g=gate.get();if(g==3||g==4)return;
                    if(gate.compareAndSet(g,3)){deliveryLost=true;return;}
                }
            }
            for(;;){
                int g=gate.get();
                if(g==1){if(gate.compareAndSet(1,4)){if(!deliveryLost)r.run();return;}continue;}
                if(g==0){
                    if(!gate.compareAndSet(0,2))continue;
                    if(sender==ui){gate.set(3);deliveryLost=true;} // synchronous UI reentry
                    return;
                }
                return;
            }
        };
        try{main.execute(deliver);}catch(RuntimeException failure){gate.set(3);deliveryLost=true;return;}
        if(gate.compareAndSet(0,1))return;
        if(!gate.compareAndSet(2,1))return;
        // Only the genuine other-thread early callback can reach here. The
        // ORIGINAL posting succeeded; the replacement is just a wakeup for
        // that exact accepted result. It cannot inline on the UI sender.
        try{main.execute(deliver);}catch(RuntimeException failure){
            // If the wakeup already delivered on the correct UI thread,
            // acceptance of the original is still proved. Otherwise failure
            // wins the single gate and any later wakeup cannot publish.
            if(gate.compareAndSet(1,3))deliveryLost=true;
        }
    }
    Visit claim(Observer o){ui();if(visit!=null||o==null||!handoff.current(entry,this))return null;observer=o;manualFrameRequired=true;manualDrawProved=false;notice="等待明确操作；上次原生快照不是当前成功收据。";return visit=new Visit();}
    void foreground(Visit v,boolean value){
        ui();if(!current(v)||foreground==value||value&&!handoff.current(entry,this))return;foreground=value;modal=null;
        focus=value?new Object():null;route.foreground(value);
        if(!value){notice="已停止新操作；保留 CPU、未保存编辑和待转换。";requestRetire();}
        else notice="本次前台需明确操作；不会自动打开、保存或恢复提交。";
        notifyUi();
    }
    /** Caller first performs actual strict SurfaceHolder drain. If cleanup
     * proof absent, retain the process owner and deny a new visit. */
    boolean detach(Visit v){
        ui();if(!current(v)||foreground||port!=null&&loop.drainProof(lease)==null||owner!=null&&loop.currentOwner(owner))return false;
        modal=null;visit=null;observer=null;return true;
    }
    boolean detached(){ui();return visit==null&&!foreground;}
    boolean cleanNoLease(){
        ui();return visit==null&&interactive==null&&pending==null&&port==null&&owner==null&&!authorityUnknown&&!deliveryLost&&
            !route.blockedByUnknown()&&!route.hasLease()&&route.state()==null&&loop.canDispose()&&loop.phase()!=Phase.QUARANTINED;
    }
    String notice(Visit v){ui();return current(v)?notice:"已有另一界面持有此会话。";}
    FiniteScene3DInfo snapshot(Visit v){ui();return current(v)?route.state():null;}
    boolean pending(Visit v){ui();return current(v)&&pending!=null;}
    boolean blocked(Visit v){ui();return current(v)&&(authorityUnknown||deliveryLost||route.blockedByUnknown()||loop.phase()==Phase.QUARANTINED);}
    boolean hasCpu(Visit v){ui();return current(v)&&route.hasLease();}
    boolean currentGl(Visit v){ui();return active(v)&&port!=null&&owner!=null&&!retireRequested&&loop.currentOwner(owner)&&!blocked(v);}
    boolean hasPort(Visit v){ui();return current(v)&&port!=null;}
    boolean retiring(Visit v){ui();return current(v)&&port!=null&&retireRequested;}
    boolean wantsSurfaceRevoke(Visit v){ui();return current(v)&&retireRequested;}
    boolean drawReady(Visit v){ui();return interactive==null&&(!manualFrameRequired||manualDrawProved)&&currentGl(v)&&pending==null&&route.freshDrawForUi();}
    boolean canEdit(Visit v){ui();return interactive==null&&!manualFrameRequired&&currentGl(v)&&pending==null&&route.canEdit();}
    private boolean quiet(Visit v){return active(v)&&pending==null&&!blocked(v)&&modal==null;}
    private boolean retired(Visit v){FiniteScene3DInfo s=route.state();return quiet(v)&&port==null&&owner==null&&s!=null&&s.generation()==0;}
    boolean canOpen(Visit v){ui();return interactive==null&&quiet(v)&&!route.hasLease()&&route.state()==null&&port==null&&loop.canSelectSize();}
    boolean canAttach(Visit v,SurfaceLease<S> exact){ui();FiniteScene3DInfo s=route.state();return interactive==null&&quiet(v)&&port==null&&s!=null&&s.generation()==0&&loop.attachable(exact);}
    /** Read-only control availability hint. Native/route checks remain the
     * authority at issue/dispatch; UI cannot obtain a command from metadata. */
    boolean can(Visit v,Kind kind){ui();return interactive==null&&(kind!=Kind.PRESENT||!manualFrameRequired||manualDrawProved)&&canInner(v,kind);}
    private boolean canInner(Visit v,Kind kind){
        if(!quiet(v)||kind==null)return false;
        FiniteScene3DInfo s=route.state();if(s==null)return false;boolean gl=currentGl(v),idle=!s.pending(),healthy=s.fault()==0,clean=!s.dirty()&&s.blocked()==0;
        switch(kind){
            case ACQUIRE:return gl&&healthy&&!s.route();
            case CONTROL:case TELEPORT_CURRENT:return gl&&idle&&s.blocked()==0;
            case BEGIN_SHIFT:case BEGIN_TELEPORT:return gl&&idle&&clean;
            case STAGE:return gl&&s.pending()&&s.staged()<s.total();
            case COMMIT:return gl&&s.pending()&&s.staged()==s.total();
            case CANCEL:return (gl||retired(v))&&s.pending();
            case DRAW:return gl&&healthy;
            case PRESENT:return gl&&healthy&&s.route()&&route.freshDrawForUi();
            case EDIT:case CRAFT:return canEdit(v);
            case RESET:return gl&&s.fault()==1;
            case SAVE:return retired(v)&&idle&&s.blocked()==0;
            case RECONCILE:return retired(v)&&idle&&s.blocked()!=0;
            case CLOSE:return retired(v)&&idle&&clean;
            case PREPARE_DISCARD:return retired(v)&&idle&&!clean;
            case PREPARE_RECOVERY:return retired(v)&&idle&&clean&&s.closeRejection()>0;
            default:return false;
        }
    }
    boolean open(Visit v,Open spec){ui();if(spec==null||!canOpen(v))return false;return cpuCommand(v,route.open(spec));}
    boolean attach(Visit v,SurfaceLease<S> exact){
        ui();if(!canAttach(v,exact))return false;
        final FiniteScene3DOwnerPort<S> p;
        try{p=FiniteScene3DOwnerPort.prepare(route,execution,loop,exact);}catch(RuntimeException failed){authorityUnknown=true;notifyUi();return false;}
        if(p==null)return false;
        port=p;lease=exact;owner=null;retireRequested=false;manualFrameRequired=true;manualDrawProved=false;
        Object op=pending=new Object(),epoch=focus;say(v,epoch,"正在核验实际 EGL 所有者和原生连接。");
        CompletableFuture<AttachOutcome> f=p.start();
        if(f==null){pending=null;requestRetire();notifyUi();return false;}
        f.whenComplete((result,error)->post(()->{
            ui();if(pending!=op){authorityUnknown=true;notifyUi();return;}pending=null;
            if(port!=p){if(loop.drainProof(exact)==null||!p.cleanScope())authorityUnknown=true;notifyUi();return;}
            Completion c=error==null&&sameFocus(v,epoch)&&!retireRequested?p.takeAttachForUi(result):null;
            if(c!=null&&c.nativeStatus==0&&loop.currentOwner(result.owner)){
                owner=result.owner;say(v,epoch,"实际 EGL 连接已核验；下一步明确获取提交路径。");
            }else{
                requestRetire();say(v,epoch,"连接没有当前有效收据；只退场，不自动回退。");
            }
            notifyUi();
        }));notifyUi();return true;
    }
    // Ordinary lifecycle revokes before caller's SurfaceHolder mandatory
    // barrier; asynchronous refusal may also immediately request exact
    // owner stop. No wait on UI inside this session.
    private void requestRetire(){
        if(interactive!=null)interactive.acceptedFrame=null;
        interactive=null;manualFrameRequired=true;manualDrawProved=false;
        if(port==null)return;owner=null;retireRequested=true;port.revokeLease(lease);loop.beginRevoke(lease);
    }
    void onRevoking(SurfaceLease<S> exact){ui();if(exact!=null&&exact==lease&&port!=null)requestRetire();}
    void onRetired(SurfaceLease<S> exact,Retirement proof){
        ui();if(exact==null||exact!=lease||port==null||proof==null||loop.drainProof(exact)!=proof)return;
        if(interactive!=null)interactive.acceptedFrame=null;
        interactive=null;manualFrameRequired=true;manualDrawProved=false;
        boolean clean=proof.clean()&&(proof.mode!=RetireMode.NO_NATIVE||port.cleanScope()||port.finishCleanNoNative(proof));
        FiniteScene3DInfo s=route.state();
        if(clean&&port.cleanScope()&&!route.blockedByUnknown()&&s!=null&&s.generation()==0){
            port=null;lease=null;owner=null;retireRequested=false;
            if(foreground)notice=proof.quarantined?"退场已核验但旧所有者仍隔离；不接管。":"EGL 已退场；保留 CPU、未保存编辑和待转换。";
        }else{
            owner=null;retireRequested=true;authorityUnknown=true;if(foreground)notice="旧所有者退场或原生状态未完全核验；保持隔离，不关闭或丢弃。";
        }
        notifyUi();
    }
    private Command make(Action a){switch(a.kind){
        case ACQUIRE:return route.acquire();case CONTROL:return route.control(a.x,a.a,a.b,a.c,a.d,a.e);
        case CRAFT:return route.craft();case BEGIN_SHIFT:return route.shift(a.x,a.y,a.z);
        case BEGIN_TELEPORT:return route.teleport(a.x,a.y,a.z,a.a,a.b,a.c);
        case TELEPORT_CURRENT:return route.teleportCurrent(a.a,a.b,a.c);
        case STAGE:return route.stage();case COMMIT:return route.commit();case CANCEL:return route.cancelMove();
        case DRAW:return route.draw();case PRESENT:return route.present();case EDIT:return route.edit(a.x);
        case SAVE:return route.save();case RECONCILE:return route.reconcile();case RESET:return route.reset();case CLOSE:return route.close();
        case PREPARE_DISCARD:return route.prepareDiscard();case PREPARE_RECOVERY:return route.prepareRecovery();
        default:return null;
    }}
    /** Same private route and generation, never another CPU/GL owner.
     * A current run permits only the fixed pacing chain's whitelist. */
    static final class Interactive {
        private final Visit visit;private final Object focus,port;private final OwnerToken owner;
        private FiniteScene3DInfo acceptedFrame;
        private Interactive(Visit v,Object f,Object p,OwnerToken o){visit=v;focus=f;port=p;owner=o;}
    }
    static final class InteractiveReceipt {
        final Kind kind;final long status;final FiniteScene3DInfo snapshot;
        private InteractiveReceipt(Completion c){kind=c.kind();status=c.nativeStatus;snapshot=c.state;}
    }
    Interactive beginInteractive(Visit v){
        ui();FiniteScene3DInfo s=route.state();
        if(interactive!=null||!quiet(v)||!currentGl(v)||s==null||s.pending()||s.fault()!=0||s.blocked()!=0)return null;
        manualFrameRequired=true;manualDrawProved=false;notice="明确开始固定 30 Hz 交互；不自动合成、放置、移除、保存或提交转换。";
        return interactive=new Interactive(v,focus,port,owner);
    }
    private boolean exactInteractive(Interactive i){return i!=null&&interactive==i&&sameFocus(i.visit,i.focus)&&i.port==port&&i.owner==owner&&currentGl(i.visit);}
    FiniteScene3DInfo interactiveSnapshot(Interactive i){ui();return exactInteractive(i)&&pending==null?route.state():null;}
    boolean interactiveCurrent(Interactive i){ui();return exactInteractive(i);}
    void endInteractive(Interactive i,boolean explicitQuiescentStop){
        ui();if(i==null||interactive!=i)return;
        // Quiescent exact accepted frame may be deliberately edited after
        // Stop; a later action receipt cannot grant it automatically.
        boolean editReady=explicitQuiescentStop&&exactInteractive(i)&&pending==null&&i.acceptedFrame!=null&&i.acceptedFrame==route.state()&&route.canEdit();
        i.acceptedFrame=null;
        interactive=null;manualFrameRequired=!editReady;manualDrawProved=false;
        if(sameFocus(i.visit,i.focus))notice=editReady?"交互已停止；当前新收据只允许手动尝试一次合成或编辑。":"交互已停止；先等待当前操作，再明确绘制、提交新帧。";
    }
    boolean interactiveCommand(Interactive i,Action a,Consumer<InteractiveReceipt> done){
        ui();if(done==null||a==null||!exactInteractive(i)||!canInner(i.visit,a.kind))return false;
        switch(a.kind){
            case CONTROL:
                if(a.x==1){if(!Float.isFinite(a.d)||!Float.isFinite(a.e)||Math.abs(a.d)>.5f||Math.abs(a.e)>.5f)return false;}
                else if(a.x!=0&&a.x!=2||a.a!=1f/30f||!Float.isFinite(a.b)||!Float.isFinite(a.c)||Math.abs(a.b)>1||Math.abs(a.c)>1)return false;
                break;
            case ACQUIRE:case DRAW:case PRESENT:break;
            default:return false;
        }
        Command c=make(a);if(c==null)return false;
        if(c.surface==null){route.cancelQueuedMain(c);return false;}
        i.acceptedFrame=null;return glCommand(i.visit,c,i,done);
    }
    boolean command(Visit v,Action a){
        ui();if(a==null||!can(v,a.kind))return false;Command c=make(a);if(c==null)return false;
        if(c.kind!=Kind.PRESENT){manualFrameRequired=true;manualDrawProved=false;}
        return c.surface==null?cpuCommand(v,c):glCommand(v,c,null,null);
    }
    private boolean glCommand(Visit v,Command c,Interactive i,Consumer<InteractiveReceipt> done){
        FiniteScene3DOwnerPort<S> p=port;OwnerToken token=owner;SurfaceLease<S> exact=lease;
        if(!currentGl(v)||p==null||token==null){if(p!=null)p.cancelUnsubmitted(c);else authorityUnknown=true;notifyUi();return false;}
        Object op=pending=new Object(),epoch=focus;if(i==null)say(v,epoch,"正在明确执行 "+c.kind+"；等待当前收据。");
        CompletableFuture<CommandResult<FiniteScene3DExecution.Reply>> f=p.submit(c);
        if(f==null){pending=null;p.cancelUnsubmitted(c);requestRetire();notifyUi();return false;}
        f.whenComplete((result,error)->post(()->{
            ui();if(pending!=op){authorityUnknown=true;if(done!=null)done.accept(null);notifyUi();return;}pending=null;
            boolean fresh=port==p&&owner==token&&sameFocus(v,epoch)&&error==null;
            Completion got=fresh?p.takeForUi(loop,token,c,result):null;
            if(!fresh)p.discardResult(c,result);
            if(got!=null){
                if(i==null){
                    if(c.kind==Kind.DRAW)manualDrawProved=got.nativeStatus==0&&route.freshDrawForUi();
                    else if(c.kind==Kind.PRESENT){
                        if(got.nativeStatus==0&&route.canEdit()&&(!manualFrameRequired||manualDrawProved))manualFrameRequired=false;
                        manualDrawProved=false;
                    }else manualDrawProved=false;
                    deliver(v,epoch,got);
                }else if(exactInteractive(i)&&c.kind==Kind.PRESENT&&got.nativeStatus==0&&got.state!=null&&got.state==route.state()&&route.canEdit()){
                    i.acceptedFrame=got.state; // exact actual receipt for this token
                }
            }else{
                say(v,epoch,"没有当前成功收据；不自动重试。");
                if(port==p)requestRetire(); // stale/unknown/render-error route cannot remain user-editable
            }
            if(port==p&&!loop.currentOwner(token))requestRetire();
            // exact original port may have been fully drained before posted callback
            if(port!=p&&loop.drainProof(exact)==null)authorityUnknown=true;
            if(done!=null)done.accept(exactInteractive(i)&&got!=null?new InteractiveReceipt(got):null);
            if(i==null||!exactInteractive(i))notifyUi();
        }));if(i==null)notifyUi();return true;
    }
    private boolean cpuCommand(Visit v,Command c){
        if(c==null)return false;
        if(c.surface!=null||!active(v)||pending!=null){cpuPort.cancelQueued(c);return false;}
        Object op=pending=new Object(),epoch=focus;say(v,epoch,"正在明确执行 "+c.kind+"；等待核验。");
        AtomicBoolean canceled=new AtomicBoolean();
        try{cpu.execute(()->{
            FiniteScene3DExecution.Reply result;
            try{result=cpuPort.execute(c);}catch(Throwable unexpected){result=null;}
            final FiniteScene3DExecution.Reply r=result;
            if(canceled.get())return;
            post(()->{
                ui();if(canceled.get())return;if(pending!=op){authorityUnknown=true;notifyUi();return;}pending=null;
                if(r==null||(!r.dispatched&&sameFocus(v,epoch)))authorityUnknown=true;
                Completion got=!authorityUnknown&&sameFocus(v,epoch)?cpuPort.takeForUi(c,r):null;
                if(got!=null)deliver(v,epoch,got);
                else say(v,epoch,"无当前核验成功收据；保留权威状态，不自动重试。");
                notifyUi();
            });
        });}catch(RejectedExecutionException rejected){
            // A broken/replaced executor can enqueue before throwing. A
            // successful exact route cancellation is the only proof that
            // no native command was authorized. Otherwise retain exclusion.
            if(cpuPort.cancelQueued(c)){canceled.set(true);pending=null;say(v,epoch,"CPU 操作已确认在执行前取消。");}
            else{authorityUnknown=true;say(v,epoch,"CPU 调度未核验；保留当前所有权，不重试。");}
            notifyUi();return false;
        }
        catch(RuntimeException unexpected){authorityUnknown=true;notifyUi();return false;}
        notifyUi();return true;
    }
    private void deliver(Visit v,Object epoch,Completion c){
        if(!sameFocus(v,epoch))return;
        long rc=c.nativeStatus;Kind k=c.kind();
        if((k==Kind.PREPARE_DISCARD||k==Kind.PREPARE_RECOVERY)&&rc>0){
            Consent consent=route.takeConsent();FiniteScene3DInfo state=route.state();
            if(consent!=null&&state!=null){modal=new Modal(v,epoch,consent,state);say(v,epoch,consent.cleanRecovery?"已核验干净关闭障碍；需独立确认仅释放 CPU 所有权。":"已核验未保存/阻塞状态；需独立确认是否丢弃内存编辑。");}
            else say(v,epoch,"没有当前有效确认授权。");
        }else if(k==Kind.PRESENT&&rc==0)say(v,epoch,"实际 EGL 已接受本次提交（非物理显示/FPS 证明）。");
        else if(k==Kind.CRAFT&&rc==0)say(v,epoch,"已核验一次配方：消耗两份板岩，产出一份琥珀砖；未保存的库存需明确保存。");
        else if((k==Kind.CRAFT||k==Kind.EDIT)&&rc==-26)say(v,epoch,"当前库存不足；本次尝试已消耗当前帧授权，需重新绘制提交。");
        else if(k==Kind.EDIT&&rc==0)say(v,epoch,"已核验一次方块变化；放置消耗库存，移除不返还；未保存状态需明确保存。");
        else if(k==Kind.EDIT&&rc==1)say(v,epoch,"已核验本次尝试未改变方块；需要新的提交才可再编辑。");
        else if(k==Kind.SAVE&&rc==0)say(v,epoch,"已核验明确保存；请查看当前已存版本。");
        else if(k==Kind.RECONCILE&&rc==0)say(v,epoch,"已核验本次对账；当前脏/阻塞状态仍以快照为准，不等同保存成功。");
        else if(k==Kind.CONFIRM_DISCARD&&rc==0)say(v,epoch,"已核验明确丢弃未保存内存编辑并释放 CPU；不删除已存文件。");
        else if(k==Kind.CONFIRM_RECOVERY&&rc==0)say(v,epoch,"已核验明确释放受阻的干净 CPU 所有权；不删除已存文件。");
        else if(k==Kind.CONFIRM_RECOVERY&&rc==-25)say(v,epoch,"关闭障碍已修复，但 CPU 仍保留；需要明确正常关闭。");
        else if(rc==0||rc>0&&(k==Kind.OPEN||k==Kind.ACQUIRE||k==Kind.BEGIN_SHIFT||k==Kind.BEGIN_TELEPORT||k==Kind.STAGE))say(v,epoch,"已核验 "+k+"，状态 "+rc+"。");
        else say(v,epoch,"明确操作被拒绝/未改变状态 "+rc+"；不会自动重试。");
    }
    Modal modal(Visit v){ui();return active(v)&&modal!=null&&modal.visit==v&&modal.focus==focus?modal:null;}
    boolean confirm(Visit v,Modal exact,boolean decision){
        ui();if(interactive!=null||!active(v)||blocked(v)||pending!=null||port!=null||exact==null||modal!=exact||exact.visit!=v||exact.focus!=focus)return false;
        modal=null;Command c=route.confirm(exact.consent,decision);
        if(c==null){say(v,focus,"确认已失效；需要新的明确准备。");notifyUi();return false;}
        return cpuCommand(v,c);
    }
}
