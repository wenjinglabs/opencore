// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

/** Source-only optional integration sketch over the exact additive 22 JNI
 * typed route. Consumes the route's one-use Completion once, returns it
 * to the owner caller for handling; no extra Info reads, no extra native
 * call, no duplicated renderer or unverified historical receipt sampling.
 * Scope is local observer only and must be revoked by lifecycle owner.
 */
final class OwnerRoutePerfAdapter {
    private final Scene3DRoute route;
    private final Scene3DRoute.Context context;
    private final OwnedEglPerfWindow.Scope scope;
    private final OwnedEglPerfWindow window;
    private OwnerRoutePerfAdapter(Scene3DRoute route,Scene3DRoute.Context context,
            OwnedEglPerfWindow.Config config,OwnedEglPerfWindow.Scope scope,OwnedEglPerfWindow.Clock clock){
        if(route==null||context==null)throw new IllegalArgumentException("missing route owner");
        this.route=route;this.context=context;this.scope=scope;
        Scene3DPresentInfo baseline=route.ownerContext()==context&&route.hasFreshAcceptedSwap()?
                route.authoritative():null;
        window=OwnedEglPerfWindow.start(config,scope,clock,baseline);
    }
    /** Start only after successful actual warm-up accepted swap in exact live
     * route; warm-up excluded from measurement. */
    static OwnerRoutePerfAdapter start(Scene3DRoute route,Scene3DRoute.Context context,
            OwnedEglPerfWindow.Config config,OwnedEglPerfWindow.Scope scope,OwnedEglPerfWindow.Clock clock){
        return new OwnerRoutePerfAdapter(route,context,config,scope,clock);
    }
    private static OwnedEglPerfWindow.Kind kind(Scene3DRoute.Kind kind){
        switch(kind){
            case STEP:return OwnedEglPerfWindow.Kind.STEP;
            case LOOK:return OwnedEglPerfWindow.Kind.LOOK;
            case JUMP:return OwnedEglPerfWindow.Kind.JUMP;
            case DRAW:return OwnedEglPerfWindow.Kind.DRAW;
            case PRESENT_DEFAULT:return OwnedEglPerfWindow.Kind.PRESENT_DEFAULT;
            default:return null;
        }
    }
    static final class Applied {
        final Scene3DRoute.Completion completion;
        private final OwnerRoutePerfAdapter owner;
        private OwnedEglPerfWindow.Outcome outcome;
        private final OwnedEglPerfWindow.Kind kind;
        private boolean acknowledged;
        private Applied(OwnerRoutePerfAdapter owner,Scene3DRoute.Completion c,OwnedEglPerfWindow.Outcome o,OwnedEglPerfWindow.Kind k){this.owner=owner;completion=c;outcome=o;kind=k;}
    }
    /** Executes the route's own queued command exactly once. If measurement
     * rejects/ends, this does not veto actual route authority or change
     * gameplay. The returned Completion has already been consumed from
     * route.takeCompletion and must not be taken again by a UI observer.
     */
    Applied execute(Scene3DRoute.Command cmd){
        if(cmd==null){window.ownerCommandNotVerified();return null;}
        OwnedEglPerfWindow.Kind k=kind(cmd.action.kind);
        OwnedEglPerfWindow.Op op=null;
        if(k==null)window.unsupportedOperation();
        else if(cmd.context!=context||route.ownerContext()!=context){scope.revoke();}
        else op=window.begin(k,cmd.before);
        final Scene3DRoute.Completion used;
        try{used=route.takeCompletion(route.executeGl(cmd));}
        catch(RuntimeException e){window.ownerCommandNotVerified();throw e;}
        OwnedEglPerfWindow.Outcome outcome=null;
        if(op!=null){
            boolean fresh=used!=null&&used.snapshot==route.authoritative()&&route.ownerContext()==context;
            if(fresh&&used.status==0){
                if(k==OwnedEglPerfWindow.Kind.DRAW)fresh=route.hasFreshOffscreen();
                else if(k==OwnedEglPerfWindow.Kind.PRESENT_DEFAULT)fresh=route.hasFreshAcceptedSwap();
            }
            outcome=window.stop(op,used==null?Long.MIN_VALUE:used.status,used==null?null:used.snapshot,fresh);
        }
        return new Applied(this,used,outcome,k);
    }
    /** Required on the same owner thread AFTER the actual enclosing owner
     * loop's final scope/current-owner check. A stale-after-execution,
     * withheld result, or failed postcheck must be false, even if native
     * accepted swap happened; never retry or reconstruct a timed success.
     */
    boolean confirm(Applied a,boolean finalOwnerResult){
        if(a==null||a.owner!=this||a.acknowledged){window.ownerCommandNotVerified();return false;}
        a.acknowledged=true;OwnedEglPerfWindow.Outcome outcome=a.outcome;a.outcome=null;
        return outcome!=null&&window.confirm(outcome,finalOwnerResult&&
                a.completion!=null&&a.completion.snapshot==route.authoritative()&&route.ownerContext()==context&&
                (a.kind!=OwnedEglPerfWindow.Kind.DRAW||route.hasFreshOffscreen())&&
                (a.kind!=OwnedEglPerfWindow.Kind.PRESENT_DEFAULT||route.hasFreshAcceptedSwap()));
    }
    boolean done(){return window.done();}
    boolean rejected(){return window.rejected();}
    /** Call on the exact EGL owner, after final enclosing RESULT proof
     * and before ANY next command. Current authoritative snapshot must
     * also be bitwise the final confirmed frontier, not any later fresh
     * receipt. Return immutable historical JSON for a separate UI visit
     * publication check; never rely on arbitrary future continuations.
     */
    String seal(){
        if(window.done()&&(route.ownerContext()!=context||!route.hasFreshAcceptedSwap()))scope.revoke();
        return window.seal(route.authoritative());
    }
}
