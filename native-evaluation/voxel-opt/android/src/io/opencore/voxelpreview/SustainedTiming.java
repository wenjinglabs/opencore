package io.opencore.voxelpreview;

import java.util.Arrays;

/** Isolated model. Owned by one GL thread; only the immutable final Result may cross threads. */
final class SustainedTiming {
    static final long SECOND=1_000_000_000L, MIN_NS=30*SECOND, MAX_NS=120*SECOND;
    static final int SUB_BITS=4, SUB=1<<SUB_BITS, BINS=(64-Long.numberOfLeadingZeros(MAX_NS))*SUB;
    static final int LOGICAL_HISTOGRAM_BYTES=3*BINS*Integer.BYTES;
    static final int MIN_SAMPLES=8, MAX_SAMPLES=1_000_000, MAX_CALLBACKS=4*MAX_SAMPLES;
    enum Storage { LEGACY_VXL1, TYPED_VXS2, FINITE_NWP1 }
    enum Renderer { ORIGINAL_BASELINE, PACKED_EXPERIMENTAL, TYPED_BASELINE, FINITE_BASELINE }
    enum Reason { TARGET_REACHED, USER_STOPPED, TOO_SHORT, SCOPE_CHANGED, FOCUS_LOST,
        FRAME_FAILED, INTERRUPTED, INVALID_CLOCK, INVALID_SAMPLE, INSUFFICIENT_SAMPLES, LIMIT }

