// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

/** Exact shared streaming gate entry, one offered launch or retained SCENE3D
 * lease. No Intent/Bundle authority and no second parked owner. Main-only
 * trusted caller obtains actual cleanup proof from Scene3DManualSession. */
final class Scene3DEntryHandoff {
    static final class Offer {
        private final StreamingEntryGate.Entry entry;private final boolean resume;
        private Offer(StreamingEntryGate.Entry entry,boolean resume){this.entry=entry;this.resume=resume;}
    }
    private final StreamingEntryGate gate;private Offer offered;private StreamingEntryGate.Entry active;private boolean attached;
    Scene3DEntryHandoff(StreamingEntryGate gate){if(gate==null)throw new IllegalArgumentException();this.gate=gate;}
    synchronized Offer offer(boolean resume){
        if(offered!=null||attached)return null;
        if(resume)return active!=null&&gate.active(active)?(offered=new Offer(active,true)):null;
        if(active!=null)return null;
        StreamingEntryGate.Entry t=gate.offer(StreamingEntryGate.Mode.SCENE3D);return t==null?null:(offered=new Offer(t,false));
    }
    synchronized void cancel(Offer exact){
        if(exact==null||offered!=exact)return;if(!exact.resume)gate.cancel(exact.entry);offered=null;
    }
    synchronized void cancelUnclaimed(){if(offered!=null)cancel(offered);}
    synchronized StreamingEntryGate.Entry claim(){
        Offer o=offered;if(o==null||attached)return null;offered=null;
        if(o.resume){if(active!=o.entry||!gate.active(active))return null;attached=true;return active;}
        StreamingEntryGate.Entry e=gate.claim(StreamingEntryGate.Mode.SCENE3D);
        if(e==null)return null;
        if(e!=o.entry||active!=null){/* impossible via this exact adapter; fail blocked, never steal another lease */return null;}
        active=e;attached=true;return active;
    }
    synchronized boolean canResume(){return active!=null&&!attached&&offered==null&&gate.active(active);}
    synchronized boolean hasLease(){return active!=null||offered!=null;}
    synchronized boolean detach(StreamingEntryGate.Entry exact,boolean cleanNoLease){
        if(exact==null||active!=exact||!attached||!gate.active(exact))return false;attached=false;
        if(cleanNoLease)releaseParked(exact,true);return true;
    }
    synchronized boolean releaseParked(StreamingEntryGate.Entry exact,boolean cleanNoLease){
        if(!cleanNoLease||exact==null||active!=exact||attached||offered!=null||!gate.active(exact))return false;
        if(!gate.finish(exact))return false;active=null;return true;
    }
    synchronized StreamingEntryGate.Entry parked(){return active!=null&&!attached&&offered==null&&gate.active(active)?active:null;}
}
