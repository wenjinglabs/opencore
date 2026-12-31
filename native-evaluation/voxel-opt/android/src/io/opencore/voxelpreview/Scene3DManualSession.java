// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.function.Consumer;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;

/** One process-held, explicit, read-only original 3D preview. Main-thread
 * authority/one-use publication over the existing route and EGL owner. No
 * Android Activity reference in operation tickets; no direct JNI/GL/save. */
final class Scene3DManualSession<S> {
    static final class Visit {private Visit(){}}
    interface Observer {void refresh();}
    private final Scene3DRoute route;
    final EglOwnerLoop<S> loop;
    private final Executor main,cpu;private final Runnable parkedCheck;
    private final Thread ui;
    private Visit visit;private Observer observer;private boolean foreground;private Object focusEpoch;
    private Object pending;private boolean authorityUnknown,retireRequested;
    private Interactive interactive;
    private Scene3DOwnerRoutePort<S> port;private SurfaceLease<S> portLease;private OwnerToken owner;
    private String notice="请选择逻辑缓冲尺寸，明确打开只读样例。";
    Scene3DManualSession(Scene3DRoute route,EglOwnerLoop<S> loop,Executor main,Executor cpu){this(route,loop,main,cpu,()->{});}
    Scene3DManualSession(Scene3DRoute route,EglOwnerLoop<S> loop,Executor main,Executor cpu,Runnable parkedCheck){
        if(route==null||loop==null||main==null||cpu==null||parkedCheck==null)throw new IllegalArgumentException("trusted adapters");
        this.route=route;this.loop=loop;this.main=main;this.cpu=cpu;this.parkedCheck=parkedCheck;ui=Thread.currentThread();
    }
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("main thread only");}
    Visit claim(Observer observer){ui();if(this.visit!=null||observer==null)return null;this.observer=observer;notice="等待明确操作；历史原生状态不是当前画面。";return visit=new Visit();}
    private boolean current(Visit v){return v!=null&&visit==v;}
    private boolean active(Visit v){return current(v)&&foreground;}
    private boolean sameFocus(Visit v,Object epoch){return active(v)&&epoch!=null&&focusEpoch==epoch;}
    void foreground(Visit v,boolean active){ui();if(!current(v))return;if(active&&!foreground){focusEpoch=new Object();notice="等待本次前台明确操作；保留状态仅为上次已核验快照。";}else if(!active){focusEpoch=null;interactive=null;}foreground=active;route.foreground(active);if(!active)notice="后台：已停止接收新操作，等待实际 EGL 退场。";notifyUi();}
    /** Caller must first drain its actual SurfaceHolder, never timeout-detach. */
    boolean detach(Visit v){ui();if(!current(v)||foreground||owner!=null&&loop.currentOwner(owner)||portLease!=null&&loop.drainProof(portLease)==null)return false;visit=null;observer=null;return true;}
    private void notifyUi(){ui();Observer o=observer;if(o!=null)o.refresh();else parkedCheck.run();}
    /** Exact process gate release proof; never based on stale UI result or no Activity alone. */
    boolean cleanNoLease(){ui();return visit==null&&pending==null&&port==null&&(owner==null||!loop.currentOwner(owner))&&!authorityUnknown&&!route.blocked()&&!route.busy()&&route.lease()==0&&route.authoritative()==null&&loop.canDispose();}
    private void say(Visit v,String text){if(active(v))notice=text;}
    private void say(Visit v,Object epoch,String text){if(sameFocus(v,epoch))notice=text;}
    String notice(Visit v){ui();return current(v)?notice:"另一界面持有会话。";}
    boolean pending(Visit v){ui();return current(v)&&(pending!=null||route.busy());}
    boolean blocked(Visit v){ui();return current(v)&&(authorityUnknown||route.blocked()||loop.phase()==Phase.QUARANTINED);}
    Scene3DPresentInfo snapshot(Visit v){ui();return current(v)?route.authoritative():null;}
    boolean hasCpu(Visit v){ui();return current(v)&&route.lease()>0;}
    boolean currentGl(Visit v){ui();return active(v)&&port!=null&&owner!=null&&loop.currentOwner(owner)&&!authorityUnknown&&!route.blocked();}
    boolean currentAccepted(Visit v){ui();return currentGl(v)&&pending==null&&!route.busy()&&route.hasFreshAcceptedSwap();}
    boolean drawReady(Visit v){ui();return currentGl(v)&&pending==null&&!route.busy()&&route.hasFreshOffscreen();}
    boolean retiring(Visit v){ui();return current(v)&&port!=null&&!currentGl(v)&&retireRequested;}
    boolean wantsSurfaceRevoke(Visit v){ui();return current(v)&&retireRequested;}
    boolean hasPort(Visit v){ui();return current(v)&&port!=null;}
    private boolean quiet(Visit v){return active(v)&&pending==null&&!route.busy()&&!authorityUnknown&&!route.blocked();}
    boolean canOpen(Visit v){ui();return quiet(v)&&route.lease()==0&&port==null&&loop.canSelectSize();}
    boolean canAttach(Visit v,SurfaceLease<S> lease){ui();Scene3DPresentInfo b=route.authoritative();return quiet(v)&&port==null&&b!=null&&b.generation()==0&&loop.attachable(lease);}
    boolean canClose(Visit v){ui();Scene3DPresentInfo b=route.authoritative();return quiet(v)&&port==null&&b!=null&&b.generation()==0&&!b.pending();}
    boolean canCancelRetired(Visit v){ui();Scene3DPresentInfo b=route.authoritative();return quiet(v)&&port==null&&b!=null&&b.generation()==0&&b.pending();}
    boolean open(Visit v){
        ui();if(!canOpen(v))return false;
        OpenTicket t=route.prepareOpen(new OpenSpec(41,0,0,0,19.2f,14.001f,28f,0));if(t==null)return false;
        Object op=pending=new Object(),epoch=focusEpoch;say(v,"正在打开固定只读样例；不保存、不创建真实世界文件。");
        try{cpu.execute(()->{long raw;try{raw=route.openWorker(t);}catch(Throwable e){raw=Long.MIN_VALUE;}final long result=raw;
            main.execute(()->{ui();if(pending!=op)return;pending=null;if(result==Long.MIN_VALUE)authorityUnknown=true;
                Scene3DPresentInfo b=route.authoritative();say(v,epoch,result>0&&b!=null&&b.lease()==result&&!route.blocked()?"原生只读样例已核验；下一步明确连接 Surface。":"打开结果未确认或被拒绝；无自动重试。状态 "+result);notifyUi();});});
        }catch(RejectedExecutionException ex){pending=null;route.cancelQueued(t);say(v,"CPU 工作未入队。");notifyUi();return false;}
        notifyUi();return true;
    }
    boolean attach(Visit v,SurfaceLease<S> lease){
        ui();if(!canAttach(v,lease))return false;
        SurfaceScope s=route.selectSurface(lease.size.width,lease.size.height);if(s==null)return false;
        AttachTicket t=route.prepareAttach(s);
        if(t==null){route.revokeSurface(s); /* do not guess scope destruction; no attach ticket */authorityUnknown=true;notifyUi();return false;}
        Scene3DOwnerRoutePort<S> p;
        try{p=new Scene3DOwnerRoutePort<>(route,loop,lease,s,t);}catch(RuntimeException e){route.cancelQueued(t);route.revokeSurface(s);authorityUnknown=true;notifyUi();return false;}
        port=p;portLease=lease;owner=null;retireRequested=false;Object op=pending=new Object(),epoch=focusEpoch;say(v,"等待实际严格 EGL 配置与原生连接。");
        loop.attach(lease,p).whenCompleteAsync((result,error)->{
            ui();if(pending==op)pending=null;if(port!=p){notifyUi();return;}
            if(error==null&&result!=null&&result.state==AttachState.ATTACHED&&sameFocus(v,epoch)&&loop.currentOwner(result.owner)&&p.context()!=null&&!retireRequested){
                owner=result.owner;say(v,epoch,"EGL 所有者与原生代次已核验；请明确获取默认提交路径，再绘制。");
            }else{
                owner=null;interactive=null;retireRequested=true;p.revokeLease(lease);loop.beginRevoke(lease);
                say(v,epoch,"连接未获得当前有效收据；仅退场，不自动回退/重连。");
            }notifyUi();
        },main);notifyUi();return true;
    }
    /** Exact lifecycle listener; old lease cannot revoke a new route. */
    void onRevoking(SurfaceLease<S> lease){
        ui();if(lease!=null&&lease==portLease&&port!=null){interactive=null;port.revokeLease(lease);owner=null;retireRequested=true;}
    }
    void onRetired(SurfaceLease<S> lease,Retirement proof){
        ui();if(lease==null||lease!=portLease||port==null||proof==null||proof!=loop.drainProof(lease))return;
        boolean scopeCleared=proof.mode!=RetireMode.NO_NATIVE||proof.clean()&&port.finishCleanNoNative(proof);
        Scene3DPresentInfo b=route.authoritative();if(scopeCleared&&proof.clean()&&!route.blocked()&&b!=null&&b.generation()==0&&route.ownerContext()==null){
            port=null;portLease=null;owner=null;retireRequested=false;
            if(foreground)notice=proof.quarantined?"旧所有者已退场但仍隔离；不创建新 EGL。":"旧 EGL 已退场；CPU 会话及待处理转换保留。";
        }else{
            owner=null;retireRequested=true;if(foreground)notice="旧所有者已停止派发，但退场/原生状态未确认；保持隔离，不重开。";
        }notifyUi();
    }
    /** Preview-specific allowlist; no copy, teleport, persistence, edits. */
    static boolean manualAction(Action a){if(a==null)return false;switch(a.kind){
        case STEP:case LOOK:case JUMP:case SHIFT:case STAGE:case COMMIT:case CANCEL:case DRAW:case DEFAULT_ACQUIRE:case PRESENT_DEFAULT:case RESET:return true;
        default:return false;}}
    /** Explicit user-started interactive visit. No raw EGL access/native path.
     * Same exact existing manual route; while active, commands may ONLY pass
     * through the one interactive sequence. */
    static final class Interactive {private final Visit visit;private final Object epoch;private final Object port;private final OwnerToken owner;
        private Interactive(Visit v,Object e,Object p,OwnerToken o){visit=v;epoch=e;port=p;owner=o;}}
    static final class InteractiveReceipt {final Kind kind;final long status;final Scene3DPresentInfo snapshot;private InteractiveReceipt(Kind k,long status,Scene3DPresentInfo s){kind=k;this.status=status;snapshot=s;}}
    Interactive beginInteractive(Visit v){ui();Scene3DPresentInfo b=route.authoritative();if(interactive!=null||!quiet(v)||!currentGl(v)||b==null||b.pending()||b.fault()!=0)return null;return interactive=new Interactive(v,focusEpoch,port,owner);}
    private boolean exactInteractive(Interactive i){return i!=null&&i==interactive&&sameFocus(i.visit,i.epoch)&&i.port==port&&i.owner==owner&&currentGl(i.visit);}
    Scene3DPresentInfo interactiveSnapshot(Interactive i){ui();return exactInteractive(i)&&pending==null&&!route.busy()?route.authoritative():null;}
    void endInteractive(Interactive i){ui();if(i!=null&&i==interactive)interactive=null;}
    boolean interactiveCommand(Interactive i,Action action,Consumer<InteractiveReceipt> done){
        ui();if(done==null||!exactInteractive(i)||action==null)return false;
        switch(action.kind){case DEFAULT_ACQUIRE:case LOOK:case STEP:case JUMP:case DRAW:case PRESENT_DEFAULT:break;default:return false;}
        return commandInner(i.visit,action,i,done);
    }
    boolean command(Visit v,Action a){ui();return interactive==null&&commandInner(v,a,null,null);}
    private boolean commandInner(Visit v,Action a,Interactive i,Consumer<InteractiveReceipt> done){
        ui();if(!quiet(v)||!currentGl(v)||!manualAction(a)||i!=null&&!exactInteractive(i))return false;
        Command c=route.prepare(a);if(c==null)return false;Object op=pending=new Object(),epoch=focusEpoch;Scene3DOwnerRoutePort<S> p=port;OwnerToken o=owner;SurfaceLease<S> lease=portLease;
        if(i==null)say(v,"正在执行明确操作 "+a.kind+"；等待核验收据。");
        loop.command(o,p.command(c)).whenCompleteAsync((result,error)->{
            ui();if(pending==op)pending=null;p.discardResult(c,result);
            if(port!=p){if(done!=null)done.accept(null);notifyUi();return;}
            Completion accepted=sameFocus(v,epoch)&&owner==o&&error==null?p.takeForUi(loop,o,c,result):null;
            if(accepted!=null&&i==null){
                boolean ok=accepted.status==0||(a.kind==Kind.SHIFT||a.kind==Kind.DEFAULT_ACQUIRE)&&accepted.status>0||a.kind==Kind.STAGE&&accepted.status==1;
                if(a.kind==Kind.PRESENT_DEFAULT&&ok){if(currentAccepted(v))say(v,epoch,"EGL 已接受本次明确提交（不代表物理显示或 FPS）。序号 "+accepted.snapshot.swapsAccepted());else say(v,epoch,"当前没有可核验的新提交收据。");}
                else say(v,epoch,ok?"已核验 "+a.kind+"，状态 "+accepted.status+"。":"明确操作被拒绝，状态 "+accepted.status+"。");
            }else if(i==null)say(v,epoch,"本次没有可发布的新收据；不会自动重试。");
            if(!loop.currentOwner(o)){owner=null;interactive=null;retireRequested=true;p.revokeLease(lease);loop.beginRevoke(lease);}
            if(done!=null)done.accept(exactInteractive(i)&&accepted!=null?new InteractiveReceipt(a.kind,accepted.status,accepted.snapshot):null);
            if(i==null||!exactInteractive(i))notifyUi();
        },main);if(i==null)notifyUi();return true;
    }
    boolean closeCpu(Visit v){ui();if(!canClose(v))return false;return cpuCommand(v,route.prepareClose(),true);}
    boolean cancelRetired(Visit v){ui();if(!canCancelRetired(v))return false;return cpuCommand(v,route.prepareCancelRetired(route.authoritative().ticket()),false);}
    private boolean cpuCommand(Visit v,CpuTicket t,boolean close){
        if(t==null)return false;Object op=pending=new Object(),epoch=focusEpoch;say(v,close?"正在明确关闭 CPU 样例。":"正在明确取消保留的待处理转换。");
        try{cpu.execute(()->{int raw;try{raw=route.executeCpu(t);}catch(Throwable e){raw=Integer.MIN_VALUE;}final int result=raw;
            main.execute(()->{ui();if(pending!=op)return;pending=null;if(result==Integer.MIN_VALUE)authorityUnknown=true;
                CpuReceipt receipt=sameFocus(v,epoch)?route.takeCpuCompletion(t):null;
                say(v,epoch,receipt!=null&&receipt.status==0?(close?"CPU 样例已核验关闭。":"待处理转换已核验取消。"):"CPU 操作无当前核验成功收据；无自动重试。状态 "+result);notifyUi();});});
        }catch(RejectedExecutionException e){pending=null;route.cancelQueued(t);say(v,"CPU 工作未入队。");notifyUi();return false;}
        notifyUi();return true;
    }
}
