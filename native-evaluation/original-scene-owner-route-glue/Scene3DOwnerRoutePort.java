package io.opencore.voxelpreview;

import java.util.concurrent.atomic.AtomicBoolean;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;

/** Thin isolated glue. No EGL creation/query/swap, no native calls, no second
 * CPU/GL owner. Trusted main bridge revokes exact port before its barrier;
 * existing EglOwnerLoop invokes lifecycle and command closures on EGL owner.
 */
final class Scene3DOwnerRoutePort<S> implements AttachPort, NativeAttachment {
    private final Scene3DRoute route;
    private final EglOwnerLoop<S> loop;private final SurfaceLease<S> lease;private final Thread ui;
    private final SurfaceScope surface;
    private final AttachTicket ticket;
    private final AtomicBoolean attachStarted=new AtomicBoolean(),revoked=new AtomicBoolean();
    private volatile Context context;
    private boolean scopeCleared; // synchronized one-time exact actual proof
    Scene3DOwnerRoutePort(Scene3DRoute route,EglOwnerLoop<S> loop,SurfaceLease<S> lease,SurfaceScope surface,AttachTicket ticket){
        if(route==null||loop==null||lease==null||!loop.attachable(lease)||surface==null||ticket==null||ticket.surface!=surface||
                lease.size.width!=surface.width||lease.size.height!=surface.height)throw new IllegalArgumentException("exact surface lease/ticket");
        this.route=route;this.loop=loop;this.lease=lease;this.surface=surface;this.ticket=ticket;this.ui=Thread.currentThread();
    }
    /** Exact main lifecycle callback, BEFORE owner-loop stop/barrier. */
    boolean revoke(){
        revoked.set(true);return route.revokeSurface(surface);
    }
    /** Actual SurfaceHolder callback must supply the exact lease, never latest by dimensions. */
    boolean revokeLease(SurfaceLease<S> exact){return Thread.currentThread()==ui&&exact==lease&&revoke();}
    Context context(){return context;} // internal exact owner token, not current EGL proof
    @Override public NativeAttach attach(Size selected){
        if(!loop.onOwnerThread()||selected==null||selected.width!=surface.width||selected.height!=surface.height||!attachStarted.compareAndSet(false,true))return NativeAttach.unknown();
        if(revoked.get()){route.cancelQueued(ticket);return route.blocked()?NativeAttach.unknown():NativeAttach.refused();}
        Context c=route.attachGl(ticket);
        if(c==null)return route.blocked()?NativeAttach.unknown():NativeAttach.refused();
        context=c; // preserve actual native generation even for unusable or stale result
        if(route.blocked())route.reconcileAttach();
        Scene3DPresentInfo s=route.authoritative();
        if(revoked.get()||route.blocked()||s==null||s.generation()!=c.generation()||s.fault()!=0)return NativeAttach.reservedUnusable(this);
        return NativeAttach.ready(this);
    }
    private void recoverReadOnly(){
        // Each exact reconciliation is read-only. Never invoke another Open,
        // Attach, Present or Release to guess missing result.
        if(route.blocked())route.reconcileAttach();
        if(route.blocked())route.reconcileMissing();
        if(route.blocked())route.reconcileDefaultRetire();
        if(route.blocked())route.reconcileRetirement();
    }
    private boolean generationCleared(Context c){
        Scene3DPresentInfo s=route.authoritative();
        return c!=null&&!route.blocked()&&route.ownerContext()==null&&s!=null&&s.generation()==0&&s.lastGeneration()==c.generation()&&!s.routePresent();
    }
    @Override public boolean releaseWhileCurrent(){
        if(!loop.onOwnerThread())return false;revoke();Context c=context;if(c==null)return false;
        recoverReadOnly();
        if(generationCleared(c))return true;
        Scene3DPresentInfo s=route.authoritative();
        if(route.blocked()||route.ownerContext()!=c||s==null||s.fault()==2)return false;
        if(s.routePresent()){
            int result=route.retireDefaultGl(c);
            if(result!=0)recoverReadOnly();
            s=route.authoritative();
            if(route.blocked()||s==null||s.routePresent())return false;
        }
        int result=route.releaseGl(c);if(result!=0)recoverReadOnly();
        return generationCleared(c);
    }
    @Override public boolean afterKnownContextDestroyed(){
        // The independently reviewed owner loop calls ONLY after actual EGL
        // backend context destruction proof. Timeout/command refusal is not proof.
        if(!loop.onOwnerThread())return false;revoke();Context c=context;if(c==null)return false;
        recoverReadOnly();
        if(generationCleared(c))return true;
        if(route.blocked()||route.ownerContext()!=c)return false;
        int result=route.contextActuallyLost(c);
        if(result!=0)recoverReadOnly();
        return generationCleared(c);
    }
    @Override public synchronized boolean afterCleanEglTeardown(){
        // Separate full EGL teardown proof (both actual context and surface
        // resources cleared), after native generation clear. Owner thread.
        if(!loop.onOwnerThread()||scopeCleared||!generationCleared(context))return false;
        if(!route.surfaceActuallyDestroyed(surface))return false;
        return scopeCleared=true;
    }
    /** Actual main/owner result proves no native generation ever attached;
     * only NO_NATIVE + verified clean EGL, never TIMEOUT/UNVERIFIED. */
    synchronized boolean finishCleanNoNative(Retirement result){
        if(Thread.currentThread()!=ui||scopeCleared||result==null||result!=loop.drainProof(lease)||result.mode!=RetireMode.NO_NATIVE||!result.clean()||context!=null||route.ownerContext()!=null||route.blocked())return false;
        revoke();route.cancelQueued(ticket);
        if(!route.surfaceActuallyDestroyed(surface))return false;
        return scopeCleared=true;
    }
    /** Exact previously prepared command. This closure calls route once and
     * never draws/swallows/tries another native path or changes engine state.
     */
    static final class Reply {
        final Command command;final Completion completion;
        private Reply(Command command,Completion completion){this.command=command;this.completion=completion;}
    }
    OwnerCommand<Reply> command(Command command){
        if(command==null)throw new IllegalArgumentException("command");
        return ()->{
            Context c=context;
            if(!loop.onOwnerThread())return CommandReply.keep(new Reply(command,null));
            if(c==null||command.context!=c||revoked.get()){route.cancelQueued(command);return CommandReply.keep(new Reply(command,null));}
            Completion result=route.executeGl(command);
            if(route.blocked())recoverReadOnly(); // result missing, no fresh completion created
            Scene3DPresentInfo s=route.authoritative();
            if(route.blocked()||s==null||s.fault()==2){revoked.set(true);return CommandReply.retire(new Reply(command,result),true);}
            if(revoked.get())return CommandReply.retire(new Reply(command,null),false);
            if(result!=null&&(command.action.kind==Kind.DEFAULT_ACQUIRE||command.action.kind==Kind.PRESENT_DEFAULT||command.action.kind==Kind.DEFAULT_RETIRE)&&
                    (result.status==-1||result.status==-16||result.status==-17||result.status==-13)){
                // The route has revoked this actual surface/config scope.
                // Negative result is never a successful receipt; retire only.
                revoked.set(true);return CommandReply.retire(new Reply(command,result),result.status==-13);
            }
            return CommandReply.keep(new Reply(command,result));
        };
    }
    /** Main callback for non-executed or stale owner results; exact queued
     * token cancellation, never auto retry. STALE after actual result must
     * invalidate this scope even if an earlier lifecycle callback was skipped.
     */
    void discardResult(Command command,CommandResult<Reply> result){
        if(Thread.currentThread()!=ui)return;
        if(result==null||result.state!=CommandState.RESULT){route.cancelQueued(command);
            if(result==null||result.state!=CommandState.REFUSED_BEFORE_EXECUTION)revoke();}
    }
    /** Main-thread publication only after owner scheduler's exact final check
     * and the route's own one-use foreground receipt. A null result is no
     * UI success; accepted Present additionally requires fresh exact source.
     */
    Completion takeForUi(EglOwnerLoop<S> exactLoop,OwnerToken owner,Command command,CommandResult<Reply> result){
        if(Thread.currentThread()!=ui||exactLoop!=loop||owner==null||command==null||result==null||result.state!=CommandState.RESULT||result.value==null||result.value.command!=command||result.value.completion==null||
                revoked.get()||!loop.currentOwner(owner)||command.context!=context)return null;
        Completion accepted=route.takeCompletion(result.value.completion);
        if(accepted==null||!loop.currentOwner(owner)||revoked.get())return null;
        if(command.action.kind==Kind.PRESENT_DEFAULT&&accepted.status==0&&!route.hasFreshAcceptedSwap())return null;
        return accepted;
    }
}
