package io.opencore.voxelpreview;

import java.util.Arrays;

/** Optional sparse resource observations, controlled only outside GL callback hot path.
 * No device APIs here: caller schedules one authorized worker and returns measured values.
 * Synchronized methods are for start/stop/sparse worker completion only, never per-frame.
 */
final class ResourceWindow {
    static final long PERIOD_NS=10*SustainedTiming.SECOND,MAX_PSS_KIB=1L<<30;
    static final int MAX_REQUESTS=12;
    static final class Ticket {
        private final Object generation;private final int index;
        final long requestedNs;
        private Ticket(Object generation,int index,long now){this.generation=generation;this.index=index;requestedNs=now;}
    }
    static final class Summary {
        final Object runIdentity;final long endNs; // internal pairing, never encoded
        final int requested,thermalCount,pssCount;
        final int maxObservedThermal;
        final long maxObservedPssKiB;
        Summary(Object runIdentity,long endNs,int requested,int thermalCount,int pssCount,int thermal,long pss){
            this.runIdentity=runIdentity;this.endNs=endNs;this.requested=requested;this.thermalCount=thermalCount;
            this.pssCount=pssCount;maxObservedThermal=thermal;maxObservedPssKiB=pss;
        }
    }
    private Object run,generation;
    private Ticket pending;
    private long start,deadline,lastRequest,lastCompletion;
    private int requests;
    // Keep only bounded sparse worker observations until close, to exclude samples that raced
    // a valid early user stop. No timestamps are exported (only counts/max observed).
    private final long[] requestedAt=new long[MAX_REQUESTS],measuredAt=new long[MAX_REQUESTS],pss=new long[MAX_REQUESTS];
    private final int[] thermal=new int[MAX_REQUESTS];
    synchronized boolean begin(Object identity,long now,long end,boolean optIn){
        if(run!=null||identity==null||now<=0||end<=now||end-now>SustainedTiming.MAX_NS)return false;
        if(!optIn)return true;
        // Do not clear an older in-flight worker; it must settle before another may be issued.
        run=identity;generation=new Object();start=now;deadline=end;lastRequest=0;lastCompletion=0;requests=0;
        Arrays.fill(requestedAt,0);Arrays.fill(measuredAt,0);Arrays.fill(pss,-1);Arrays.fill(thermal,-1);return true;
    }
    synchronized Ticket request(Object identity,long now){
        if(run==null||identity!=run||pending!=null||now<start||now>=deadline||now<lastCompletion||requests>=MAX_REQUESTS||
            (lastRequest>0&&(now<lastRequest||now-lastRequest<PERIOD_NS)))return null;
        requestedAt[requests]=now;pending=new Ticket(generation,requests,now);lastRequest=now;requests++;return pending;
    }
    synchronized boolean shouldRead(Ticket ticket,long now){return ticket!=null&&ticket==pending&&run!=null&&ticket.generation==generation&&now>=ticket.requestedNs&&now<deadline;}
    synchronized boolean complete(Ticket ticket,long measuredAtNs,int thermalStatus,long pssKiB){
        if(ticket==null||ticket!=pending)return false;
        pending=null;
        if(run==null||ticket.generation!=generation||measuredAtNs<ticket.requestedNs||measuredAtNs>=deadline)return false;
        // Each metric is optional; unavailable/malformed never substituted as zero.
        int i=ticket.index;measuredAt[i]=measuredAtNs;lastCompletion=measuredAtNs;
        if(thermalStatus>=0&&thermalStatus<=6)thermal[i]=thermalStatus;
        if(pssKiB>0&&pssKiB<=MAX_PSS_KIB)pss[i]=pssKiB;
        return true;
    }
    /** Use the finalized capped session end (not delayed worker/serializer time). */
    synchronized Summary close(Object identity,boolean validRun,long endNs){
        if(run==null||identity!=run)return null;
        run=null;generation=null;
        if(!validRun||endNs<start||endNs>deadline){clearReadings();return null;}
        int requested=0,thermalCount=0,pssCount=0,maxThermal=-1;long maxPss=-1;
        for(int i=0;i<requests;i++){
            if(requestedAt[i]>=endNs)continue;
            requested++;
            if(measuredAt[i]==0||measuredAt[i]>=endNs)continue;
            if(thermal[i]>=0){thermalCount++;maxThermal=Math.max(maxThermal,thermal[i]);}
            if(pss[i]>0){pssCount++;maxPss=Math.max(maxPss,pss[i]);}
        }
        Summary result=new Summary(identity,endNs,requested,thermalCount,pssCount,maxThermal,maxPss);
        clearReadings();return result;
    }
    private void clearReadings(){
        Arrays.fill(requestedAt,0);Arrays.fill(measuredAt,0);Arrays.fill(pss,-1);Arrays.fill(thermal,-1);
        requests=0;lastRequest=lastCompletion=start=deadline=0;
    }
}
