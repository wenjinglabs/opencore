package io.opencore.voxelpreview;
import java.util.*;
import java.nio.file.*;
import static io.opencore.voxelpreview.StreamingNativeContract.*;
import static io.opencore.voxelpreview.StreamingPreviewActivity.*;
import static io.opencore.voxelpreview.StreamingHostEgl.*;
final class CorpusTest {
    static BenchmarkPlan.RuntimeTarget TARGET;
    static int checks;
    static void check(boolean b){checks++;if(!b)throw new AssertionError("corpus "+checks);}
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
    static List<Long> run(BenchmarkPlan plan){
        long origin=System.nanoTime();
        BenchmarkSession s=new BenchmarkSession(API,plan,TARGET,()->1+System.nanoTime()-origin);
        check(s.openWorker()==OK&&create(0)&&s.createGl()&&s.resize(160,120,0));s.foreground(true);
        long sid=s.session();List<Long> digests=new ArrayList<>();int prev=0,iterations=0;
        while(!s.closing()&&iterations++<plan.totalTicks+plan.size()*3+8){
            s.drawGl();int done=s.runner.verifiedSteps();
            if(done>prev){check(done==prev+1);digests.add(pixelDigest());prev=done;}
        }
        BenchmarkRunner.Report report=s.runner.report();
        check(report!=null&&report.valid&&report.completedTicks==plan.totalTicks&&digests.size()==plan.size());
        check(!s.closeWorker()&&s.releaseGl()&&s.closeWorker()&&nativeStreamingInfo(sid)==null&&destroy(0));return digests;
    }
    public static void main(String[] args)throws Exception{
        check(args.length>=2&&(args[0].equals("0.18.0")||args[0].equals("0.19.0")||args[0].equals("0.20.0")));
        TARGET=new BenchmarkPlan.RuntimeTarget(args[0],BenchmarkPlan.NATIVE_VARIANT,1);
        for(String arg:Arrays.copyOfRange(args,1,args.length)){
            BenchmarkPlan plan=BenchmarkPlan.parse(Files.readAllBytes(Paths.get(arg)),TARGET);
            List<Long>a=run(plan),b=run(plan);check(a.equals(b));
            System.out.println(Paths.get(arg).getFileName()+",ticks="+plan.totalTicks+",steps="+plan.size()+",two_exact_step_pixel_traces="+a);
        }
        System.out.println("PASS "+checks+" actual corpus session checks; host only");
    }
}
