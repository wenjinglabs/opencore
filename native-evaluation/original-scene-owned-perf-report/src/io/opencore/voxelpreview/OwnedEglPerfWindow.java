// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.Arrays;
import java.util.concurrent.atomic.AtomicBoolean;

/** Source-only, bounded LOCAL measurement of verified explicit owned EGL
 * commands. This is not a renderer/controller, owner authority, attestation,
 * screen presentation rate, GPU timer, physical FPS, or network client.
 *
 * Caller must use the exact one-use immediate verified route result; see
 * OwnerRoutePerfAdapter. A historic Info132 alone cannot earn a sample.
 * All clocks use the exact same EGL owner Java thread throughout a window.
 */
final class OwnedEglPerfWindow {
    static final int MAX_TARGET=256, MAX_OPERATIONS=1024;
    static final long MAX_WINDOW_NS=120_000_000_000L;
    static final int SCHEMA=1;
    enum Kind { STEP, LOOK, JUMP, DRAW, PRESENT_DEFAULT }
    enum Reason { START_PROOF, SCOPE_REVOKED, WRONG_THREAD, STALE_CHAIN,
        OPERATION_KIND, TICKET, NATIVE_STATUS, RECEIPT, OWNER_DELIVERY, CLOCK, DEADLINE,
        OPERATION_CAP, INCOMPLETE }
    interface Clock {
        /** Monotonic wall arbitrary signed origin (e.g. System.nanoTime). */
        long wallNs();
        /** Current owner-thread CPU time, >=0, or negative unavailable. */
        long threadCpuNs();
    }
    /** Lifecycle owner must irreversibly revoke on pause/focus/Surface
     * replacement, destruction, timeout or uncertainty. Reuse a new token
     * only after actual owner lifecycle has established a new valid scope.
     * Not an EGL ownership token and never serialized. */
    static final class Scope {
        private final AtomicBoolean revoked=new AtomicBoolean();
        void revoke(){revoked.set(true);}
        boolean live(){return !revoked.get();}
    }
    static final class Config {
        final int targetAccepted,maxOperations;
        final long maxWindowNs;
        Config(int targetAccepted,int maxOperations,long maxWindowNs){
            if(targetAccepted<1||targetAccepted>MAX_TARGET||maxOperations<targetAccepted||
               maxOperations>MAX_OPERATIONS||maxWindowNs<1||maxWindowNs>MAX_WINDOW_NS)
                throw new IllegalArgumentException("bounded perf configuration");
            this.targetAccepted=targetAccepted;this.maxOperations=maxOperations;this.maxWindowNs=maxWindowNs;
        }
    }
    /** Private one-operation timing ticket, cannot be forged or reused.
     * The owner call must be synchronous; asynchronous queue latency outside
     * this window is intentionally not measured as command CPU time. */
    static final class Op {
        private final OwnedEglPerfWindow window;
        private final Kind kind;
        private final Scene3DPresentInfo before;
        private final long wall,cpu;
        private Op(OwnedEglPerfWindow w,Kind k,Scene3DPresentInfo b,long wall,long cpu){
            window=w;kind=k;before=b;this.wall=wall;this.cpu=cpu;
        }
    }

    /** End stamp and exact command proof, private and uncounted until the
     * actual outer owner dispatch confirms the final current result. */
    static final class Outcome {
        private final Op op;private final Scene3DPresentInfo after;private final long wall,cpu,dw,dc;
        private Outcome(Op op,Scene3DPresentInfo after,long wall,long cpu,long dw,long dc){this.op=op;this.after=after;this.wall=wall;this.cpu=cpu;this.dw=dw;this.dc=dc;}
    }
    private final Config config;
    private final Scope scope;
    private final Clock clock;
    private final Thread owner;
    private final long[] wallSamples,cpuSamples,scratch;
    private final byte[] kinds;
    // Only one current immutable Info reference + baseline fixed scope
    // during capture. No sample contains an ID/pose, no raw arrays exported.
    private Scene3DPresentInfo baseline,last;
    private Op inFlight;private Outcome awaiting;
    private long startWall,startCpu,lastWall,lastCpu,windowWall,windowCpu;
    private int n,accepted,distinctSource,draws,cacheDraws,diagDraws,stepCount,lookCount,jumpCount;
    private long priorSource,uploaded,traffic,wallSum,cpuSum;
    // sampled current maxima (baseline and immediate post-command Info):
    private long reserve,resident,ownerMeta,rendererCpu,logicalGpu,attachments;
    // native generation/session lifetime peaks may predate measurement:
    private long lifeReserve,lifeOwnerMeta,lifeProof,proofInline,lifeCacheCpu,lifeCacheGpu,lifeDiagCpu,lifeDiagGpu;
    private Reason invalid;
    private boolean complete,reported;
    private final int profile,width,height;

