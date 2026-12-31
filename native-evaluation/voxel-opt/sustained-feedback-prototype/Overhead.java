package io.opencore.voxelpreview;

import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import io.opencore.voxelpreview.SustainedTiming.*;

/** Paired synthetic host loop CPU/wall, same inputs as existing bounded timing window. */
final class Overhead {
    static final int FRAMES=28800, REPEATS=32;
    static final long START=1_000_000_000L,DT=4_166_666L,END=START+120_000_000_000L;
    static final Scope SCOPE=new Scope(Storage.LEGACY_VXL1,Renderer.ORIGINAL_BASELINE,1920,1080,0);
    static final ThreadMXBean TIMER=ManagementFactory.getThreadMXBean();
    static final com.sun.management.ThreadMXBean ALLOC=(TIMER instanceof com.sun.management.ThreadMXBean)?(com.sun.management.ThreadMXBean)TIMER:null;
    static volatile long sink;
    static final class Arm {
        final FrameTiming legacy=new FrameTiming();
        final SustainedTiming sustained=new SustainedTiming();
        long run(boolean add){
            long sum=0;
            for(int repeat=0;repeat<REPEATS;repeat++){
                legacy.reset();if(add&&!sustained.start(START,1,SCOPE,120))throw new AssertionError("start");
                for(int i=0;i<FRAMES;i++){
                    long now=START+i*DT;boolean sampled=legacy.begin(now);
                    long wall=0,cpu=0;
                    if(sampled){wall=50_000L+((i*7919L)&0x1fffff);cpu=wall/2;legacy.complete(wall,cpu);}
                    if(add)sustained.successfulCallback(now,1,sampled,wall,cpu);
                }
                FrameTiming.Snapshot snapshot=legacy.snapshot(false,1920,1080,0);
                if(snapshot.wall.count!=128)throw new AssertionError("existing window");
                sum+=snapshot.wall.p99;
                if(add){
                    sustained.stop(END,1);Result r=sustained.result();
                    if(!r.valid||r.wall.count!=FRAMES/4||r.cpu.count!=r.wall.count||r.interval.count!=r.wall.count)throw new AssertionError("sustained window");
                    sum+=r.wall.p99High+r.interval.p95Low;
                }
            }
            sink=sum;return sum;
        }
    }
    static long cpu(){return TIMER.isCurrentThreadCpuTimeSupported()?TIMER.getCurrentThreadCpuTime():-1;}
    static long allocated(){return ALLOC!=null&&ALLOC.isThreadAllocatedMemorySupported()?ALLOC.getThreadAllocatedBytes(Thread.currentThread().getId()):-1;}
    static long[] one(Arm arm,boolean add){
        long a=allocated(),c=cpu(),w=System.nanoTime();arm.run(add);long wall=System.nanoTime()-w;
        long endCpu=cpu(),endAlloc=allocated();return new long[]{wall,c<0||endCpu<c?-1:endCpu-c,a<0||endAlloc<a?-1:endAlloc-a};
    }
    public static void main(String[] args){
        Arm arm=new Arm();
        for(int i=0;i<12;i++){arm.run(false);arm.run(true);}
        System.out.println("pair,order,callbacks,a_wall_ns,b_wall_ns,a_cpu_ns,b_cpu_ns,a_alloc_bytes,b_alloc_bytes");
        for(int pair=0;pair<24;pair++){
            long[] a,b;
            if((pair&1)==0){a=one(arm,false);b=one(arm,true);}else{b=one(arm,true);a=one(arm,false);}
            System.out.printf("%d,%s,%d,%d,%d,%d,%d,%d,%d%n",pair,(pair&1)==0?"AB":"BA",FRAMES*REPEATS,a[0],b[0],a[1],b[1],a[2],b[2]);
        }
    }
}
