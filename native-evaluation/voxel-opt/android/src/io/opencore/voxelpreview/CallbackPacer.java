package io.opencore.voxelpreview;

/** Phase-based callback request gate. Not a frame presentation timer or a simulation clock. */
final class CallbackPacer {
    private static final long NS_PER_S=1000000000L;
    private static final long EARLY_TOLERANCE_NS=500000L;
    private int target;
    private long period,nextDue,lastVsync;

    static int normalize(int raw){return raw==30||raw==60?raw:0;}
    void configure(int raw){
        target=normalize(raw);period=target==0?0:NS_PER_S/target;
        reset();
    }
    void reset(){nextDue=lastVsync=0;}
    int target(){return target;}

    boolean request(long vsyncNs){
        if(target==0||vsyncNs<=0||vsyncNs>Long.MAX_VALUE-period)return false;
        if(vsyncNs==lastVsync)return false;
        if(nextDue==0||vsyncNs<lastVsync){
            nextDue=vsyncNs+period;lastVsync=vsyncNs;return true;
        }
        lastVsync=vsyncNs;
        // Half a millisecond permits nominal 60-Hz rounding/jitter without accumulating drift.
        if(vsyncNs<nextDue&&nextDue-vsyncNs>EARLY_TOLERANCE_NS)return false;
        // Advance the absolute phase past this timestamp; do not issue catch-up render requests.
        long late=vsyncNs-nextDue;
        long steps=late<0?1:late/period+1;
        if(steps>(Long.MAX_VALUE-nextDue)/period){nextDue=vsyncNs+period;}
        else nextDue+=steps*period;
        return true;
    }
}