    static OwnedEglPerfWindow start(Config config,Scope scope,Clock clock,Scene3DPresentInfo initial){
        if(config==null||scope==null||clock==null)throw new IllegalArgumentException("missing perf input");
        return new OwnedEglPerfWindow(config,scope,clock,initial);
    }
    private OwnedEglPerfWindow(Config c,Scope s,Clock k,Scene3DPresentInfo initial){
        config=c;scope=s;clock=k;owner=Thread.currentThread();
        wallSamples=new long[c.maxOperations];cpuSamples=new long[c.maxOperations];
        kinds=new byte[c.maxOperations];scratch=new long[c.maxOperations];
        profile=initial!=null?initial.profile():-1;width=initial!=null?initial.width():0;height=initial!=null?initial.height():0;
        if(!scope.live()){fail(Reason.SCOPE_REVOKED);return;}
        if(!eligible(initial)){fail(Reason.START_PROOF);return;}
        baseline=initial;last=initial;
        try{startWall=clock.wallNs();startCpu=clock.threadCpuNs();}
        catch(RuntimeException e){fail(Reason.CLOCK);return;}
        if(startCpu<0){fail(Reason.CLOCK);return;}
        lastWall=startWall;lastCpu=startCpu;sampleMemory(initial);
        if(!scope.live())fail(Reason.SCOPE_REVOKED);
    }
    private static boolean eligible(Scene3DPresentInfo x){
        return x!=null&&x.generation()>0&&x.generation()==x.lastGeneration()&&
               x.routePresent()&&!x.pending()&&x.fault()==0&&!x.targetPresent()&&
               (x.profile()==0||x.profile()==1); // profile2 is explicit test-only small owner
    }
    private boolean sameScope(Scene3DPresentInfo x){
        return eligible(x)&&baseline!=null&&baseline.sameGeneration(x)&&
               baseline.sameDefaultRoute(x)&&baseline.sameWindow(x);
    }
    private void fail(Reason r){
        if(invalid==null)invalid=r;
        complete=false;inFlight=null;awaiting=null;baseline=null;last=null;
        // Discard any partial timings, retained identity snapshots and
        // operation receipt. Invalid JSON includes requested bounds only.
        Arrays.fill(wallSamples,0);Arrays.fill(cpuSamples,0);Arrays.fill(kinds,(byte)0);Arrays.fill(scratch,0);
        priorSource=0;
    }
    private boolean liveOwner(){
        if(Thread.currentThread()!=owner){fail(Reason.WRONG_THREAD);return false;}
        if(!scope.live()){fail(Reason.SCOPE_REVOKED);return false;}
        return true;
    }
    // Signed-origin monotonic differences; reject overflow/wrap rather than
    // interpreting it as a huge duration. CPU -1 is unavailable.
    private static long elapsed(long end,long begin){
        try{long d=Math.subtractExact(end,begin);return d>=0?d:-1;}
        catch(ArithmeticException e){return -1;}
    }
    private boolean clockOrder(long w,long c){
        if(c<0||elapsed(w,lastWall)<0||elapsed(c,lastCpu)<0||
           elapsed(w,startWall)<0||elapsed(c,startCpu)<0){fail(Reason.CLOCK);return false;}
        if(elapsed(w,startWall)>config.maxWindowNs){fail(Reason.DEADLINE);return false;}
        return true;
    }
    synchronized Op begin(Kind kind,Scene3DPresentInfo before){
        if(reported||invalid!=null)return null;
        if(!liveOwner())return null;
        if(complete){fail(Reason.OPERATION_KIND);return null;}
        if(kind==null){fail(Reason.OPERATION_KIND);return null;}
        if(inFlight!=null||awaiting!=null){fail(Reason.TICKET);return null;}
        if(n>=config.maxOperations){fail(Reason.OPERATION_CAP);return null;}
        if(!sameScope(before)||!last.exact(before)){fail(Reason.STALE_CHAIN);return null;}
        // Present requires an already verified source front, but fresh
        // accepted status/receipt still must be proven after the actual call.
        if(kind==Kind.PRESENT_DEFAULT&&(!before.frontPresent()||!before.frontCpuCurrent()||
                !before.frontEligible())){fail(Reason.START_PROOF);return null;}
        long w,c;
        try{w=clock.wallNs();c=clock.threadCpuNs();}
        catch(RuntimeException e){fail(Reason.CLOCK);return null;}
        if(!clockOrder(w,c)||!scope.live()){
            if(invalid==null)fail(Reason.SCOPE_REVOKED);
            return null;
        }
        return inFlight=new Op(this,kind,before,w,c);
    }
    /** Immediate post-call on the exact owner thread. 'freshCompletion'
     * MUST be a verified one-use route completion for this synchronous
     * command, never an asynchronously reconstructed/historical receipt.
     * Independently validate the full immutable before/after transition.
     * Scope invalidations during a successful native call discard the whole
     * measurement; native authority/state is not modified or rolled back.
     */
    synchronized Outcome stop(Op op,long status,Scene3DPresentInfo after,boolean freshCompletion){
        if(reported||invalid!=null)return null;
        if(!liveOwner())return null;
        if(complete){fail(Reason.TICKET);return null;}
        if(op==null||op!=inFlight||op.window!=this){fail(Reason.TICKET);return null;}
        inFlight=null;
        if(status!=0){fail(Reason.NATIVE_STATUS);return null;}
        if(!freshCompletion||!sameScope(after)){fail(Reason.RECEIPT);return null;}
        long c,w;
        try{c=clock.threadCpuNs();w=clock.wallNs();}
        catch(RuntimeException e){fail(Reason.CLOCK);return null;}
        if(!clockOrder(w,c))return null;
        long dw=elapsed(w,op.wall),dc=elapsed(c,op.cpu);
        if(dw<0||dc<0){fail(Reason.CLOCK);return null;}
        if(!scope.live()){fail(Reason.SCOPE_REVOKED);return null;}
        if(!transition(op.kind,op.before,after)){fail(Reason.RECEIPT);return null;}
        // All series sums bounded by nonoverlapping monotonic operation
        // spans. No need to assume equality of wall/CPU clock precision.
        long spanW=elapsed(w,startWall),spanC=elapsed(c,startCpu);
        if(dw>spanW-wallSum||dc>spanC-cpuSum){fail(Reason.CLOCK);return null;}
        // Do not count this operation until the enclosing actual owner
        // dispatcher has verified final, current RESULT (not stale-after-
        // execution or lost acknowledgement). Stop stamp excludes later UI
        // delivery/queue wait. Next sample cannot begin before confirmation.
        return awaiting=new Outcome(op,after,w,c,dw,dc);
    }
    synchronized boolean confirm(Outcome outcome,boolean finalOwnerResult){
        if(reported||invalid!=null)return false;
        if(!liveOwner())return false;
        if(complete){fail(Reason.TICKET);return false;}
        if(outcome==null||outcome!=awaiting||outcome.op.window!=this){fail(Reason.TICKET);return false;}
        awaiting=null;
        if(!finalOwnerResult){fail(Reason.OWNER_DELIVERY);return false;}
        Op op=outcome.op;Scene3DPresentInfo after=outcome.after;
        long w=outcome.wall,c=outcome.cpu,dw=outcome.dw,dc=outcome.dc;
        long spanW=elapsed(w,startWall),spanC=elapsed(c,startCpu);
        // Confirmation is not part of the timed operation. Nevertheless
        // a final-owner acknowledgement after the bounded window deadline
        // or after clock regression cannot publish it.
        long ackW,ackC;
        try{ackW=clock.wallNs();ackC=clock.threadCpuNs();}
        catch(RuntimeException e){fail(Reason.CLOCK);return false;}
        if(!clockOrder(ackW,ackC))return false;
        if(elapsed(ackW,w)<0||elapsed(ackC,c)<0){fail(Reason.CLOCK);return false;}
        if(!scope.live()){fail(Reason.SCOPE_REVOKED);return false;}
        if(op.kind==Kind.PRESENT_DEFAULT){
            long source=after.sourceSequence();
            if(source<priorSource){fail(Reason.RECEIPT);return false;}
            if(source!=priorSource)distinctSource++;
            priorSource=source;accepted++;traffic+=after.at(126);
        }else if(op.kind==Kind.DRAW){
            draws++;uploaded+=after.at(65);
            if(after.at(60)==1)cacheDraws++;else diagDraws++;
        }else if(op.kind==Kind.STEP)stepCount++;
        else if(op.kind==Kind.LOOK)lookCount++;
        else jumpCount++;
        kinds[n]=(byte)op.kind.ordinal();wallSamples[n]=dw;cpuSamples[n]=dc;n++;
        wallSum+=dw;cpuSum+=dc;lastWall=ackW;lastCpu=ackC;windowWall=spanW;windowCpu=spanC;
        last=after;sampleMemory(after);
        if(!scope.live()){fail(Reason.SCOPE_REVOKED);return false;}
        if(accepted==config.targetAccepted)complete=true;
        else if(n==config.maxOperations){fail(Reason.OPERATION_CAP);return false;}
        return true;
    }
    /** Convenience only for synchronous owner callers whose exact final
     * owner result has already been independently established. */
    synchronized boolean finish(Op op,long status,Scene3DPresentInfo after,boolean freshFinalCompletion){
        Outcome out=stop(op,status,after,freshFinalCompletion);
        return out!=null&&confirm(out,true);
    }
    /** Other commands are deliberately outside this stable committed-window
     * study. Owner must invalidate instead of silently skipping them. */
    synchronized void unsupportedOperation(){
        if(!reported&&invalid==null)fail(Reason.OPERATION_KIND);
    }
    synchronized void ownerCommandNotVerified(){
        if(!reported&&invalid==null)fail(Reason.RECEIPT);
    }
    synchronized boolean done(){return complete&&invalid==null;}
    synchronized boolean rejected(){return invalid!=null;}

