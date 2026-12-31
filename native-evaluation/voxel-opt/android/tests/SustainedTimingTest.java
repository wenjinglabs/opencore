package io.opencore.voxelpreview;
import java.util.*;
import io.opencore.voxelpreview.SustainedTiming.*;

final class SustainedTimingTest {
    static int checks;
    static void check(boolean okay){if(!okay)throw new AssertionError("check "+checks);checks++;}
    static long S=SustainedTiming.SECOND,START=7*S;static final long EPOCH=13;
    static final Scope LEGACY=new Scope(Storage.LEGACY_VXL1,Renderer.ORIGINAL_BASELINE,1920,1080,0);
    static final Scope TYPED=new Scope(Storage.TYPED_VXS2,Renderer.TYPED_BASELINE,1280,720,30);
    static void bounds(long v){
        int i=Histogram.index(v);check(i>=0&&i<SustainedTiming.BINS);
        long low=Histogram.low(i),high=Histogram.high(i);
        check(low<=v&&v<=high);
        check((high-low)*16<=low);
    }
    static void quantile(Metric m,long[] values){
        Arrays.sort(values);check(m.count==values.length&&m.min==values[0]&&m.max==values[values.length-1]);
        if(values.length<SustainedTiming.MIN_SAMPLES){check(!m.ready()&&m.p50Low==-1&&m.p50High==-1);return;}
        check(m.ready());
        long q50=values[(values.length*50+99)/100-1],q95=values[(values.length*95+99)/100-1],q99=values[(values.length*99+99)/100-1];
        check(m.p50Low<=q50&&q50<=m.p50High&&m.p95Low<=q95&&q95<=m.p95High&&m.p99Low<=q99&&q99<=m.p99High);
        check(m.min<=m.p50Low&&m.p50High<=m.max&&m.p50Low<=m.p95Low&&m.p95Low<=m.p99Low&&m.p50High<=m.p95High&&m.p95High<=m.p99High);
    }
    static SustainedTiming begin(int target){SustainedTiming r=new SustainedTiming();check(r.start(START,EPOCH,LEGACY,target));return r;}
    static void emit(SustainedTiming r,int millis,boolean cpu){
        for(int i=1;i<=millis/10;i++)r.successfulCallback(START+i*10_000_000L,EPOCH,i%4==0,1_000_000,cpu?500_000:-1);
    }
    static void invalid(Result r,Reason reason){check(r!=null&&!r.valid&&r.reason==reason&&r.wall==null&&r.cpu==null&&r.interval==null&&r.successfulCallbacks==0&&r.endFromLastCallbackStartNs==-1);}
    static void timing(){
        for(int target:new int[]{30,60,120}){
            SustainedTiming r=begin(target);check(!r.start(START,EPOCH,TYPED,30));
            emit(r,(target*1000)-10,true);
            r.successfulCallback(START+target*S,EPOCH,false,0,0);
            Result out=r.result();check(!r.running()&&out.valid&&out.reason==Reason.TARGET_REACHED&&out.elapsedNs==target*S&&out.scope==LEGACY);
            check(out.successfulCallbacks==target*100-1&&out.wall.count==(target*100-1)/4&&out.cpu.count==out.wall.count&&out.interval.count==out.wall.count);
            check(out.wall.min==1_000_000&&out.wall.max==1_000_000&&out.cpu.min==500_000&&out.interval.min==10_000_000);
            check(out.firstCallbackStartOffsetNs==10_000_000&&out.endFromLastCallbackStartNs==10_000_000&&out.maxObservedStartGapNs==10_000_000);
            r.stop(START+target*S,EPOCH);check(r.result()==out); // no mutation after terminal
            check(r.start(START+200*S,EPOCH,TYPED,30)&&r.result()==null);
        }
        SustainedTiming early=begin(120);emit(early,29_990,true);early.stop(START+29*S,EPOCH);invalid(early.result(),Reason.INVALID_CLOCK);
        early=begin(120);emit(early,2000,true);early.stop(START+29*S,EPOCH);invalid(early.result(),Reason.TOO_SHORT);
        early=begin(120);emit(early,30_000,false);early.stop(START+30*S,EPOCH);Result stopped=early.result();
        check(stopped.valid&&stopped.reason==Reason.USER_STOPPED&&stopped.elapsedNs==30*S&&stopped.cpu.count==0&&stopped.cpu.min==-1&&stopped.cpu.p99High==-1);
        SustainedTiming omitted=begin(30);emit(omitted,29_900,true);
        omitted.successfulCallback(START+30*S-1,EPOCH,true,2,-1);
        Result boundary=omitted.result();check(boundary.valid&&boundary.reason==Reason.TARGET_REACHED&&boundary.elapsedNs==30*S&&boundary.boundarySamplesOmitted==1&&boundary.endFromLastCallbackStartNs==1);
        check(boundary.wall.count==29_900/10/4&&boundary.wall.max==1_000_000&&boundary.completionEvidenceLatenessNs==1);
        SustainedTiming delayed=begin(30);emit(delayed,29_000,true);delayed.successfulCallback(START+33*S,EPOCH,false,0,0);
        check(delayed.result().valid&&delayed.result().elapsedNs==30*S&&delayed.result().completionEvidenceLatenessNs==3*S&&delayed.result().endFromLastCallbackStartNs==S);
        SustainedTiming first=begin(30);first.successfulCallback(START,EPOCH,true,20,1);check(first.running());
        emit(first,10_000,true);first.stop(START+30*S,EPOCH);check(first.result().valid&&first.result().noPreviousSampleOmitted==1);
        SustainedTiming sparse=begin(30);
        for(int i=0;i<100;i++)sparse.successfulCallback(START+10*S+i*100_000_000L,EPOCH,i%4==0,500,-1);
        sparse.stop(START+30*S,EPOCH);check(sparse.result().valid&&sparse.result().firstCallbackStartOffsetNs==10*S&&sparse.result().endFromLastCallbackStartNs==10*S+100_000_000L);
        SustainedTiming poor=begin(30);poor.successfulCallback(START+1,EPOCH,false,0,0);poor.stop(START+30*S,EPOCH);invalid(poor.result(),Reason.INSUFFICIENT_SAMPLES);
        for(Reason reason:new Reason[]{Reason.SCOPE_CHANGED,Reason.FOCUS_LOST,Reason.FRAME_FAILED,Reason.INTERRUPTED}){
            SustainedTiming r=begin(30);emit(r,20_000,true);r.interrupt(START+31*S,reason);invalid(r.result(),reason);
        }
        SustainedTiming wrong=begin(30);emit(wrong,10_000,true);wrong.successfulCallback(START+31*S,EPOCH+1,true,5,3);invalid(wrong.result(),Reason.SCOPE_CHANGED);
        wrong=begin(30);wrong.stop(START+31*S,EPOCH+1);invalid(wrong.result(),Reason.SCOPE_CHANGED);
        wrong=begin(30);wrong.successfulCallback(START-1,EPOCH,true,5,3);invalid(wrong.result(),Reason.INVALID_CLOCK);check(wrong.result().elapsedNs==-1);
        wrong=begin(30);wrong.successfulCallback(START,EPOCH,false,0,0);wrong.successfulCallback(START,EPOCH,true,5,3);invalid(wrong.result(),Reason.INVALID_CLOCK);
        for(long wall:new long[]{-1,0,SustainedTiming.MAX_NS+1,Long.MAX_VALUE}){
            wrong=begin(30);wrong.successfulCallback(START+1,EPOCH,false,0,0);wrong.successfulCallback(START+2,EPOCH,true,wall,1);invalid(wrong.result(),Reason.INVALID_SAMPLE);
        }
        for(long cpu:new long[]{-2,Long.MIN_VALUE,SustainedTiming.MAX_NS+1,Long.MAX_VALUE}){wrong=begin(30);wrong.successfulCallback(START+1,EPOCH,true,1,cpu);invalid(wrong.result(),Reason.INVALID_SAMPLE);}
        SustainedTiming nearOverflow=new SustainedTiming();check(!nearOverflow.start(Long.MAX_VALUE-1,0,LEGACY,30));
        check(!nearOverflow.start(1,-1,LEGACY,30)&&!nearOverflow.start(1,0,LEGACY,31)&&!nearOverflow.start(0,0,LEGACY,30));
        check(nearOverflow.start(Long.MAX_VALUE-30*S,0,LEGACY,30));nearOverflow.stop(Long.MAX_VALUE,0);invalid(nearOverflow.result(),Reason.INSUFFICIENT_SAMPLES);
        // Sample cap terminates invalidly without integer wrap; 1 ns synthetic starts are not a real device.
        SustainedTiming cap=begin(30);
        for(int i=1;i<=SustainedTiming.MAX_SAMPLES+2;i++)cap.successfulCallback(START+i,EPOCH,true,1,1);
        invalid(cap.result(),Reason.LIMIT);
        for(Renderer renderer:Renderer.values())for(Storage storage:Storage.values())for(int hz:new int[]{0,30,60,120}){
            boolean good=(storage==Storage.LEGACY_VXL1&&(renderer==Renderer.ORIGINAL_BASELINE||renderer==Renderer.PACKED_EXPERIMENTAL)||storage==Storage.TYPED_VXS2&&renderer==Renderer.TYPED_BASELINE||storage==Storage.FINITE_NWP1&&renderer==Renderer.FINITE_BASELINE)&&(hz==0||hz==30||hz==60);
            try{new Scope(storage,renderer,1,32768,hz);check(good);}catch(IllegalArgumentException e){check(!good);}
        }
    }
    static void resources(){
        ResourceWindow w=new ResourceWindow();Object a=new Object(),b=new Object(),c=new Object();
        check(w.begin(a,START,START+120*S,false)&&w.request(a,START)==null&&w.close(a,true,START+120*S)==null);
        check(w.begin(a,START,START+120*S,true)&&!w.begin(b,START,START+30*S,true));
        ResourceWindow.Ticket first=w.request(a,START);check(first!=null&&w.request(a,START+10*S)==null);
        check(!w.complete(null,START,0,1));check(w.complete(first,START+S,0,100));
        check(w.request(a,START+10*S-1)==null);ResourceWindow.Ticket second=w.request(a,START+10*S);check(second!=null);
        check(!w.complete(first,START+11*S,6,999));check(w.complete(second,START+11*S,5,200));
        ResourceWindow.Ticket late=w.request(a,START+20*S);check(late!=null);
        ResourceWindow.Summary out=w.close(a,true,START+120*S);check(out.requested==3&&out.thermalCount==2&&out.pssCount==2&&out.maxObservedThermal==5&&out.maxObservedPssKiB==200);
        check(w.begin(b,START+30*S,START+60*S,true)&&w.request(b,START+30*S)==null);
        check(!w.complete(late,START+31*S,6,999));
        ResourceWindow.Ticket fresh=w.request(b,START+31*S);check(fresh!=null);
        check(w.complete(fresh,START+32*S,9,Long.MAX_VALUE)); // invalid readings unavailable, not zero
        out=w.close(b,true,START+60*S);check(out.requested==1&&out.thermalCount==0&&out.pssCount==0&&out.maxObservedThermal==-1&&out.maxObservedPssKiB==-1);
        check(w.begin(c,START,START+120*S,true));
        for(int i=0;i<12;i++){ResourceWindow.Ticket t=w.request(c,START+10*S*i);check(t!=null&&w.complete(t,START+10*S*i,6,100));}
        check(w.request(c,START+120*S)==null);out=w.close(c,true,START+120*S);check(out.requested==12&&out.thermalCount==12&&out.pssCount==12);
        check(w.begin(a,START,START+30*S,true));ResourceWindow.Ticket reused=w.request(a,START);check(reused!=null);check(w.close(a,false,START+1)==null);
        check(w.begin(a,START+S,START+31*S,true)); // same caller identity, distinct internal run generation
        check(!w.complete(reused,START+2*S,6,100));ResourceWindow.Ticket current=w.request(a,START+2*S);check(current!=null);
        check(w.complete(current,START+2*S,1,20));out=w.close(a,true,START+31*S);check(out.requested==1&&out.thermalCount==1&&out.maxObservedThermal==1);
        // Worker completion and new request can race GL-recorded early stop. Exclude both after actual end.
        check(w.begin(c,START,START+120*S,true));
        long[] requestOffsets={0,10,20,35,45},completionOffsets={0,10,35,35,45};
        for(int i=0;i<5;i++){
            ResourceWindow.Ticket t=w.request(c,START+requestOffsets[i]*S);check(t!=null);
            check(w.complete(t,START+completionOffsets[i]*S,i,100+i));
            if(i==2)check(w.request(c,START+30*S)==null); // earlier than last measurement rejected
        }
        out=w.close(c,true,START+30*S);
        check(out.requested==3&&out.thermalCount==2&&out.pssCount==2&&out.maxObservedThermal==1&&out.maxObservedPssKiB==101);
    }
    public static void main(String[] args){
        check(SustainedTiming.BINS==592&&SustainedTiming.LOGICAL_HISTOGRAM_BYTES==7104);
        for(long bad:new long[]{Long.MIN_VALUE,-1,0,SustainedTiming.MAX_NS+1,Long.MAX_VALUE})check(Histogram.index(bad)==-1);
        for(int i=0;i<SustainedTiming.BINS;i++){
            long lo=Histogram.low(i),hi=Histogram.high(i);
            if(lo<=hi){bounds(lo);bounds(hi);check(Histogram.index(lo)==i&&Histogram.index(hi)==i);}
        }
        for(long i=1;i<=200_000;i++)bounds(i);
        Random random=new Random(17301);Histogram h=new Histogram();
        for(int t=0;t<256;t++){
            int n=1+random.nextInt(4000);long[] vals=new long[n];h.clear();
            for(int i=0;i<n;i++){
                long v=t%4==0?1+Math.floorMod(random.nextLong(),SustainedTiming.MAX_NS):t%4==1?1+random.nextInt(63):t%4==2?1_000_000L+random.nextInt(1_000_000):SustainedTiming.MAX_NS-random.nextInt(1000);
                vals[i]=v;check(h.add(v));bounds(v);
            }
            quantile(h.summary(),vals);
        }
        h.clear();check(!h.add(0)&&!h.add(-1)&&!h.add(SustainedTiming.MAX_NS+1)&&h.summary().count==0);
        timing();resources();System.out.println("PASS "+checks+" histogram rank/bounds/lifecycle/resource assertions; fixed logical histogram bytes="+SustainedTiming.LOGICAL_HISTOGRAM_BYTES);
    }
}
