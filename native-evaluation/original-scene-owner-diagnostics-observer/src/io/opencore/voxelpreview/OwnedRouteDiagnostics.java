// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;

/** Explicitly armed local measurement observer for existing exact owner
 * commands. No native calls, no queue, no independent drawing, no extra
 * Info samples and NEVER consume a Route Completion: existing UI does.
 */
final class OwnedRouteDiagnostics<S> {
    private enum State {ARMED, MEASURING, SEALED, INVALID, TAKEN}
    private final Scene3DRoute route;private final EglOwnerLoop<S> loop;
    private final Scene3DOwnerRoutePort<S> port;private final Context context;
    private final OwnerToken owner;private final Thread ui;private final Object visit;
    private final OwnedEglPerfWindow.Scope scope=new OwnedEglPerfWindow.Scope();
    private final OwnedEglPerfWindow.Config config;private final OwnedEglPerfWindow.Clock clock;
    private Scene3DPresentInfo baseline;private OwnedEglPerfWindow window;
    private State state=State.ARMED;private String report;
    private Scene3DOwnerRoutePort.Reply sealedReply;
    private CommandResult<Scene3DOwnerRoutePort.Reply> sealedResult;
    OwnedRouteDiagnostics(Scene3DRoute r,EglOwnerLoop<S> l,Scene3DOwnerRoutePort<S> p,Context c,OwnerToken o,Thread ui,Object visit,
           Scene3DPresentInfo baseline,OwnedEglPerfWindow.Config config,OwnedEglPerfWindow.Clock clock){
        if(config==null||clock==null||baseline==null)throw new IllegalArgumentException("explicit diagnostics input");
        route=r;loop=l;port=p;context=c;owner=o;this.ui=ui;this.visit=visit;this.baseline=baseline;this.config=config;this.clock=clock;
    }
    synchronized boolean matchesVisit(Object v){return v==visit;}
    synchronized boolean measuring(){return state==State.ARMED||state==State.MEASURING;}
    synchronized boolean sealed(){return state==State.SEALED;}
    synchronized boolean rejected(){return state==State.INVALID;}
    private boolean ownerCurrent(){
        return scope.live()&&loop.onOwnerThread()&&loop.currentOwner(owner)&&port.diagnosticsCurrent()&&
                route.ownerContext()==context&&!route.blocked();
    }
    // No sample exists before owner dispatch in certain refusal paths.
    // Produce the exact same invalid-only public schema, with a fixed enum
    // reason, without invoking the clock from any non-owner thread.
    private String invalidJson(OwnedEglPerfWindow.Reason reason){
        return "{\"schema_version\":1,\"kind\":\"owned_egl_operation_window\",\"status\":\"invalid\",\"requested_accepted_swaps\":"+
                config.targetAccepted+",\"operation_limit\":"+config.maxOperations+",\"window_limit_ns\":"+config.maxWindowNs+
                ",\"reason\":\""+reason.name().toLowerCase(java.util.Locale.ROOT)+"\"}";
    }
    private void clearPrivate(){window=null;baseline=null;sealedReply=null;sealedResult=null;}
    private void invalidate(OwnedEglPerfWindow.Reason why){
        if(!measuring())return;
        scope.revoke();report=invalidJson(why);state=State.INVALID;clearPrivate();
    }
    void revoke(){
        // Invalidate before waiting for any bounded observer bookkeeping
        // lock; a concurrent actual owner must see a revoked scope even
        // while UI is waiting to clear the local report reference.
        scope.revoke();
        synchronized(this){
            // Suppress unconsumed historical metrics on surface/visit
            // change. Once UI took immutable result, no late rewrite.
            if(state==State.SEALED){report=invalidJson(OwnedEglPerfWindow.Reason.SCOPE_REVOKED);state=State.INVALID;clearPrivate();}
            else if(measuring())invalidate(OwnedEglPerfWindow.Reason.SCOPE_REVOKED);
        }
    }
    boolean revokeVisit(Object v){if(v!=visit)return false;revoke();return true;}
    private static OwnedEglPerfWindow.Kind kind(Kind k){
        switch(k){case STEP:return OwnedEglPerfWindow.Kind.STEP;case LOOK:return OwnedEglPerfWindow.Kind.LOOK;
            case JUMP:return OwnedEglPerfWindow.Kind.JUMP;case DRAW:return OwnedEglPerfWindow.Kind.DRAW;
            case PRESENT_DEFAULT:return OwnedEglPerfWindow.Kind.PRESENT_DEFAULT;default:return null;}
    }
    private void collectInvalid(){
        if(window==null||!window.rejected())return;
        String x=window.seal(null);if(x==null)x=invalidJson(OwnedEglPerfWindow.Reason.RECEIPT);
        report=x;state=State.INVALID;scope.revoke();clearPrivate();
    }
    private synchronized OwnedEglPerfWindow.Op before(Command c){
        if(!measuring())return null;
        if(!ownerCurrent()||c.context!=context){invalidate(OwnedEglPerfWindow.Reason.SCOPE_REVOKED);return null;}
        OwnedEglPerfWindow.Kind k=kind(c.action.kind);
        if(k==null){invalidate(OwnedEglPerfWindow.Reason.OPERATION_KIND);return null;}
        if(window==null){
            if(!route.hasFreshAcceptedSwap()||baseline!=c.before||baseline!=route.authoritative()){
                invalidate(OwnedEglPerfWindow.Reason.STALE_CHAIN);return null;}
            window=OwnedEglPerfWindow.start(config,scope,clock,baseline);baseline=null;state=State.MEASURING;
        }
        OwnedEglPerfWindow.Op op=window.begin(k,c.before);
        if(op==null){collectInvalid();if(measuring())invalidate(OwnedEglPerfWindow.Reason.RECEIPT);}
        return op;
    }
    private synchronized OwnedEglPerfWindow.Outcome raw(Command c,OwnedEglPerfWindow.Op op,CommandReply<Scene3DOwnerRoutePort.Reply> result){
        if(!measuring()||window==null)return null;
        if(op==null||result==null||result.value==null||result.value.command!=c){invalidate(OwnedEglPerfWindow.Reason.RECEIPT);return null;}
        Completion q=result.value.completion;
        boolean fresh=q!=null&&q.snapshot==route.authoritative()&&ownerCurrent();
        if(fresh&&q.status==0){
            if(c.action.kind==Kind.DRAW)fresh=route.hasFreshOffscreen();
            else if(c.action.kind==Kind.PRESENT_DEFAULT)fresh=route.hasFreshAcceptedSwap();
        }
        OwnedEglPerfWindow.Outcome o=window.stop(op,q==null?Long.MIN_VALUE:q.status,q==null?null:q.snapshot,fresh);
        if(o==null){collectInvalid();if(measuring())invalidate(OwnedEglPerfWindow.Reason.RECEIPT);}
        return o;
    }
    private synchronized void finalResult(Command c,OwnedEglPerfWindow.Outcome o,CommandReply<Scene3DOwnerRoutePort.Reply> raw,
                                          CommandResult<Scene3DOwnerRoutePort.Reply> result,boolean exactCurrent){
        if(!measuring())return;
        if(window==null||o==null){invalidate(OwnedEglPerfWindow.Reason.OWNER_DELIVERY);return;}
        boolean actual=exactCurrent&&ownerCurrent()&&result!=null&&result.state==CommandState.RESULT&&
            raw!=null&&raw.after==AfterCommand.KEEP&&result.value==raw.value&&result.value!=null&&
            result.value.command==c&&result.value.completion!=null&&result.value.completion.snapshot==route.authoritative();
        if(actual&&c.action.kind==Kind.PRESENT_DEFAULT)actual=route.hasFreshAcceptedSwap();
        if(actual&&c.action.kind==Kind.DRAW)actual=route.hasFreshOffscreen();
        if(!window.confirm(o,actual)){collectInvalid();if(measuring())invalidate(OwnedEglPerfWindow.Reason.OWNER_DELIVERY);return;}
        if(window.done()){
            // This is the actual owner scheduler post-EGL-check seam,
            // before Future completion or next queued command. Never
            // consume route.takeCompletion here.
            if(!ownerCurrent()||!route.hasFreshAcceptedSwap()){invalidate(OwnedEglPerfWindow.Reason.SCOPE_REVOKED);return;}
            String sealed=window.seal(result.value.completion.snapshot);
            if(sealed==null||window.rejected()){report=sealed==null?invalidJson(OwnedEglPerfWindow.Reason.RECEIPT):sealed;state=State.INVALID;scope.revoke();clearPrivate();return;}
            report=sealed;sealedReply=result.value;sealedResult=result;state=State.SEALED;window=null;baseline=null;
        }
    }
    OwnerCommand<Scene3DOwnerRoutePort.Reply> observe(Command c,OwnerCommand<Scene3DOwnerRoutePort.Reply> delegate){
        // One wrapper per existing command, no queue task or extra call.
        return new OwnerCommand<Scene3DOwnerRoutePort.Reply>(){
            private OwnedEglPerfWindow.Op op;private OwnedEglPerfWindow.Outcome outcome;
            private CommandReply<Scene3DOwnerRoutePort.Reply> rawReply;
            public boolean observesOwnerResult(){return true;}
            public void beforeMeasuredOwnerExecute(){op=before(c);}
            public CommandReply<Scene3DOwnerRoutePort.Reply> execute(){return delegate.execute();}
            public void afterMeasuredOwnerExecute(CommandReply<Scene3DOwnerRoutePort.Reply> raw){rawReply=raw;outcome=OwnedRouteDiagnostics.this.raw(c,op,raw);op=null;}
            public void afterMeasuredOwnerResult(CommandResult<Scene3DOwnerRoutePort.Reply> result,boolean current){
                try{finalResult(c,outcome,rawReply,result,current);}finally{op=null;outcome=null;rawReply=null;}
            }
            public void measuredRefusedBeforeExecution(){
                synchronized(OwnedRouteDiagnostics.this){invalidate(OwnedEglPerfWindow.Reason.OWNER_DELIVERY);}
                op=null;outcome=null;rawReply=null;
            }
        };
    }
    /** Caller has ALREADY consumed the route's exact one-use completion via
     * existing port.takeForUi. UI publication additionally requires exact
     * current visit, owner, command/result/completion and current frontier.
     * It cannot copy any newer/historical receipt. After a successful take
     * immutable historical JSON can be offered to user for manual copying
     * under current UI visit; never automatic upload. */
    synchronized String takeForUi(Object currentVisit,boolean visitStillCurrent,OwnerToken exactOwner,Command command,
            CommandResult<Scene3DOwnerRoutePort.Reply> result,Completion alreadyTaken){
        if(Thread.currentThread()!=ui||!visitStillCurrent||currentVisit!=visit||state!=State.SEALED||
                exactOwner!=owner||!scope.live()||!loop.currentOwner(owner)||!port.diagnosticsCurrent()||route.ownerContext()!=context||
                result!=sealedResult||sealedReply==null||command!=sealedReply.command||alreadyTaken!=sealedReply.completion||
                alreadyTaken==null||!port.diagnosticsUiConsumed(command,result,alreadyTaken)||alreadyTaken.snapshot!=route.authoritative()||!route.hasFreshAcceptedSwap())return null;
        // The route's own token must ALREADY be consumed. No extra
        // takeCompletion call even to query this; caller supplies its
        // returned exact Completion, after actual port.takeForUi.
        String out=report;state=State.TAKEN;report=null;clearPrivate();return out;
    }
    /** Invalid-only local notice. Separate exact current UI visit check,
     * no metrics even for an accepted-but-stale native operation. */
    synchronized String takeInvalidForUi(Object currentVisit,boolean visitStillCurrent){
        if(Thread.currentThread()!=ui||!visitStillCurrent||currentVisit!=visit||state!=State.INVALID)return null;
        String out=report;state=State.TAKEN;report=null;clearPrivate();return out;
    }
}