    private static boolean same(Scene3DPresentInfo a,Scene3DPresentInfo b,int lo,int hi){
        for(int i=lo;i<hi;i++)if(a.at(i)!=b.at(i))return false;
        return true;
    }
    private static boolean inc(long a,long b){return a>=0&&a<Long.MAX_VALUE&&b==a+1;}
    private static boolean sameOrInc(long a,long b){return a==b||inc(a,b);}
    // Slot78 is selected-renderer high-water and may legitimately reset
    // on a mode switch. Only true owner/generation lifetime peaks monotonic.
    private static final int[] LIFETIME_PEAKS={35,36,37,45,46,47,49,74,79,80,81,82};
    private static boolean peaksMonotonic(Scene3DPresentInfo a,Scene3DPresentInfo b){
        for(int i:LIFETIME_PEAKS)
            if(b.at(i)<a.at(i))return false;
        // Fixed proof inline metadata/attachment within one generation.
        return a.at(75)==b.at(75)&&a.at(73)==b.at(73);
    }
    private static boolean transition(Kind kind,Scene3DPresentInfo a,Scene3DPresentInfo b){
        if(!a.sameGeneration(b)||!a.sameDefaultRoute(b)||!a.sameWindow(b)||!peaksMonotonic(a,b)||
           a.pending()||b.pending()||a.fault()!=0||b.fault()!=0||a.targetPresent()||b.targetPresent()||
           a.at(68)!=b.at(68)||a.refused()!=b.refused())return false;
        switch(kind){
            case PRESENT_DEFAULT:
                return a.baseExact(b)&&a.frontEligible()&&b.swapReceiptPresent()&&b.swapCpuCurrent()&&
                    inc(a.swapsAccepted(),b.swapsAccepted())&&b.swapSequence()==b.swapsAccepted()&&
                    inc(a.requests(),b.requests())&&inc(a.blits(),b.blits())&&inc(a.swapsAttempted(),b.swapsAttempted())&&
                    b.sourceSequence()==a.frontSequence()&&b.at(123)==a.owner()&&b.at(124)==a.epoch()&&
                    b.at(125)==a.revision()&&b.at(126)==(long)a.width()*a.height()*8&&
                    (!a.swapReceiptPresent()||a.surfaceId()==b.surfaceId());
            case DRAW:
                if(!a.exactCpu(b)||!a.sameDefaultHistory(b)||!b.frontPresent()||!b.frontCpuCurrent()||!b.frontEligible()||
                   !inc(a.completed(),b.completed())||!inc(a.at(66),b.at(66))||b.frontSequence()!=b.completed()||
                   !sameOrInc(a.at(69),b.at(69))||!sameOrInc(a.at(72),b.at(72)))return false;
                return b.at(60)==1?inc(a.at(70),b.at(70))&&a.at(71)==b.at(71):
                    b.at(60)==2&&inc(a.at(71),b.at(71))&&a.at(70)==b.at(70);
            case STEP: case LOOK: case JUMP:
                if(!a.sameDefaultHistory(b)||!a.sameFrontReceipt(b)||!same(a,b,66,83)||
                   !same(a,b,28,50)||!inc(a.revision(),b.revision())||!inc(a.at(83),b.at(83))||
                   !same(a,b,86,93))return false;
                return (kind==Kind.LOOK?inc(a.at(84),b.at(84)):a.at(84)==b.at(84))&&
                       (kind==Kind.JUMP?inc(a.at(85),b.at(85)):a.at(85)==b.at(85))&&
                       !b.frontEligible();
            default:return false;
        }
    }
    private void sampleMemory(Scene3DPresentInfo x){
        reserve=Math.max(reserve,x.at(32));resident=Math.max(resident,x.at(43));
        ownerMeta=Math.max(ownerMeta,x.at(48));rendererCpu=Math.max(rendererCpu,x.at(76));
        logicalGpu=Math.max(logicalGpu,x.at(77));attachments=Math.max(attachments,x.at(73));
        lifeReserve=Math.max(lifeReserve,x.at(35));lifeOwnerMeta=Math.max(lifeOwnerMeta,x.at(49));
        lifeProof=Math.max(lifeProof,x.at(74));proofInline=Math.max(proofInline,x.at(75));
        lifeCacheCpu=Math.max(lifeCacheCpu,x.at(79));lifeCacheGpu=Math.max(lifeCacheGpu,x.at(80));
        lifeDiagCpu=Math.max(lifeDiagCpu,x.at(81));lifeDiagGpu=Math.max(lifeDiagGpu,x.at(82));
    }

