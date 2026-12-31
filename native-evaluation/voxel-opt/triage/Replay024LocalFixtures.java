package io.opencore.voxelpreview;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import static io.opencore.voxelpreview.StreamingNativeContract.*;

/** Exact prospective local-only 0.24 Java types, authored fake native fixture
 * only. No Android device, no network or production source modification. */
final class Replay024LocalFixtures {
    static final BenchmarkPlan.RuntimeTarget TARGET=new BenchmarkPlan.RuntimeTarget("0.24.0",BenchmarkPlan.NATIVE_VARIANT,1);
    static BenchmarkPlan plan(String steps){
        String s="{\"schema_version\":1,\"app_version\":\"0.24.0\",\"native_variant\":\"streaming_section_cache_gles3\",\"native_contract\":1,\"steps\":["+steps+"]}";
        return BenchmarkPlan.parse(s.getBytes(StandardCharsets.US_ASCII),TARGET);
    }
    static BenchmarkPlan small(){return plan("{\"action\":\"idle\",\"ticks\":2},{\"action\":\"teleport\",\"ticks\":2,\"center_x\":0,\"center_z\":0,\"expect\":\"moved\"}");}
    static BenchmarkPlan max(){
        var steps=new ArrayList<String>();
        for(int i=0;i<96;i++)steps.add("{\"action\":\"idle\",\"ticks\":47}");
        for(int i=0;i<32;i++)steps.add("{\"action\":\"teleport\",\"ticks\":"+(i<16?47:46)+",\"center_x\":"+(i%2==0?10:-10)+",\"center_z\":0,\"expect\":\"moved\"}");
        var p=plan(String.join(",",steps));
        check(p.size()==128&&p.totalTicks==6000&&p.moveCount==32);return p;
    }
    static void check(boolean ok){if(!ok)throw new AssertionError("staged replay fixture");}
    static void emit(BenchmarkRunner.Report r){
        check(r!=null&&r.plan.appVersion.equals("0.24.0"));System.out.print(BenchmarkReport.json(r));
    }
    public static void main(String[] args){
        check(args.length==1);String mode=args[0];
        if(mode.startsWith("prescope-")){
            var p=small();var r=new BenchmarkRunner(p);
            var reason=BenchmarkRunner.Failure.valueOf(mode.substring(9).toUpperCase(java.util.Locale.ROOT));
            if(reason==BenchmarkRunner.Failure.CLOCK)check(!r.start(null,TARGET,null,null,-1));
            else r.abortSetup(reason);
            var report=r.report();check(report!=null&&!report.valid&&report.reason==reason&&report.callbackTarget<0&&report.completedTicks==0&&report.verifiedSteps==0);
            emit(report);return;
        }
        var p=mode.equals("max")?max():small();
        var api=new BenchmarkAndroidContractTest.Fake();
        var clock=new BenchmarkAndroidContractTest.TClock();
        var s=new BenchmarkSession(api,p,TARGET,clock);
        check(s.openWorker()==OK&&s.createGl()&&s.resize(160,120,30));s.foreground(true);
        check(s.drawGl()&&s.runner.state()==BenchmarkRunner.Terminal.RUNNING);
        if(mode.equals("partial")){
            check(s.drawGl());s.cancel(BenchmarkRunner.Failure.INTERRUPTED);
            check(s.runner.report()!=null&&!s.runner.report().valid&&s.runner.report().completedTicks==1);
        }else{
            int n=0;while(!s.closing()&&n++<7000)s.drawGl();
            check(s.runner.report()!=null&&s.runner.report().valid&&s.runner.report().completedTicks==p.totalTicks);
        }
        emit(s.runner.report());
        check(s.releaseGl()&&s.closeWorker());
    }
}
