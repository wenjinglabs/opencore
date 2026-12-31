package io.opencore.voxelpreview;

import io.opencore.voxelpreview.SustainedTiming.*;

/** Process-wide user/session handoff. Main/GL lifecycle transitions synchronize; the running
 * renderer reads only token.abort (volatile) on the nonterminal hot path. */
final class SustainedRunGate {
    enum Phase { ARMED, DISPATCHED, RUNNING, STOPPING, FINALIZING, DONE, CANCELLED }
    static final class Token {
        final Object owner;
        final int seconds,slot,pacing;
        final boolean resources,packed;
        final long worldEpoch;
        volatile Phase phase=Phase.ARMED;
        volatile Reason abort;
        volatile long abortAt;
        private long startNs,scopeEpoch;
        private Scope scope;
        private Object runIdentity;
        private Result committed;
        private Token(Object owner,int seconds,boolean resources,int slot,int pacing,boolean packed,long worldEpoch){
            this.owner=owner;this.seconds=seconds;this.resources=resources;this.slot=slot;this.pacing=pacing;this.packed=packed;this.worldEpoch=worldEpoch;
        }
        boolean interrupted(){return abort!=null;}
    }
    static final class Terminal {
        final Result timing;final ResourceWindow.Summary resources;
        private Terminal(Result timing,ResourceWindow.Summary resources){this.timing=timing;this.resources=resources;}
    }
    private Token current;
    private Terminal latest;
    synchronized Token current(){return current;}
    synchronized Token owned(Object owner){return current!=null&&current.owner==owner?current:null;}
    synchronized Terminal latest(){return latest;}
    synchronized Token arm(Object owner,int seconds,boolean resources,int slot,int pacing,boolean packed,long worldEpoch){
        if(owner==null||current!=null||(seconds!=30&&seconds!=60&&seconds!=120)||!WorldSlotGate.validSlot(slot)||
            (pacing!=0&&pacing!=30&&pacing!=60)||(slot!=0&&packed)||worldEpoch<0)return null;
        current=new Token(owner,seconds,resources,slot,pacing,packed,worldEpoch);return current;
    }
    synchronized boolean dispatch(Token token){
        if(token==null||token!=current||token.phase!=Phase.ARMED)return false;
        token.phase=Phase.DISPATCHED;return true;
    }
    synchronized boolean cancelStart(Token token){
        if(token==null||token!=current||(token.phase!=Phase.ARMED&&token.phase!=Phase.DISPATCHED))return false;
        token.phase=Phase.CANCELLED;current=null;return true;
    }
    synchronized boolean activate(Token token,long start,long epoch,Scope scope,Object runIdentity){
        if(token==null||token!=current||token.phase!=Phase.DISPATCHED||scope==null||runIdentity==null||
            start<=0||epoch<0||start>Long.MAX_VALUE-token.seconds*SustainedTiming.SECOND||
            scope.callbackTargetHz!=token.pacing||
            scope.storage!=(token.slot==0?Storage.LEGACY_VXL1:token.slot==FiniteDemoContract.SLOT?Storage.FINITE_NWP1:Storage.TYPED_VXS2)||
            scope.renderer!=(token.slot==0?(token.packed?Renderer.PACKED_EXPERIMENTAL:Renderer.ORIGINAL_BASELINE):token.slot==FiniteDemoContract.SLOT?Renderer.FINITE_BASELINE:Renderer.TYPED_BASELINE))return false;
        token.startNs=start;token.scopeEpoch=epoch;token.scope=scope;token.runIdentity=runIdentity;token.phase=Phase.RUNNING;return true;
    }
    synchronized boolean requestStop(Token token){
        if(token==null||token!=current||token.phase!=Phase.RUNNING||token.abort!=null)return false;
        token.phase=Phase.STOPPING;return true;
    }
    synchronized boolean resourceAllowed(Token token){
        return token!=null&&token==current&&token.phase==Phase.RUNNING&&token.abort==null&&token.resources;
    }
    synchronized Object resourceIdentity(Token token){return resourceAllowed(token)?token.runIdentity:null;}
    /** First interruption wins; pending starts can be cancelled before any measurement exists. */
    synchronized Token interrupt(Object owner,long now,Reason reason,boolean cancelArmed){
        return interrupt(owned(owner),now,reason,cancelArmed);
    }
    synchronized Token interrupt(Token t,long now,Reason reason,boolean cancelArmed){
        if(t==null||t!=current)return null;
        if(reason!=Reason.SCOPE_CHANGED&&reason!=Reason.FOCUS_LOST&&reason!=Reason.FRAME_FAILED&&reason!=Reason.INTERRUPTED)
            throw new IllegalArgumentException("interrupt");
        if(t.phase==Phase.ARMED){if(cancelArmed)cancelStart(t);return null;}
        if(t.phase==Phase.DISPATCHED){cancelStart(t);return null;}
        if(t.phase!=Phase.RUNNING&&t.phase!=Phase.STOPPING)return null;
        if(t.abort!=null)return null;
        t.abortAt=now;t.abort=reason;t.phase=Phase.STOPPING;return t;
    }
    private static Result interruptedResult(Token t){
        long elapsed=t.abortAt<t.startNs?-1:Math.min(t.seconds*SustainedTiming.SECOND,t.abortAt-t.startNs);
        return new Result(false,t.abort==null?Reason.INTERRUPTED:t.abort,t.scope,t.runIdentity,-1,t.seconds,elapsed,
            0,0,0,-1,-1,-1,-1,-1,null,null,null);
    }
    /** Atomic terminal arbitration. If interruption beat this reservation, partial metrics are dropped. */
    synchronized Result reserveTerminal(Token t,Result result,long currentEpoch,long now){
        if(t==null||t!=current||(t.phase!=Phase.RUNNING&&t.phase!=Phase.STOPPING))return null;
        if(t.abort==null&&(result==null||result.runIdentity!=t.runIdentity||result.scope!=t.scope||result.targetSeconds!=t.seconds)){
            t.abortAt=now;t.abort=Reason.INVALID_SAMPLE;
        }
        if(t.abort==null&&currentEpoch!=t.scopeEpoch){t.abortAt=now;t.abort=Reason.SCOPE_CHANGED;}
        t.committed=t.abort==null?result:interruptedResult(t);t.phase=Phase.FINALIZING;return t.committed;
    }
    /** If old EGL/Activity is destroyed and cannot finish the GL queue, preserve only invalid evidence. */
    synchronized Result reserveAbandon(Token t,long now){
        if(t==null||t!=current)return null;
        if(t.phase==Phase.ARMED||t.phase==Phase.DISPATCHED){cancelStart(t);return null;}
        if(t.phase==Phase.FINALIZING)return null;
        if(t.phase!=Phase.RUNNING&&t.phase!=Phase.STOPPING)return null;
        if(t.abort==null){t.abortAt=now;t.abort=Reason.INTERRUPTED;}
        t.committed=interruptedResult(t);t.phase=Phase.FINALIZING;return t.committed;
    }
    synchronized boolean publish(Token t,Result committed,ResourceWindow.Summary resources){
        if(t==null||t!=current||t.phase!=Phase.FINALIZING||committed==null||t.committed!=committed)return false;
        if(!committed.valid||resources==null||resources.runIdentity!=committed.runIdentity||resources.endNs!=committed.endNs)resources=null;
        latest=new Terminal(committed,resources);t.phase=Phase.DONE;current=null;return true;
    }
}
