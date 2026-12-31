// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.IdentityHashMap;

/** One process-local exclusion for a cold-only diagnostic. A prior old
 * game/viewer entrance is sticky; no attempt to infer native CPU disposal. */
final class ColdOwnerIsolation {
    static final class Work {private Work(){}}
    private final StreamingEntryGate gate;
    private final IdentityHashMap<Work,Boolean> jobs=new IdentityHashMap<>();
    private boolean oldEntrance;
    private StreamingEntryGate.Entry offered;
    ColdOwnerIsolation(StreamingEntryGate gate){if(gate==null)throw new IllegalArgumentException();this.gate=gate;}
    synchronized boolean enterOldOwner(){oldEntrance=true;return !gate.busy(StreamingEntryGate.Mode.COLD_OWNER);}
    synchronized boolean oldEntered(){return oldEntrance;}
    synchronized boolean coldBusy(){return gate.busy(StreamingEntryGate.Mode.COLD_OWNER);}
    // All application native/document work must reserve before enqueue
    // and release only on actual return. Exact identity; no lifecycle reset.
    synchronized Work beginWork(){
        if(coldBusy()||jobs.size()>=64)return null;
        Work w=new Work();jobs.put(w,Boolean.TRUE);return w;
    }
    synchronized void finishWork(Work w){if(w!=null)jobs.remove(w);}
    synchronized boolean workIdle(){return jobs.isEmpty();}
    synchronized boolean canOffer(boolean viewerBusy){return !oldEntrance&&!viewerBusy&&jobs.isEmpty()&&offered==null&&!gate.busy();}
    synchronized StreamingEntryGate.Entry offer(boolean viewerBusy){return canOffer(viewerBusy)?offered=gate.offer(StreamingEntryGate.Mode.COLD_OWNER):null;}
    synchronized void cancel(StreamingEntryGate.Entry exact){if(exact!=null&&offered==exact){gate.cancel(exact);offered=null;}}
    synchronized void cancelUnclaimed(){cancel(offered);}
    synchronized StreamingEntryGate.Entry claim(boolean viewerBusy){
        StreamingEntryGate.Entry expected=offered;if(expected==null)return null;
        if(oldEntrance||viewerBusy||!jobs.isEmpty()){cancel(expected);return null;}
        offered=null;StreamingEntryGate.Entry actual=gate.claim(StreamingEntryGate.Mode.COLD_OWNER);
        return actual==expected?actual:null;
    }
    synchronized boolean canRun(StreamingEntryGate.Entry exact){return !oldEntrance&&jobs.isEmpty()&&exact!=null&&gate.active(exact)&&coldBusy();}
    synchronized boolean finish(StreamingEntryGate.Entry exact){return exact!=null&&gate.active(exact)&&coldBusy()&&gate.finish(exact);}
}
