package io.opencore.voxelpreview;

import android.content.Context;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;
import static io.opencore.voxelpreview.EditableScene3DPreview.*;

/** Fixed thin adapter to the reviewed existing 26 JNI methods. No native
 * declaration, second library, GL owner, context creation/swap shortcut,
 * raw path/FD input or automatic fallback. The trusted application Context
 * is provided once by a future launcher (host tests use existing stub).
 */
final class EditableScene3DJniCalls implements EditableScene3DExecution.NativeCalls {
    private final Context context;
    EditableScene3DJniCalls(Context trustedAppContext){if(trustedAppContext==null)throw new IllegalArgumentException("app context");context=trustedAppContext;}
    @Override public long invoke(Command c){
        if(c==null)throw new IllegalArgumentException("exact dispatch");
        EditableScene3DInfo b=c.before;long s=c.lease(),g=c.generation(),r=b==null?0:b.scene(),d=b==null?0:b.live(),o=b==null?0:b.operation(),sel=b==null?0:b.selection();
        switch(c.kind){
            case OPEN:{Open x=c.open;return nativeEditable3DOpen(context,x.create,x.seed,x.x,x.y,x.z,x.fx,x.fy,x.fz,x.profile);}
            case ATTACH:return nativeEditable3DRendererCreate(s,g,c.surface.width,c.surface.height);
            case ACQUIRE:return nativeEditable3DDefaultAcquire(s,g,c.surface.width,c.surface.height);
            case CONTROL:return nativeEditable3DControl(s,g,r,d,o,c.x,c.f0,c.f1,c.f2,c.f3,c.f4);
            case SELECT:return nativeEditable3DSelect(s,g,r,d,o,sel,c.x);
            case BEGIN_SHIFT:return nativeEditable3DBeginShift(s,g,r,d,o,c.x,c.y,c.z);
            case BEGIN_TELEPORT:return nativeEditable3DBeginTeleport(s,g,r,d,o,c.x,c.y,c.z,c.f0,c.f1,c.f2);
            case STAGE:return nativeEditable3DStage(s,g,b.ticket(),b.staged());
            case COMMIT:return nativeEditable3DCommit(s,g,b.ticket(),b.staged());
            case CANCEL:return nativeEditable3DCancel(s,g,b.ticket());
            case TELEPORT_CURRENT:return nativeEditable3DTeleportCurrent(s,g,r,d,o,c.f0,c.f1,c.f2);
            case DRAW:return nativeEditable3DDraw(s,g,r,d,o,sel);
            case PRESENT:return nativeEditable3DPresentDefault(s,g,r,d,o,sel,b.front(),b.routeId(),b.completedSwaps());
            case EDIT:return nativeEditable3DEdit(s,g,r,d,o,sel,b.material(),b.front(),b.routeId(),b.swap(),b.attempts(),c.x);
            case SAVE:return nativeEditable3DSave(s,g,r,d,o,c.exactPriorDigest());
            case RECONCILE:return nativeEditable3DReconcile(s,g,r,d,o);
            case RESET:return nativeEditable3DReset(s,g);
            case RETIRE:return nativeEditable3DDefaultRetire(s,g,b.routeId());
            case RELEASE:return nativeEditable3DRelease(s,g);
            case CONTEXT_LOST:return nativeEditable3DContextLost(s,g);
            case CLOSE:return nativeEditable3DClose(s,r,d,o);
            case PREPARE_DISCARD:return nativeEditable3DPrepareDiscard(s,r,d,o);
            case CONFIRM_DISCARD:return nativeEditable3DConfirmDiscard(s,b.discardToken(),c.confirmed);
            case PREPARE_RECOVERY:return nativeEditable3DPrepareCloseRecovery(s,r,d,o,b.closeRejection());
            case CONFIRM_RECOVERY:return nativeEditable3DConfirmCloseRecovery(s,b.recoveryToken(),c.confirmed);
            default:throw new IllegalArgumentException("unsupported command");
        }
    }
    @Override public long[] info(long exactLease){return nativeEditable3DInfo(exactLease);}
}
