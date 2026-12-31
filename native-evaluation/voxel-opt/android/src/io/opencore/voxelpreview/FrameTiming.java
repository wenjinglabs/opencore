package io.opencore.voxelpreview;

import java.util.Arrays;
import java.util.Locale;

/** GL-thread-owned bounded sampled timing window; no per-callback object allocation. */
final class FrameTiming {
    static final int CAPACITY=128, STRIDE=4, MIN_SAMPLES=8;
    private final long[] wall=new long[CAPACITY], cpu=new long[CAPACITY], interval=new long[CAPACITY];
    private final long[] scratch=new long[CAPACITY];
    private int next, size, callback;
    private long previousStart, pendingInterval;
    private boolean sampled;

    void reset(){
        next=size=callback=0;previousStart=pendingInterval=0;sampled=false;
    }
    /** Called before work for each eligible consecutive GL callback. */
    boolean begin(long now){
        pendingInterval=previousStart>0?now-previousStart:0;
        previousStart=now;
        callback=(callback+1)%STRIDE;
        sampled=callback==0&&pendingInterval>0;
        return sampled;
    }
    /** Called only after successful work in the same uninterrupted render window. */
    void complete(long wallNs,long cpuNs){
        if(!sampled)return;
        sampled=false;
        if(wallNs<=0||pendingInterval<=0)return;
        wall[next]=wallNs;
        cpu[next]=cpuNs>0?cpuNs:-1; // Unsupported/quantized-zero CPU timer unavailable, not fake zero.
        interval[next]=pendingInterval;
        next=(next+1)%CAPACITY;
        if(size<CAPACITY)size++;
    }
    int size(){return size;}

    static final class Quantiles {
        final int count;
        final long p50,p95,p99;
        Quantiles(int count,long p50,long p95,long p99){this.count=count;this.p50=p50;this.p95=p95;this.p99=p99;}
        boolean ready(){return count>=MIN_SAMPLES;}
        String display(){
            if(!ready())return count==0?"不可用/待采样":"累积中（"+count+"）";
            return String.format(Locale.ROOT,"%.2f/%.2f/%.2f",p50/1e6,p95/1e6,p99/1e6);
        }
    }
    static final class Snapshot {
        final Quantiles wall,cpu,interval;
        final boolean packed;
        final int width,height,callbackTarget;
        Snapshot(Quantiles wall,Quantiles cpu,Quantiles interval,boolean packed,int width,int height,int callbackTarget){
            this.wall=wall;this.cpu=cpu;this.interval=interval;this.packed=packed;this.width=width;this.height=height;
            this.callbackTarget=callbackTarget;
        }
        String display(){
            return "回调采样 "+wall.count+"/"+CAPACITY+" · "+(callbackTarget==0?"连续":callbackTarget+"Hz请求目标")
                +"（每4次取1；P50/95/99 ms）"
                +"\n工作墙钟 "+wall.display()+"\nGL CPU "+cpu.display()
                +"\n相邻回调间隔 "+interval.display()+"（非呈现 FPS）";
        }
    }
    private Quantiles summarize(long[] values){
        int count=0;
        for(int i=0;i<size;i++)if(values[i]>0)scratch[count++]=values[i];
        if(count<MIN_SAMPLES)return new Quantiles(count,-1,-1,-1);
        Arrays.sort(scratch,0,count);
        return new Quantiles(count,rank(count,50),rank(count,95),rank(count,99));
    }
    private long rank(int n,int percentile){return scratch[(percentile*n+99)/100-1];}
    Snapshot snapshot(boolean packed,int width,int height){
        return snapshot(packed,width,height,0);
    }
    Snapshot snapshot(boolean packed,int width,int height,int callbackTarget){
        return new Snapshot(summarize(wall),summarize(cpu),summarize(interval),packed,width,height,CallbackPacer.normalize(callbackTarget));
    }
}
