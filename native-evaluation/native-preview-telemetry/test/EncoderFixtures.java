package io.opencore.voxelpreview;
import java.util.ArrayList;

/** Synthetic local-only actual Java encoder output, never phone evidence. */
final class EncoderFixtures {
    public static void main(String[] args){
        if(args.length!=1)throw new AssertionError();
        if(args[0].equals("max")){
            var steps=new ArrayList<String>();
            for(int i=0;i<96;i++)steps.add("{\"action\":\"idle\",\"ticks\":47}");
            for(int i=0;i<32;i++){
                String x=BenchmarkPlanTest.teleport(i%2==0?10:-10,0);
                int ticks=i<16?47:46;
                steps.add(x.replace("\"ticks\":2","\"ticks\":"+ticks));
            }
            var p=BenchmarkPlanTest.plan(String.join(",",steps));
            if(p.size()!=128||p.totalTicks!=6000||p.moveCount!=32)throw new AssertionError();
            System.out.print(BenchmarkReport.json(new BenchmarkPlanTest.Fixture(p).finish()));
        }else if(args[0].equals("prescope")){
            var p=BenchmarkPlanTest.plan(BenchmarkPlanTest.IDLE);
            var r=new BenchmarkRunner(p);
            if(r.start(null,BenchmarkPlanTest.TARGET,null,null,0))throw new AssertionError();
            System.out.print(BenchmarkReport.json(r.report()));
        }else throw new AssertionError();
    }
}
