// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
/** Distinct EDITABLE3D mode in the same launcher gate. Main-thread owner
 * only; no cross-mode claims, Intent/Bundle authority or replacement of a
 * parked CPU/GL lease. Exact clean proof comes from process session. */
final class EditableScene3DEntryHandoff {
    static final class Offer {
        private final StreamingEntryGate.Entry entry;private final boolean resume;
        private Offer(StreamingEntryGate.Entry e,boolean r){entry=e;resume=r;}
    }
    private final StreamingEntryGate gate;private final Thread ui=Thread.currentThread();
    private Offer offered;private StreamingEntryGate.Entry active;private boolean attached;
    EditableScene3DEntryHandoff(StreamingEntryGate gate){if(gate==null)throw new IllegalArgumentException();this.gate=gate;}
    private boolean onUi(){return Thread.currentThread()==ui;}
    synchronized Offer offer(boolean resume){
        if(!onUi()||offered!=null||attached)return null;
        if(resume)return active!=null&&gate.active(active)?(offered=new Offer(active,true)):null;
        if(active!=null)return null;
        StreamingEntryGate.Entry e=gate.offer(StreamingEntryGate.Mode.EDITABLE3D);
        return e==null?null:(offered=new Offer(e,false));
    }
    synchronized void cancel(Offer exact){if(!onUi()||exact==null||offered!=exact)return;if(!exact.resume)gate.cancel(exact.entry);offered=null;}
    synchronized void cancelUnclaimed(){if(onUi()&&offered!=null)cancel(offered);}
    synchronized StreamingEntryGate.Entry claim(){
        if(!onUi())return null;Offer o=offered;if(o==null||attached)return null;offered=null;
        if(o.resume){if(active!=o.entry||!gate.active(active))return null;attached=true;return active;}
        StreamingEntryGate.Entry e=gate.claim(StreamingEntryGate.Mode.EDITABLE3D);
        if(e==null||e!=o.entry||active!=null)return null; // fail closed, never claim foreign authority
        active=e;attached=true;return e;
    }
    synchronized boolean canResume(){return onUi()&&active!=null&&!attached&&offered==null&&gate.active(active);}
    synchronized boolean hasLease(){return onUi()&&(active!=null||offered!=null);}
    /** Trusted process coordinator must pass its actual cleanNoLease proof.
     * Never pass an Activity's mere destruction or timeout as clean. */
    synchronized boolean detach(StreamingEntryGate.Entry exact,boolean cleanNoLease){
        if(!onUi()||exact==null||active!=exact||!attached||!gate.active(exact))return false;
        attached=false;if(cleanNoLease)releaseParked(exact,true);return true;
    }
    synchronized boolean releaseParked(StreamingEntryGate.Entry exact,boolean cleanNoLease){
        if(!onUi()||!cleanNoLease||exact==null||active!=exact||attached||offered!=null||!gate.active(exact)||!gate.finish(exact))return false;
        active=null;return true;
    }
    synchronized StreamingEntryGate.Entry parked(){return onUi()&&active!=null&&!attached&&offered==null&&gate.active(active)?active:null;}
}
