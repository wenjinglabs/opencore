package io.opencore.voxelpreview;
import java.util.*;
import java.nio.charset.StandardCharsets;
import static io.opencore.voxelpreview.StreamingNativeContract.*;
import static io.opencore.voxelpreview.StreamingPreviewActivity.*;
import static io.opencore.voxelpreview.StreamingHostEgl.*;

/** Tests actual Android-shaped session adapter with canonical native host DSO, not Android install. */
final class BenchmarkAndroidActualHostTest {
    static int checks;
    static final long origin=System.nanoTime();
    static final BenchmarkPlan.RuntimeTarget TARGET=new BenchmarkPlan.RuntimeTarget("0.17.0",BenchmarkPlan.NATIVE_VARIANT,1);
    static final BenchmarkPlan PLAN=BenchmarkPlan.parse(("{\"schema_version\":1,\"app_version\":\"0.17.0\",\"native_variant\":\"streaming_section_cache_gles3\",\"native_contract\":1,\"steps\":["+
        "{\"action\":\"idle\",\"ticks\":3},{\"action\":\"walk\",\"ticks\":8,\"strafe_percent\":0,\"forward_percent\":60},{\"action\":\"look\",\"ticks\":6,\"yaw_millirad\":25,\"pitch_millirad\":-15},"+
        "{\"action\":\"shift\",\"ticks\":2,\"dx\":1,\"dz\":0,\"expect\":\"moved\"},{\"action\":\"shift\",\"ticks\":2,\"dx\":1,\"dz\":0,\"expect\":\"refused\"},{\"action\":\"teleport\",\"ticks\":4,\"center_x\":1874999,\"center_z\":-1874999,\"expect\":\"moved\"},{\"action\":\"idle\",\"ticks\":3}]}").getBytes(StandardCharsets.US_ASCII),TARGET);
    static void check(boolean b){if(!b)throw new AssertionError("actual android adapter "+checks);checks++;}
    static final Api API=new Api(){
        public long open(int seed,int x,int z){check(seed==2027&&x==-1&&z==-1);return nativeStreamingOpen(seed,x,z);}
        public int rendererCreate(long s,long g){return nativeStreamingRendererCreate(s,g);}
        public int frame(long s,long g,float dt,float x,float z,float yaw,float pitch,int w,int h){return nativeStreamingFrame(s,g,dt,x,z,yaw,pitch,w,h);}
        public int move(long s,long g,int x,int z,int mode){return nativeStreamingMove(s,g,x,z,mode);}
        public long[] info(long s){return nativeStreamingInfo(s);}
        public int release(long s,long g){return nativeStreamingRelease(s,g);}
        public int abandon(long s,long g){return nativeStreamingAbandon(s,g);}
        public int close(long s){return nativeStreamingClose(s);}
    };
    static BenchmarkSession open(){BenchmarkSession s=new BenchmarkSession(API,PLAN,TARGET,()->1+System.nanoTime()-origin);check(s.openWorker()==OK&&create(0)&&s.createGl()&&s.resize(160,120,0));s.foreground(true);return s;}
    static List<Long> run(){BenchmarkSession s=open();long sid=s.session();List<Long> digests=new ArrayList<>();int prev=0,iterations=0;
        while(!s.closing()&&iterations++<100){s.drawGl();int done=s.runner.verifiedSteps();if(done>prev){check(done==prev+1);digests.add(pixelDigest());prev=done;}}
        check(s.runner.report()!=null&&s.runner.report().valid&&s.runner.report().completedTicks==PLAN.totalTicks&&digests.size()==PLAN.size());
        check(!s.closeWorker()&&s.releaseGl()&&s.closeWorker()&&nativeStreamingInfo(sid)==null&&destroy(0));return digests;
    }
    public static void main(String[] args){
        List<Long> a=run(),b=run();check(a.equals(b));
        BenchmarkSession s=open();check(s.drawGl()&&s.runner.state()==BenchmarkRunner.Terminal.RUNNING);long sid=s.session();s.foreground(false);check(!s.drawGl()&&!s.runner.report().valid&&nativeStreamingInfo(sid)[14]==1);check(s.releaseGl()&&s.closeWorker()&&destroy(0));
        s=open();check(s.drawGl());sid=s.session();s.cancel(BenchmarkRunner.Failure.INTERRUPTED);check(destroy(0));s.knownStopped();check(s.closeWorker()&&nativeStreamingInfo(sid)==null);
        s=open();check(s.drawGl());sid=s.session();check(!s.resize(161,120,0)&&!s.runner.report().valid&&s.releaseGl()&&s.closeWorker()&&destroy(0));
        System.out.println("PASS "+checks+" actual canonical JNI/EGL Android-shaped BenchmarkSession assertions, two fresh exact pixel traces "+a+"; focus/resize/known-retired loss cleanup verified. No Android device or timing claim.");
    }
}
