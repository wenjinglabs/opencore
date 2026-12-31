package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.EditableScene3DRoute.*;

/** Shared exact one-call dispatcher for dedicated EGL/retired CPU owner.
 * NativeCalls is a trusted fixed implementation, never a user input. No
 * JNI declarations, GL work, automatic retry or automatic save/open here.
 */
final class EditableScene3DExecution {
    interface NativeCalls {
        long invoke(Command exact); // exactly one native command
        long[] info(long exactLease); // independent read-only Info224
    }
    static final class Reply {
        final Command command;
        final Completion completion;
        final boolean dispatched,known,readbackOnly;
        final long status;
        Reply(Command command,Completion completion,boolean dispatched,boolean known,boolean readbackOnly,long status){
            this.command=command;this.completion=completion;this.dispatched=dispatched;this.known=known;this.readbackOnly=readbackOnly;this.status=status;
        }
    }
    private final EditableScene3DRoute route;private final NativeCalls calls;
    EditableScene3DExecution(EditableScene3DRoute route,NativeCalls calls){if(route==null||calls==null)throw new IllegalArgumentException();this.route=route;this.calls=calls;}
    boolean belongsTo(EditableScene3DRoute exact){return route==exact;}
    /** Owner-thread only after exact route dispatch token authorization. */
    Reply execute(Command c){
        Dispatch d=route.authorize(c);if(d==null)return new Reply(c,null,false,false,false,0);
        long status;
        try{status=calls.invoke(c);}catch(Throwable failure){route.missingStatus(d);return new Reply(c,null,true,false,false,0);}
        long lease=c.kind==Kind.OPEN&&status>0?status:c.lease();
        long[] raw=null;if(lease>0)try{raw=calls.info(lease);}catch(Throwable failure){/* known native status, missing observation */}
        Completion completion=route.settle(d,status,raw);
        boolean healed=route.blockedByUnknown()&&recover(c.surface);
        return new Reply(c,completion,true,true,healed,status);
    }
    /** One exact serialized read-only reconciliation of a known result, never
     * invokes another command or restores original delivery authority. */
    boolean recover(Surface exact){
        Dispatch d=route.knownReadback(exact);if(d==null)return false;
        long lease=route.knownReadbackLease(d);if(lease<=0)return false;
        long[] raw;try{raw=calls.info(lease);}catch(Throwable failed){return false;}
        return route.readback(d,raw);
    }
}
