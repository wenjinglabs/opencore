package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.EditableStreamingContract.*;

/** Separate fixed original signed-world entry; never uses legacy/typed/finite slot numbers. */
final class EditableStoreGate {
    enum Command { PROBE,CREATE,OPEN }
    static final class Request {
        final Command command;final Probe expected;final Identity createIdentity;private final Object visit,probeEpoch;private boolean dispatched;
        private Request(Command command,Probe expected,Object visit,Object probeEpoch,Identity createIdentity){this.command=command;this.expected=expected;this.visit=visit;this.probeEpoch=probeEpoch;this.createIdentity=createIdentity;}
    }
    static final class OwnerCheck {private final EditableStoreGate gate;private OwnerCheck(EditableStoreGate gate){this.gate=gate;}}
    static final class OpenResult {
        final Cpu lease;final boolean visible;
        private OpenResult(Cpu lease,boolean visible){this.lease=lease;this.visible=visible;}
    }
    private Object visit,probeEpoch=new Object();
    private Probe checked=Probe.unknown();
    private Request pending;
    // A stale successful open still owns an actual CPU session until exact native closure; no double-open.
    private Cpu held;
    private boolean heldVerified,ownerUnknown;private OwnerCheck ownerQuery;
    synchronized void enter(){if(visit==null){visit=new Object();checked=Probe.unknown();probeEpoch=new Object();}}
    synchronized void leave(){visit=null;checked=Probe.unknown();probeEpoch=new Object();if(pending!=null&&!pending.dispatched)pending=null;}
    synchronized Probe probe(){return checked;}
    synchronized boolean idle(){return visit!=null&&pending==null&&held==null&&!ownerUnknown;}
    synchronized Request propose(Command cmd){
        if(!idle()||cmd==null||cmd==Command.CREATE||(cmd==Command.OPEN&&checked.status!=StoreStatus.READY))return null;
        return new Request(cmd,checked,visit,probeEpoch,null); // UI proposal is not permission to dispatch
    }
    synchronized Request proposeCreate(Identity exactNativeOriginalIdentity){
        return idle()&&checked.status==StoreStatus.EMPTY&&exactNativeOriginalIdentity!=null?new Request(Command.CREATE,checked,visit,probeEpoch,exactNativeOriginalIdentity):null;
    }
    synchronized boolean dispatch(Request r){
        if(r==null||r.visit!=visit||r.expected!=checked||r.probeEpoch!=probeEpoch||!idle()||r.dispatched)return false;
        r.dispatched=true;pending=r;probeEpoch=new Object();if(r.command==Command.CREATE)checked=Probe.unknown();return true;
    }
    private boolean match(Request r,Command command){return r!=null&&pending==r&&r.dispatched&&r.command==command;}
    synchronized boolean settleProbe(Request r,Probe actual){
        if(!match(r,Command.PROBE))return false;pending=null;
        if(r.visit!=visit)return false;
        checked=actual==null?Probe.unknown():actual;probeEpoch=new Object();return true;
    }
    /** Native create must be exclusive; success does NOT auto-open, stale results do not publish. */
    synchronized boolean settleCreate(Request r,Outcome status,Probe actual){
        if(!match(r,Command.CREATE))return false;pending=null;
        if(r.visit!=visit)return false;
        // Even a reported success needs exact newly validated revision1; never assume vacancy or readiness.
        checked=status==Outcome.OK&&actual!=null&&actual.status==StoreStatus.READY&&actual.primary.revision==1&&actual.primary.identity.equals(r.createIdentity)?actual:Probe.unknown();
        probeEpoch=new Object();return checked.status==StoreStatus.READY;
    }
    /** An actual positive native lease is retained even if malformed/stale; do not start another. */
    synchronized OpenResult settleOpen(Request r,Outcome status,Cpu actual,boolean confirmedNoOwner){
        if(!match(r,Command.OPEN))return null;pending=null;
        held=actual;ownerQuery=null;ownerUnknown=actual==null&&!confirmedNoOwner;heldVerified=status==Outcome.OK&&actual!=null&&!confirmedNoOwner&&r.expected.primary.equals(actual.durable)&&actual.mutation==r.expected.primary.revision&&actual.savedMutation==r.expected.primary.revision&&actual.windowRevision==1;
        boolean visible=r.visit==visit&&heldVerified;
        if(!visible)checked=Probe.unknown();probeEpoch=new Object();
        return new OpenResult(actual,visible);
    }
    /** Must be called only after native exact session teardown; never discards a held lease on a stale callback. */
    synchronized boolean nativeClosed(Cpu lease,long actualClosedSession,boolean confirmedNoActive){
        if(lease==null||held!=lease||actualClosedSession!=lease.session||!confirmedNoActive)return false;
        held=null;heldVerified=false;ownerUnknown=false;ownerQuery=null;checked=Probe.unknown();probeEpoch=new Object();return true;
    }
    synchronized boolean heldVerified(){return heldVerified;}
    synchronized boolean ownerUnknown(){return ownerUnknown;}
    /** Authorize one fresh owner query; stale delayed no-owner from earlier ambiguity cannot clear a newer one. */
    synchronized OwnerCheck beginOwnerCheck(){
        if(!ownerUnknown||pending!=null||held!=null||ownerQuery!=null)return null;
        return ownerQuery=new OwnerCheck(this);
    }
    /** No Activity launched by recovery; failed exact query can be explicitly retried. */
    synchronized OpenResult reconcileUnknownOwner(OwnerCheck ticket,Cpu actual,boolean confirmedNoOwner){
        if(ticket==null||ticket.gate!=this||ticket!=ownerQuery||!ownerUnknown||pending!=null||held!=null)return null;
        ownerQuery=null;
        if((actual!=null)==confirmedNoOwner)return null;
        ownerUnknown=false;held=actual;heldVerified=false;checked=Probe.unknown();probeEpoch=new Object();return new OpenResult(actual,false);
    }
}