    static final class Scope {
        final Storage storage;final Renderer renderer;
        final int width,height,callbackTargetHz;
        Scope(Storage storage,Renderer renderer,int width,int height,int callbackTargetHz){
            if(storage==null||renderer==null||width<=0||width>32768||height<=0||height>32768||
                (callbackTargetHz!=0&&callbackTargetHz!=30&&callbackTargetHz!=60)||
                !(storage==Storage.LEGACY_VXL1&&(renderer==Renderer.ORIGINAL_BASELINE||renderer==Renderer.PACKED_EXPERIMENTAL)||storage==Storage.TYPED_VXS2&&renderer==Renderer.TYPED_BASELINE||storage==Storage.FINITE_NWP1&&renderer==Renderer.FINITE_BASELINE))throw new IllegalArgumentException("scope");
            this.storage=storage;this.renderer=renderer;this.width=width;this.height=height;this.callbackTargetHz=callbackTargetHz;
        }
    }
    /** Each bound encloses the exact nearest-rank value; min/max are exact observed extrema. */
    static final class Metric {
        final int count;
        final long min,max,p50Low,p50High,p95Low,p95High,p99Low,p99High;
        Metric(int count,long min,long max,long l50,long h50,long l95,long h95,long l99,long h99){
            this.count=count;this.min=min;this.max=max;p50Low=l50;p50High=h50;p95Low=l95;p95High=h95;p99Low=l99;p99High=h99;
        }
        boolean ready(){return count>=MIN_SAMPLES;}
    }
    static final class Result {
        final boolean valid;final Reason reason;final Scope scope;
        final Object runIdentity; // process-local correlation only; never encoded.
        final long endNs; // capped monotonic end for worker matching only; never encoded.
        final int targetSeconds,successfulCallbacks,boundarySamplesOmitted,noPreviousSampleOmitted;
        final long elapsedNs,firstCallbackStartOffsetNs,lastCallbackStartOffsetNs,endFromLastCallbackStartNs,maxObservedStartGapNs,completionEvidenceLatenessNs;
        final Metric wall,cpu,interval; // all null on invalid; unavailable CPU is metric count 0, no quantiles.
        Result(boolean valid,Reason reason,Scope scope,Object runIdentity,long endNs,int targetSeconds,long elapsedNs,int callbacks,
               int boundaryOmitted,int noPrevious,long firstOffset,long lastOffset,long endGap,long maxGap,long finishLate,
               Metric wall,Metric cpu,Metric interval){
            this.valid=valid;this.reason=reason;this.scope=scope;this.runIdentity=runIdentity;this.endNs=endNs;this.targetSeconds=targetSeconds;this.elapsedNs=elapsedNs;
            successfulCallbacks=callbacks;boundarySamplesOmitted=boundaryOmitted;noPreviousSampleOmitted=noPrevious;
            firstCallbackStartOffsetNs=firstOffset;lastCallbackStartOffsetNs=lastOffset;endFromLastCallbackStartNs=endGap;maxObservedStartGapNs=maxGap;completionEvidenceLatenessNs=finishLate;
            this.wall=wall;this.cpu=cpu;this.interval=interval;
        }
    }
    /** Integer log2 subdivisions: bins for [2^e,2^(e+1)) split into 16 equal-width ranges.
     * Tiny bins may be empty; any nonempty bin is exact or <6.25% bracket width relative to its low bound.
     * Only values 1..120 s in ns are representable; no overflow or clamping into the last bin.
     */
    static final class Histogram {
        private final int[] bins=new int[BINS];
        private int count;
        private long min,max;
        void clear(){Arrays.fill(bins,0);count=0;min=0;max=0;}
        static int index(long value){
            if(value<=0||value>MAX_NS)return -1;
            int e=63-Long.numberOfLeadingZeros(value);
            long base=1L<<e;
            int sub=(int)(((value-base)<<SUB_BITS)>>>e);
            return e*SUB+sub;
        }
        static long low(int index){
            int e=index/SUB,s=index%SUB;long base=1L<<e;
            return base+((base*s+SUB-1)>>>SUB_BITS);
        }
        static long high(int index){
            int e=index/SUB,s=index%SUB;long base=1L<<e;
            return Math.min(MAX_NS,base+((base*(s+1)+SUB-1)>>>SUB_BITS)-1);
        }
        boolean add(long value){
            int i=index(value);if(i<0||count>=MAX_SAMPLES)return false;
            if(count==0){min=value;max=value;}else{min=Math.min(min,value);max=Math.max(max,value);}
            bins[i]++;count++;return true;
        }
        int count(){return count;}
        private int rankBin(int percentile){
            long rank=((long)count*percentile+99)/100;
            int sum=0;
            for(int i=0;i<BINS;i++){sum+=bins[i];if(sum>=rank)return i;}
            throw new IllegalStateException("histogram count mismatch");
        }
        Metric summary(){
            if(count<MIN_SAMPLES)return new Metric(count,count==0?-1:min,count==0?-1:max,-1,-1,-1,-1,-1,-1);
            int a=rankBin(50),b=rankBin(95),c=rankBin(99);
            return new Metric(count,min,max,Math.max(min,low(a)),Math.min(max,high(a)),
                Math.max(min,low(b)),Math.min(max,high(b)),Math.max(min,low(c)),Math.min(max,high(c)));
        }
    }
    private final Histogram wall=new Histogram(),cpu=new Histogram(),interval=new Histogram();
    private boolean running;
    private Scope scope;
    private Object runIdentity;
    private long start,deadline,scopeEpoch,previousStart,firstStart,maxGap;
    private int targetSeconds,callbacks,boundaryOmitted,noPreviousOmitted;
    private Result result;

    boolean start(long now,long epoch,Scope scope,int targetSeconds){
        if(running||now<=0||epoch<0||scope==null||(targetSeconds!=30&&targetSeconds!=60&&targetSeconds!=120)||
            now>Long.MAX_VALUE-targetSeconds*SECOND)return false;
        wall.clear();cpu.clear();interval.clear();previousStart=0;firstStart=0;maxGap=0;callbacks=0;boundaryOmitted=0;noPreviousOmitted=0;
        this.scope=scope;this.targetSeconds=targetSeconds;this.scopeEpoch=epoch;start=now;deadline=now+targetSeconds*SECOND;
        runIdentity=new Object();running=true;result=null;return true;
    }
    boolean running(){return running;}
    Object runIdentity(){return running?runIdentity:null;}
    Result result(){return result;}