    /** Seal immutable local JSON on the same actual owner thread, at
     * the exact final acknowledged snapshot, before any further command.
     * No identity/pose/route/config ID or partial metrics on invalid.
     * After this one-use seal the returned historical result is immutable:
     * a caller may copy it later, but current UI publication has a separate
     * lifecycle check and does not establish continuing EGL liveness.
     */
    synchronized String seal(Scene3DPresentInfo exactFinal){
        if(reported)return null;
        if(invalid==null&&!liveOwner()){/* failed by guard */}
        if(invalid==null&&!complete)fail(Reason.INCOMPLETE);
        if(invalid==null&&(exactFinal==null||last==null||!last.exact(exactFinal)))fail(Reason.STALE_CHAIN);
        // A final check prevents a stale fully sampled window from
        // becoming a sealed report after surface revocation.
        if(invalid==null&&!scope.live())fail(Reason.SCOPE_REVOKED);
        String json=invalid==null?validJson():invalidJson();
        if(invalid==null&&!scope.live()){fail(Reason.SCOPE_REVOKED);json=invalidJson();}
        reported=true;inFlight=null;awaiting=null;last=null;baseline=null;priorSource=0;
        Arrays.fill(wallSamples,0);Arrays.fill(cpuSamples,0);Arrays.fill(kinds,(byte)0);Arrays.fill(scratch,0);
        return json;
    }
    private StringBuilder startJson(String status){
        return new StringBuilder(2048).append("{\"schema_version\":1,\"kind\":\"owned_egl_operation_window\",\"status\":\"").append(status)
            .append("\",\"requested_accepted_swaps\":").append(config.targetAccepted)
            .append(",\"operation_limit\":").append(config.maxOperations)
            .append(",\"window_limit_ns\":").append(config.maxWindowNs);
    }
    private String invalidJson(){
        return startJson("invalid").append(",\"reason\":\"").append(invalid.name().toLowerCase(java.util.Locale.ROOT)).append("\"}").toString();
    }
    private static void num(StringBuilder s,String key,long v){s.append(",\"").append(key).append("\":").append(v);}
    private static long rank(long[] sorted,int n,int pct){return sorted[(n*pct+99)/100-1];}
    private void series(StringBuilder s,long[] values,int group){
        int count=0;long sum=0;
        for(int i=0;i<n;i++)if(group<0||group==kinds[i]){
            long x=values[i];scratch[count++]=x;sum+=x;
        }
        s.append("{\"samples\":").append(count);
        if(count>0){Arrays.sort(scratch,0,count);num(s,"sum_ns",sum);
            num(s,"p50_nearest_rank_ns",rank(scratch,count,50));num(s,"p95_nearest_rank_ns",rank(scratch,count,95));
            num(s,"p99_nearest_rank_ns",rank(scratch,count,99));num(s,"max_ns",scratch[count-1]);}
        s.append("}");
    }
    private void timingGroup(StringBuilder s,String name,int group){
        s.append(",\"").append(name).append("\":{\"wall\":");series(s,wallSamples,group);
        s.append(",\"owner_thread_cpu\":");series(s,cpuSamples,group);s.append("}");
    }
    private String validJson(){
        StringBuilder s=startJson("ok");num(s,"render_profile",profile);num(s,"buffer_width",width);num(s,"buffer_height",height);
        s.append(",\"clock\":\"monotonic_wall_and_owner_thread_cpu_ns\"");
        num(s,"window_wall_ns",windowWall);num(s,"window_owner_thread_cpu_ns",windowCpu);
        num(s,"successful_operations",n);num(s,"accepted_swaps",accepted);num(s,"distinct_source_fronts",distinctSource);
        num(s,"draw_operations",draws);num(s,"cache_draws",cacheDraws);num(s,"diagnostic_draws",diagDraws);
        num(s,"step_operations",stepCount);num(s,"look_operations",lookCount);num(s,"jump_operations",jumpCount);
        num(s,"draw_upload_bytes",uploaded);num(s,"accepted_color_read_write_logical_bytes",traffic);
        s.append(",\"timing\":{\"description\":\"successful_owner_operations_only\"");
        timingGroup(s,"all",-1);timingGroup(s,"draw",Kind.DRAW.ordinal());timingGroup(s,"present_default",Kind.PRESENT_DEFAULT.ordinal());
        timingGroup(s,"step",Kind.STEP.ordinal());timingGroup(s,"look",Kind.LOOK.ordinal());timingGroup(s,"jump",Kind.JUMP.ordinal());s.append("}");
        s.append(",\"named_bytes\":{\"sampled_current_max\":{\"description\":\"before_and_after_info_observations\"");
        num(s,"owner_reserved",reserve);num(s,"owner_resident",resident);num(s,"owner_metadata",ownerMeta);
        num(s,"renderer_cpu",rendererCpu);num(s,"renderer_logical_gpu",logicalGpu);num(s,"private_attachments_logical",attachments);s.append("}");
        s.append(",\"native_lifetime_peaks_observed\":{\"description\":\"may_predate_window\"");
        num(s,"owner_reserved",lifeReserve);num(s,"owner_metadata",lifeOwnerMeta);num(s,"proof_scratch",lifeProof);
        num(s,"proof_inline_metadata",proofInline);num(s,"cache_cpu",lifeCacheCpu);num(s,"cache_logical_gpu",lifeCacheGpu);
        num(s,"diagnostic_cpu",lifeDiagCpu);num(s,"diagnostic_logical_gpu",lifeDiagGpu);s.append("}}}");
        String out=s.toString();if(out.length()>8192)throw new AssertionError("bounded report");return out;
    }
}
