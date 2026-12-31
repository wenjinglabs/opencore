// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
/** Distinct FINITE3D mode in the same launcher gate. Main-thread owner
 * only; no cross-mode claims, Intent/Bundle authority or replacement of a
 * parked CPU/GL lease. Exact clean proof comes from process session. */
final class FiniteScene3DEntryHandoff {
    static final class Offer {
        private final StreamingEntryGate.Entry entry;private final boolean resume;
        private Offer(StreamingEntryGate.Entry e,boolean r){entry=e;resume=r;}
    }
    private final StreamingEntryGate gate;private final Thread ui=Thread.currentThread();
    private Offer offered;private StreamingEntryGate.Entry active;private boolean attached;private FiniteScene3DManualSession<?> bound;
    FiniteScene3DEntryHandoff(StreamingEntryGate gate){if(gate==null)throw new IllegalArgumentException();this.gate=gate;}
    private boolean onUi(){return Thread.currentThread()==ui;}
    synchronized Offer offer(boolean resume){
        if(!onUi()||offered!=null||attached)return null;
        if(resume)return active!=null&&gate.active(active)?(offered=new Offer(active,true)):null;
        if(active!=null)return null;
        StreamingEntryGate.Entry e=gate.offer(StreamingEntryGate.Mode.FINITE3D);
        return e==null?null:(offered=new Offer(e,false));
    }
    synchronized void cancel(Offer exact){if(!onUi()||exact==null||offered!=exact)return;if(!exact.resume)gate.cancel(exact.entry);offered=null;}
    synchronized void cancelUnclaimed(){if(onUi()&&offered!=null)cancel(offered);}
    synchronized StreamingEntryGate.Entry claim(){
        if(!onUi())return null;Offer o=offered;if(o==null||attached)return null;offered=null;
        if(o.resume){if(active!=o.entry||!gate.active(active))return null;attached=true;return active;}
        StreamingEntryGate.Entry e=gate.claim(StreamingEntryGate.Mode.FINITE3D);
        if(e==null||e!=o.entry||active!=null)return null; // fail closed, never claim foreign authority
        active=e;attached=true;return e;
    }
    synchronized boolean canResume(){return onUi()&&active!=null&&!attached&&offered==null&&gate.active(active);}
    synchronized boolean hasLease(){return onUi()&&(active!=null||offered!=null);}
    synchronized boolean bind(StreamingEntryGate.Entry exact,FiniteScene3DManualSession<?> session){
        if(!onUi()||session==null||bound!=null||exact==null||active!=exact||!attached||!gate.active(exact))return false;
        bound=session;return true;
    }
    synchronized boolean current(StreamingEntryGate.Entry exact,FiniteScene3DManualSession<?> session){
        return onUi()&&session!=null&&bound==session&&exact!=null&&active==exact&&attached&&gate.active(exact);
    }
    /** Only an exact never-bound offer may be abandoned without a native
     * clean proof. Bound process remains parked until its own clean check. */
    synchronized boolean abandonUnbound(StreamingEntryGate.Entry exact){
        if(!onUi()||exact==null||active!=exact||!attached||bound!=null||offered!=null||!gate.finish(exact))return false;
        active=null;attached=false;return true;
    }
    synchronized boolean detach(StreamingEntryGate.Entry exact,FiniteScene3DManualSession<?> session){
        if(!current(exact,session)||!session.detached())return false;
        attached=false;if(session.cleanNoLease())releaseParked(exact,session);return true;
    }
    synchronized boolean releaseParked(StreamingEntryGate.Entry exact,FiniteScene3DManualSession<?> session){
        if(!onUi()||session==null||bound!=session||exact==null||active!=exact||attached||offered!=null||!session.cleanNoLease()||!gate.active(exact)||!gate.finish(exact))return false;
        active=null;bound=null;return true;
    }
    synchronized StreamingEntryGate.Entry parked(){return onUi()&&active!=null&&!attached&&offered==null&&gate.active(active)?active:null;}
}