    /** After a successful, eligible GL callback. Pass the actual callback-start timestamp and
     * CURRENT scope epoch (recheck after native work). `sampled` is the existing stride-4 flag;
     * workWallNs/cpuNs only consumed on sampled callbacks. No allocations or timer calls here.
     * The first in-window callback lacks an in-window predecessor and cannot be a sample.
     */
    void successfulCallback(long now,long epoch,boolean sampled,long workWallNs,long cpuNs){
        if(!running)return;
        if(epoch!=scopeEpoch){invalidate(now,Reason.SCOPE_CHANGED);return;}
        if(now<start||(previousStart>0&&now<=previousStart)){invalidate(now,Reason.INVALID_CLOCK);return;}
        if(now>=deadline){finish(deadline,Reason.TARGET_REACHED,now-deadline);return;}
        if(callbacks>=MAX_CALLBACKS){invalidate(now,Reason.LIMIT);return;}
        final long gap=previousStart==0?0:now-previousStart;
        if(previousStart==0)firstStart=now;
        previousStart=now;maxGap=Math.max(maxGap,gap);callbacks++;
        if(!sampled)return;
        if(workWallNs<=0||workWallNs>MAX_NS||cpuNs< -1||cpuNs>MAX_NS){invalidate(now,Reason.INVALID_SAMPLE);return;}
        if(workWallNs>deadline-now){
            // The whole sampled callback is not inside the capped interval. Count the omitted
            // sample and expose tail gap; do not clamp its duration or report zero.
            boundaryOmitted++;finish(deadline,Reason.TARGET_REACHED,workWallNs-(deadline-now));return;
        }
        if(gap==0){noPreviousOmitted++;return;}
        if(wall.count()>=MAX_SAMPLES){invalidate(now,Reason.LIMIT);return;}
        if(!wall.add(workWallNs)||!interval.add(gap)||(cpuNs>0&&!cpu.add(cpuNs))){invalidate(now,Reason.INVALID_SAMPLE);return;}
        if(workWallNs==deadline-now)finish(deadline,Reason.TARGET_REACHED,0);
    }
    /** User stop, on the owning GL thread; before 30 s is deliberately unusable. */
    void stop(long now,long epoch){
        if(!running)return;
        if(epoch!=scopeEpoch){invalidate(now,Reason.SCOPE_CHANGED);return;}
        if(now<start||(previousStart>0&&now<previousStart)){invalidate(now,Reason.INVALID_CLOCK);return;}
        if(now>=deadline)finish(deadline,Reason.TARGET_REACHED,now-deadline);
        else if(now-start<MIN_NS)invalidate(now,Reason.TOO_SHORT);
        else finish(now,Reason.USER_STOPPED,0);
    }
    /** Every focus/lifecycle/surface/size/mode/slot/pacing or failed-frame interruption
     * must invalidate in the same foreground generation, never be treated as a valid stop.
     */
    void interrupt(long now,Reason reason){
        if(!running)return;
        if(reason!=Reason.SCOPE_CHANGED&&reason!=Reason.FOCUS_LOST&&reason!=Reason.FRAME_FAILED&&reason!=Reason.INTERRUPTED)
            throw new IllegalArgumentException("interrupt reason");
        invalidate(now,reason);
    }
    private void finish(long end,Reason reason,long finishLate){
        if(wall.count()<MIN_SAMPLES||interval.count()!=wall.count()||cpu.count()>wall.count()){
            invalidate(end,Reason.INSUFFICIENT_SAMPLES);return;
        }
        long offset=previousStart>0?previousStart-start:-1;
        result=new Result(true,reason,scope,runIdentity,end,targetSeconds,end-start,callbacks,boundaryOmitted,noPreviousOmitted,
            firstStart>0?firstStart-start:-1,offset,offset<0?-1:end-previousStart,maxGap,finishLate,wall.summary(),cpu.summary(),interval.summary());
        running=false;
    }
    private void invalidate(long now,Reason reason){
        long elapsed=now<start?-1:Math.min(deadline,now)-start;
        // Invalid sessions expose reason/capped duration only, never partial numeric timing metrics.
        result=new Result(false,reason,scope,runIdentity,-1,targetSeconds,elapsed,0,0,0,-1,-1,-1,-1,-1,null,null,null);
        running=false;
    }
}
