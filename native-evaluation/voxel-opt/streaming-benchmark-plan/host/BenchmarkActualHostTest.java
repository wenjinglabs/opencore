package io.opencore.voxelpreview;

import java.util.*;
import java.nio.charset.StandardCharsets;
import static io.opencore.voxelpreview.StreamingNativeContract.*;
import static io.opencore.voxelpreview.StreamingPreviewActivity.*;
import static io.opencore.voxelpreview.StreamingHostEgl.*;

/** Actual canonical 0.17 combined Rust JNI+Mesa GLES pbuffer route; no Android device/performance claims. */
final class BenchmarkActualHostTest {
    static final BenchmarkPlan.RuntimeTarget TARGET=new BenchmarkPlan.RuntimeTarget("0.17.0",BenchmarkPlan.NATIVE_VARIANT,1);
    static final long ORIGIN=System.nanoTime();
    static int checks,actualFrames,actualMoves;
    static long now(){return 1+System.nanoTime()-ORIGIN;}
    static void check(boolean b,String detail){if(!b)throw new AssertionError("check "+checks+" "+detail);checks++;}
    static String doc(String steps){return "{\"schema_version\":1,\"app_version\":\"0.17.0\",\"native_variant\":\"streaming_section_cache_gles3\",\"native_contract\":1,\"steps\":["+steps+"]}";}
    static BenchmarkPlan plan(String steps){return BenchmarkPlan.parse(doc(steps).getBytes(StandardCharsets.US_ASCII),TARGET);}
    static final String IDLE="{\"action\":\"idle\",\"ticks\":3}";
    static final String WALK="{\"action\":\"walk\",\"ticks\":8,\"strafe_percent\":0,\"forward_percent\":60}";
    static final String LOOK="{\"action\":\"look\",\"ticks\":6,\"yaw_millirad\":25,\"pitch_millirad\":-15}";
    static String east(String expected){return "{\"action\":\"shift\",\"ticks\":2,\"dx\":1,\"dz\":0,\"expect\":\""+expected+"\"}";}
    static final String FAR="{\"action\":\"teleport\",\"ticks\":4,\"center_x\":1874999,\"center_z\":-1874999,\"expect\":\"moved\"}";
    static Info info(long sid){Info i=checked(nativeStreamingInfo(sid),sid);check(i!=null,"actual checked Info");return i;}
    static final class Trace {
        final List<long[]> nativeVectors=new ArrayList<>();final List<Long> pixelDigests=new ArrayList<>();
        void step(long sid){
            long[] raw=nativeStreamingInfo(sid);check(checked(raw,sid)!=null,"trace actual strict status");raw=raw.clone();raw[1]=raw[2]=0; // exclude only native handle/generation from cross-session equality
            nativeVectors.add(raw);pixelDigests.add(pixelDigest());
        }
    }
    static final class Fixture implements AutoCloseable {
        final long sid;final BenchmarkRunner runner;final BenchmarkRunner.Scope scope;boolean egl,gl;
        final Trace trace=new Trace();
        Fixture(BenchmarkPlan p){
            runner=new BenchmarkRunner(p);sid=nativeStreamingOpen(SEED,INITIAL_X,INITIAL_Z);check(sid>0,"open actual original");
            check(nativeStreamingOpen(SEED,INITIAL_X,INITIAL_Z)==BUSY,"exclusive CPU owner");
            Info initial=info(sid);check(create(0),"actual GLES pbuffer");egl=true;
            check(nativeStreamingRendererCreate(sid,1)==OK,"actual GLES renderer");gl=true;
            check(nativeStreamingFrame(sid,1,0,0,0,0,0,160,120)==OK,"actual zero dt warmup");actualFrames++;
            Info warmed=info(sid);scope=new BenchmarkRunner.Scope(sid,1,160,120,0);
            check(runner.start(scope,TARGET,initial,warmed,now()),"exact initial pose and actual warmup");
        }
        long prepare(){long t=runner.prepare(scope,now());check(t>0,"prepare "+runner.reason());return t;}
        /** Exact parameter capture before authorize on actual EGL GL thread. */
        boolean next(){
            long t=prepare();BenchmarkRunner.Phase phase=runner.phase(t);BenchmarkPlan.Step s=runner.instruction(t);check(phase!=null&&s!=null,"actual instruction");
            if(phase==BenchmarkRunner.Phase.MOVE){
                int x=runner.moveX(t),z=runner.moveZ(t),mode=runner.moveMode(t);Info before=info(sid);
                check(runner.authorize(scope,t,before,now()),"actual move authorize "+runner.reason());
                int code=nativeStreamingMove(sid,scope.generation,x,z,mode);actualMoves++;
                return runner.completeMove(scope,t,code,info(sid),now());
            }
            if(phase==BenchmarkRunner.Phase.FRAME){
                check(runner.authorize(scope,t,null,now()),"actual frame authorize");
                int code=nativeStreamingFrame(sid,scope.generation,BenchmarkRunner.FIXED_DT,s.strafe(),s.forward(),s.yaw(),s.pitch(),scope.width,scope.height);actualFrames++;
                return runner.completeFrame(scope,t,code,now());
            }
            check(runner.authorize(scope,t,null,now()),"actual verify authorize");Info actual=info(sid);
            boolean result=runner.completeVerify(scope,t,actual,now());
            if(result)trace.step(sid);return result;
        }
        Trace finish(){
            while(runner.state()==BenchmarkRunner.Terminal.RUNNING)check(next(),"actual replay step "+runner.reason());
            BenchmarkRunner.Report r=runner.report();check(r!=null&&r.valid&&r.completedTicks==r.plan.totalTicks&&r.verifiedSteps==r.plan.size(),"actual verified PASS");
            check(info(sid).frames==1+r.plan.totalTicks&&trace.pixelDigests.size()==r.plan.size(),"actual no skipped frames");
            check(r.result(3).moveStatus==OK&&r.result(4).moveStatus==MOVE_REFUSED&&r.result(5).moveStatus==OK,"actual moved/refused/far telemetry");
            check(BenchmarkReport.json(r).contains("\"report_valid\": true"),"valid local report");
            return trace;
        }
        void invalid(BenchmarkRunner.Failure reason){
            BenchmarkRunner.Report r=runner.report();check(r!=null&&!r.valid&&r.reason==reason&&r.resultCount()==0,"actual invalid "+runner.reason());
            String json=BenchmarkReport.json(r);check(!json.contains("elapsed_wall_ns")&&!json.contains("\"steps\""),"invalid report no metrics");
            check(runner.prepare(scope,now())==0,"no more dispatch");
        }
        @Override public void close(){
            if(gl){check(nativeStreamingRelease(sid,1)==OK,"exact actual owner release");gl=false;}
            check(info(sid).generation==0&&nativeStreamingClose(sid)==OK&&nativeStreamingInfo(sid)==null,"exact CPU close");
            if(egl){check(destroy(0),"actual context destroyed");egl=false;}
        }
    }
    public static void main(String[] args){
        BenchmarkPlan p=plan(IDLE+","+WALK+","+LOOK+","+east("moved")+","+east("refused")+","+FAR+","+IDLE);
        Trace a,b;
        try(Fixture f=new Fixture(p)){a=f.finish();}
        try(Fixture f=new Fixture(p)){b=f.finish();}
        check(a.nativeVectors.size()==b.nativeVectors.size()&&a.pixelDigests.equals(b.pixelDigests),"all per-step pixel digests exact");
        for(int i=0;i<a.nativeVectors.size();i++){
            long[] x=a.nativeVectors.get(i),y=b.nativeVectors.get(i);
            for(int k=0;k<x.length;k++)check(x[k]==y[k],"deterministic actual native vector step "+i+" index "+k);
        }
        // Cancel before actual dispatch: no native frame called.
        try(Fixture f=new Fixture(plan(IDLE))){
            long t=f.prepare();f.runner.scopeChanged(new BenchmarkRunner.Scope(f.sid,1,160,120,0));
            check(!f.runner.authorize(f.scope,t,null,now())&&info(f.sid).frames==1,"same numeric new scope refused before native");f.invalid(BenchmarkRunner.Failure.INTERRUPTED);
        }
        // Authorized exact call can finish after focus loss; no result/timing presented.
        try(Fixture f=new Fixture(plan(IDLE))){
            long t=f.prepare();check(f.runner.authorize(f.scope,t,null,now()),"authorize then interrupt");f.runner.cancel(f.scope);
            int status=nativeStreamingFrame(f.sid,1,BenchmarkRunner.FIXED_DT,0,0,0,0,160,120);actualFrames++;
            check(status==OK&&!f.runner.completeFrame(f.scope,t,status,now())&&info(f.sid).frames==2,"actual late frame ignored, no rollback promise");f.invalid(BenchmarkRunner.Failure.INTERRUPTED);
        }
        // Actual foreign EGL context fails native status, no fabricated completed frame.
        try(Fixture f=new Fixture(plan(IDLE))){
            long t=f.prepare();check(f.runner.authorize(f.scope,t,null,now()),"foreign context attempt");check(create(1),"foreign actual pbuffer");
            int status=nativeStreamingFrame(f.sid,1,BenchmarkRunner.FIXED_DT,0,0,0,0,160,120);actualFrames++;
            check(status==STALE_CONTEXT&&!f.runner.completeFrame(f.scope,t,status,now()),"native rejected foreign context");f.invalid(BenchmarkRunner.Failure.NATIVE_STATUS);
            check(makeCurrent(0)&&destroy(1)&&info(f.sid).frames==1,"restore exact owner, no false frame");
        }
        // Expected moved but actual second east shift refused; no partial verified step metrics.
        try(Fixture f=new Fixture(plan(east("moved")+","+east("moved")))){
            while(f.runner.state()==BenchmarkRunner.Terminal.RUNNING)f.next();
            f.invalid(BenchmarkRunner.Failure.NATIVE_STATUS);check(f.runner.report().verifiedSteps==1,"first real step verified but timings suppressed");
        }
        System.out.println("PASS "+checks+" actual canonical combined JDK/JNI/EGL replay/status/retirement assertions; "+actualFrames+" native frame calls incl warmups/foreign rejection, "+actualMoves+" window calls");
        System.out.println("Two fresh sessions exact "+a.nativeVectors.size()+" native status vectors (all 33 nonhandle fields each), exact per-step rendered pixel digests "+a.pixelDigests);
        System.out.println("Actual native KeepPose moved/refused, far signed teleport, scope cancellation before/after authorization, actual foreign context rejection and unexpected status invalidate. Host evidence only; no performance timing, Android install or device/presentation claim.");
    }
}
