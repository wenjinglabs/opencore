package io.opencore.voxelpreview;

import android.content.Context;
import static io.opencore.voxelpreview.FiniteScene3DRoute.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;

/** Fixed thin adapter to the reviewed existing 26 JNI methods. No native
 * declaration, second library, GL owner, context creation/swap shortcut,
 * raw path/FD input or automatic fallback. The trusted application Context
 * is provided once by a future launcher (host tests use existing stub).
 */
final class FiniteScene3DJniCalls implements FiniteScene3DExecution.NativeCalls {
    private final Context context;
    FiniteScene3DJniCalls(Context trustedAppContext){if(trustedAppContext==null)throw new IllegalArgumentException("app context");context=trustedAppContext;}
    @Override public long invoke(Command c){
        if(c==null)throw new IllegalArgumentException("exact dispatch");
        FiniteScene3DInfo b=c.before;long s=c.lease(),g=c.generation(),r=b==null?0:b.scene(),d=b==null?0:b.live(),o=b==null?0:b.operation(),sel=b==null?0:b.selection();
        switch(c.kind){
            case OPEN:{Open x=c.open;return nativeFinite3DOpen(context,x.create,x.seed,x.x,x.y,x.z,x.fx,x.fy,x.fz,x.profile);}
            case ATTACH:return nativeFinite3DRendererCreate(s,g,c.surface.width,c.surface.height);
            case ACQUIRE:return nativeFinite3DDefaultAcquire(s,g,c.surface.width,c.surface.height);
            case CONTROL:return nativeFinite3DControl(s,g,r,d,o,c.x,c.f0,c.f1,c.f2,c.f3,c.f4);
            case CRAFT:return nativeFinite3DCraft(s,g,r,d,o,sel,1,b.front(),b.routeId(),b.swap(),b.attempts());
            case BEGIN_SHIFT:return nativeFinite3DBeginShift(s,g,r,d,o,c.x,c.y,c.z);
            case BEGIN_TELEPORT:return nativeFinite3DBeginTeleport(s,g,r,d,o,c.x,c.y,c.z,c.f0,c.f1,c.f2);
            case STAGE:return nativeFinite3DStage(s,g,b.ticket(),b.staged());
            case COMMIT:return nativeFinite3DCommit(s,g,b.ticket(),b.staged());
            case CANCEL:return nativeFinite3DCancel(s,g,b.ticket());
            case TELEPORT_CURRENT:return nativeFinite3DTeleportCurrent(s,g,r,d,o,c.f0,c.f1,c.f2);
            case DRAW:return nativeFinite3DDraw(s,g,r,d,o,sel);
            case PRESENT:return nativeFinite3DPresentDefault(s,g,r,d,o,sel,b.front(),b.routeId(),b.completedSwaps());
            case EDIT:return nativeFinite3DEdit(s,g,r,d,o,sel,b.material(),b.front(),b.routeId(),b.swap(),b.attempts(),c.x);
            case SAVE:return nativeFinite3DSave(s,g,r,d,o,c.exactPriorDigest());
            case RECONCILE:return nativeFinite3DReconcile(s,g,r,d,o);
            case RESET:return nativeFinite3DReset(s,g);
            case RETIRE:return nativeFinite3DDefaultRetire(s,g,b.routeId());
            case RELEASE:return nativeFinite3DRelease(s,g);
            case CONTEXT_LOST:return nativeFinite3DContextLost(s,g);
            case CLOSE:return nativeFinite3DClose(s,r,d,o);
            case PREPARE_DISCARD:return nativeFinite3DPrepareDiscard(s,r,d,o);
            case CONFIRM_DISCARD:return nativeFinite3DConfirmDiscard(s,b.discardToken(),c.confirmed);
            case PREPARE_RECOVERY:return nativeFinite3DPrepareCloseRecovery(s,r,d,o,b.closeRejection());
            case CONFIRM_RECOVERY:return nativeFinite3DConfirmCloseRecovery(s,b.recoveryToken(),c.confirmed);
            default:throw new IllegalArgumentException("unsupported command");
        }
    }
    @Override public long[] info(long exactLease){return nativeFinite3DInfo(exactLease);}
}
