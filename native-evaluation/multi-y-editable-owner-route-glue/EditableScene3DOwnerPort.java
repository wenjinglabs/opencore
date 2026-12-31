package io.opencore.voxelpreview;

import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.CompletableFuture;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;

/** Thin exact attachment/command/lifecycle adapter onto one existing strict
 * owner loop. Actual EGL, default swap and native authority remain in the
 * existing loop/route/native methods. No second worker or raw EGL handle.
 */
final class EditableScene3DOwnerPort<S> implements AttachPort,NativeAttachment {
    private final Thread ui;private final EglOwnerLoop<S> loop;private final SurfaceLease<S> lease;
    private final EditableScene3DRoute route;private final EditableScene3DExecution execution;
    private final Surface scope;private final Command attach;
    private final AtomicBoolean startReserved=new AtomicBoolean(),attachStarted=new AtomicBoolean(),revoked=new AtomicBoolean();
    private volatile EditableScene3DExecution.Reply attachReply;
    private volatile boolean generationReserved,scopeClean;
    private CompletableFuture<AttachOutcome> attachFuture; // main-owned, exact outer delivery
    private OwnerToken boundOwner;
    private Command pendingCommand;
    private CompletableFuture<CommandResult<EditableScene3DExecution.Reply>> pendingFuture;
    private EditableScene3DOwnerPort(EditableScene3DRoute route,EditableScene3DExecution execution,EglOwnerLoop<S> loop,SurfaceLease<S> lease,Surface scope,Command attach){
        this.ui=Thread.currentThread();this.route=route;this.execution=execution;this.loop=loop;this.lease=lease;this.scope=scope;this.attach=attach;
    }
    /** Reserve exact UI scope before requesting existing-loop attach.
     * Existing worker Thread accessor is identity only. Caller may not
     * interrupt/join it or infer EGL liveness from it. */
    static <S> EditableScene3DOwnerPort<S> prepare(EditableScene3DRoute route,EditableScene3DExecution execution,EglOwnerLoop<S> loop,SurfaceLease<S> lease){
        if(route==null||execution==null||!execution.belongsTo(route)||loop==null||lease==null)return null;
        Thread actual=loop.ownerThreadForLease(lease);if(actual==null)return null;
        Surface scope=route.reserveSurface(actual,lease.size.width,lease.size.height);if(scope==null)return null;
        Command c=route.attach(scope);
        if(c==null)throw new IllegalStateException("reserved route requires exact drain");
        return new EditableScene3DOwnerPort<>(route,execution,loop,lease,scope,c);
    }
    CompletableFuture<AttachOutcome> start(){
        if(Thread.currentThread()!=ui||revoked.get()||!startReserved.compareAndSet(false,true))return null;
        attachFuture=loop.attach(lease,this);return attachFuture;
    }
    boolean revokeLease(SurfaceLease<S> exact){
        if(Thread.currentThread()!=ui||exact!=lease)return false;
        revoked.set(true);return route.revokeSurface(scope);
    }
    private boolean revokeOwner(){
        if(!loop.onOwnerThread())return false;revoked.set(true);return route.revokeSurfaceFromOwner(scope);
    }
    boolean cleanScope(){return scopeClean&&!route.scopeCurrent(scope);}
    private boolean clearGeneration(){
        EditableScene3DInfo a=route.state();return !route.blockedByUnknown()&&a!=null&&a.generation()==0&&a.lastGeneration()==scope.generation&&!a.route();
    }
    @Override public NativeAttach attach(Size selected){
        if(!loop.onOwnerThread()||!startReserved.get()||selected==null||selected.width!=scope.width||selected.height!=scope.height||!attachStarted.compareAndSet(false,true))return NativeAttach.unknown();
        if(revoked.get()){
            route.cancelQueuedOwner(scope,attach);return route.blockedByUnknown()?NativeAttach.unknown():NativeAttach.refused();
        }
        EditableScene3DExecution.Reply result=execution.execute(attach);attachReply=result;
        EditableScene3DInfo a=route.state();
        if(route.blockedByUnknown())return NativeAttach.unknown();
        if(a==null||a.generation()==0)return NativeAttach.refused();
        if(a.generation()!=scope.generation)return NativeAttach.unknown();
        generationReserved=true;
        // Exact recovered authoritative generation can be retired safely but
        // never presented as a fresh attached UI success.
        if(!result.dispatched||!result.known||result.status!=0||result.completion==null||result.readbackOnly||revoked.get()||a.fault()!=0)
            return NativeAttach.reservedUnusable(this);
        return NativeAttach.ready(this);
    }
    private static <T> boolean completedIdentity(CompletableFuture<T> future,T exact){
        if(future==null||exact==null||!future.isDone())return false;
        try{return future.getNow(null)==exact;}catch(RuntimeException canceledOrExceptional){return false;}
    }
    Completion takeAttachForUi(AttachOutcome exact){
        EditableScene3DExecution.Reply result=attachReply;
        if(Thread.currentThread()!=ui||!completedIdentity(attachFuture,exact)||boundOwner!=null||exact.state!=AttachState.ATTACHED||exact.owner==null||revoked.get()||!generationReserved||
                !loop.currentOwner(exact.owner)||result==null||result.command!=attach||!result.known||result.status!=0||result.readbackOnly||result.completion==null)return null;
        Completion accepted=route.takeCompletion(result.completion);
        if(!loop.currentOwner(exact.owner)||revoked.get()){revokeLease(lease);return null;}
        if(accepted!=null)boundOwner=exact.owner;return accepted;
    }
    @Override public boolean releaseWhileCurrent(){
        if(!loop.onOwnerThread()||!generationReserved)return false;revokeOwner();
        if(route.blockedByUnknown())execution.recover(scope);
        if(clearGeneration())return true;
        EditableScene3DInfo a=route.state();
        if(route.blockedByUnknown()||a==null||a.generation()!=scope.generation||a.fault()==2)return false;
        if(a.route()){
            Command c=route.retire(scope);if(c==null)return false;
            execution.execute(c);a=route.state();
            if(route.blockedByUnknown()||a==null||a.route()||a.fault()==2)return false;
        }
        Command c=route.release(scope);if(c==null)return false;
        execution.execute(c);return clearGeneration();
    }
    @Override public boolean afterKnownContextDestroyed(){
        if(!loop.onOwnerThread()||!generationReserved)return false;revokeOwner();
        // This callback is invoked ONLY after backend actual context
        // destruction; the whole EGL surface teardown can still be uncertain.
        if(route.blockedByUnknown())execution.recover(scope);
        if(!route.afterActualContextDestroyed(scope))return false;
        if(clearGeneration())return true;
        if(route.blockedByUnknown())return false;
        Command c=route.contextLost(scope);if(c==null)return false;
        execution.execute(c);return clearGeneration();
    }
    @Override public synchronized boolean afterCleanEglTeardown(){
        if(!loop.onOwnerThread()||scopeClean||!clearGeneration())return false;
        if(!route.afterActualTeardown(scope)||route.scopeCurrent(scope))return false;
        scopeClean=true;return true;
    }
    /** Main exact revoked lease proof only: no attachment ever reserved,
     * both EGL/native cleanup verified, not a timeout or another lease. */
    synchronized boolean finishCleanNoNative(Retirement exact){
        if(Thread.currentThread()!=ui||scopeClean||generationReserved||exact==null||exact!=loop.drainProof(lease)||
                exact.mode!=RetireMode.NO_NATIVE||!exact.clean()||route.blockedByUnknown())return false;
        revokeLease(lease);route.cancelQueuedMain(attach);
        if(!route.finishUnusedSurface(scope))return false;scopeClean=true;return true;
    }
    CompletableFuture<CommandResult<EditableScene3DExecution.Reply>> submit(Command c){
        if(Thread.currentThread()!=ui||c==null||c.surface!=scope||c.teardown||c.kind==Kind.ATTACH||revoked.get()||boundOwner==null||pendingFuture!=null||!loop.currentOwner(boundOwner))return null;
        pendingCommand=c;pendingFuture=loop.command(boundOwner,command(c));return pendingFuture;
    }
    /** A main proposal that was never submitted (outer owner no longer
     * current, scheduler refused, etc.) can cancel only that exact queued
     * route command. It never claims an already started native operation
     * was canceled. */
    boolean cancelUnsubmitted(Command exact){
        return Thread.currentThread()==ui&&exact!=null&&exact.surface==scope&&pendingCommand!=exact&&route.cancelQueuedMain(exact);
    }
    // Owner closure is produced only by submit; no public dispatch bypass.
    private OwnerCommand<EditableScene3DExecution.Reply> command(Command c){
        if(c==null||c.surface!=scope||c.teardown||c.kind==Kind.ATTACH)throw new IllegalArgumentException("exact editable GL command");
        return ()->{
            if(!loop.onOwnerThread())return CommandReply.keep(new EditableScene3DExecution.Reply(c,null,false,false,false,0));
            if(!generationReserved||revoked.get()){route.cancelQueuedOwner(scope,c);return CommandReply.keep(new EditableScene3DExecution.Reply(c,null,false,false,false,0));}
            EditableScene3DExecution.Reply result=execution.execute(c);EditableScene3DInfo a=route.state();
            if(route.blockedByUnknown()||a==null||a.generation()!=scope.generation||a.fault()==2){revokeOwner();return CommandReply.retire(result,true);}
            if(revoked.get())return CommandReply.retire(result,false);
            // A wrong default config or draw/read pair is not a new valid
            // renderer path; retire this exact surface, never fallback.
            if(result.known&&(c.kind==Kind.ACQUIRE||c.kind==Kind.PRESENT||c.kind==Kind.EDIT)&&
                    (result.status==-16||result.status==-17)){revokeOwner();return CommandReply.retire(result,false);}
            return CommandReply.keep(result);
        };
    }
    private boolean exactOuter(Command c,CommandResult<EditableScene3DExecution.Reply> result){
        return c!=null&&c==pendingCommand&&completedIdentity(pendingFuture,result);
    }
    private void clearDelivery(){pendingCommand=null;pendingFuture=null;}
    void discardResult(Command c,CommandResult<EditableScene3DExecution.Reply> result){
        if(Thread.currentThread()!=ui||!exactOuter(c,result))return;
        clearDelivery();route.cancelQueuedMain(c);
        if(result.state!=CommandState.REFUSED_BEFORE_EXECUTION)revokeLease(lease);
    }
    Completion takeForUi(EglOwnerLoop<S> exactLoop,OwnerToken token,Command c,CommandResult<EditableScene3DExecution.Reply> result){
        if(Thread.currentThread()!=ui||exactLoop!=loop||token==null||token!=boundOwner||!exactOuter(c,result))return null;
        if(result.state!=CommandState.RESULT){discardResult(c,result);return null;}
        clearDelivery();
        if(c.surface!=scope||
                revoked.get()||!loop.currentOwner(token)||result.value==null||result.value.command!=c||!result.value.dispatched||
                !result.value.known||result.value.readbackOnly||result.value.completion==null)return null;
        Completion accepted=route.takeCompletion(result.value.completion);
        if(!loop.currentOwner(token)||revoked.get()){revokeLease(lease);return null;}
        if(accepted==null)return null;
        if(c.kind==Kind.DRAW&&accepted.nativeStatus==0&&!route.freshDrawForUi())return null;
        if(c.kind==Kind.PRESENT&&accepted.nativeStatus==0&&accepted.state!=null&&accepted.state.editMetadataEligible()&&!route.canEdit())return null;
        return accepted;
    }
}
