// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.nio.file.*;
import java.util.*;
import static io.opencore.voxelpreview.FiniteContinuousMetrics.*;

final class FiniteContinuousMetricsTest {
    static int checks;
    static void ok(boolean x,String why){checks++;if(!x)throw new AssertionError(why+" @"+checks);}
    static long number(String s,String k){
        String tag="\""+k+"\":";int a=s.indexOf(tag);ok(a>=0&&a==s.lastIndexOf(tag),"exact field "+k);
        int i=a+tag.length(),end=i;while(end<s.length()&&Character.isDigit(s.charAt(end)))end++;
        return Long.parseLong(s.substring(i,end));
    }
    static String invalid(FiniteContinuousMetrics m,Invalid why){
        String s=m.report().json();ok(s.contains("\"status\":\"invalid\"")&&s.contains("\"reason\":\""+why.name().toLowerCase(Locale.ROOT)+"\"")&&!s.contains("samples")&&!s.contains("elapsed_ns")&&!s.contains("p50_ns")&&!s.contains("accepted_swaps"),"invalid no numeric partial payload "+why);
        return s;
    }
    static FiniteContinuousMetrics m(long t){return new FiniteContinuousMetrics("0.26.0",0,160,120,t);}
    static void noFrame(FiniteContinuousMetrics m,long now,Invalid why){m.finish(now,why,0,0,0,0,0,0,0,0,0);}
    static void rejection(Runnable r){try{r.run();throw new AssertionError("accepted unsupported scope");}catch(IllegalArgumentException expected){checks++;}}
    public static void main(String[] args)throws Exception{
        Path out=Path.of(args[0]);Random rng=new Random(0xF256D1A6L);
        ok(MAX==3601,"exact bounded sample capacity");ok(!supported(null)&&!supported("0.25.0")&&!supported("0.27.0")&&!supported("0.26.0\n")&&supported("0.26.0"),"exact emitting version");
        rejection(()->new FiniteContinuousMetrics("0.26.0",3,160,120,0));rejection(()->new FiniteContinuousMetrics("0.26.0",0,320,120,0));
        rejection(()->new FiniteContinuousMetrics("0.25.0",0,160,120,0));rejection(()->m(-1));
        // All sample counts through cap, randomized distributions. Independent
        // nearest rank oracle using sorted reference, includes tie and zero.
        for(int n=1;n<=MAX;n++){
            long[] ref=new long[n];long sum=0,start=500,now=start;
            FiniteContinuousMetrics m=new FiniteContinuousMetrics("0.26.0",n%3,512,384,start);
            for(int i=0;i<n;i++){
                long d=n==1?1:rng.nextInt(1001);long t=start+i*STEP_NS;
                m.beginDraw(t);m.accepted(t+d,i+1);ref[i]=d;sum+=d;now=t+d;
            }
            m.finish(now,null,n,n,n,n,n-1,n/4,1,0,0);String json=m.report().json();
            Arrays.sort(ref);
            ok(number(json,"samples")==n&&number(json,"elapsed_ns")==now-start&&number(json,"sum_ns")==sum,"exact sample count and sum");
            ok(number(json,"p50_ns")==ref[(int)Math.ceil(n*.5)-1]&&number(json,"p95_ns")==ref[(int)Math.ceil(n*.95)-1]&&number(json,"max_ns")==ref[n-1],"exact ranks");
            if(n==1||n==2||n==19||n==100||n==MAX)Files.writeString(out.resolve("pure-"+n+".json"),json);
        }
        for(Invalid reason:Invalid.values()){
            FiniteContinuousMetrics m=m(0);m.beginDraw(1);m.accepted(5,1);noFrame(m,10,reason);
            String z=invalid(m,reason);
            m.beginDraw(20);m.accepted(21,2);noFrame(m,30,null);ok(m.report().json().equals(z),"terminal immutable");
            Files.writeString(out.resolve("invalid-"+reason.name()+".json"),z);
        }
        FiniteContinuousMetrics m=m(0);noFrame(m,1,null);invalid(m,Invalid.NO_FRAME);
        m=m(0);m.beginDraw(0);m.accepted(0,1);m.finish(1,null,1,1,1,1,0,0,0,0,0);invalid(m,Invalid.CLOCK);
        m=m(0);m.beginDraw(5);noFrame(m,6,null);invalid(m,Invalid.IN_FLIGHT);
        m=m(10);m.beginDraw(12);m.accepted(11,1);noFrame(m,15,null);invalid(m,Invalid.CLOCK);
        m=m(10);m.observe(10+LIMIT_NS);ok(m.invalid()==null,"exact cap inclusive");m.observe(11+LIMIT_NS);noFrame(m,12+LIMIT_NS,null);invalid(m,Invalid.TIME_CAP);
        m=m(0);m.accepted(1,1);noFrame(m,2,null);invalid(m,Invalid.INCONSISTENT);
        m=m(0);m.beginDraw(1);m.beginDraw(2);noFrame(m,3,null);invalid(m,Invalid.INCONSISTENT);
        m=m(0);m.beginDraw(0);m.accepted(1,2);noFrame(m,2,null);invalid(m,Invalid.INCONSISTENT);
        for(int i=0;i<10;i++){
            m=m(0);m.beginDraw(0);m.accepted(1,1);
            long[] a={1,1,1,1,0,0,1,0,0};
            if(i<9)a[i]=(i<=3||i==4||i==5||i==6)?2:Long.MAX_VALUE;
            else a[0]=-1;
            m.finish(1,null,a[0],a[1],a[2],a[3],a[4],a[5],a[6],a[7],a[8]);invalid(m,Invalid.INCONSISTENT);
        }
        m=m(Long.MAX_VALUE-10);m.beginDraw(Long.MAX_VALUE-8);m.accepted(Long.MAX_VALUE-1,1);m.finish(Long.MAX_VALUE,null,1,1,1,1,0,0,0,0,0);ok(number(m.report().json(),"sum_ns")==7,"near max safe subtraction");
        FiniteContinuousMetrics foreign=m(0);java.util.concurrent.atomic.AtomicBoolean rejected=new java.util.concurrent.atomic.AtomicBoolean();Thread t=new Thread(()->{try{foreign.beginDraw(1);}catch(IllegalStateException expected){rejected.set(true);}});t.start();t.join();ok(rejected.get(),"wrong-thread observer refused");noFrame(foreign,2,null);invalid(foreign,Invalid.NO_FRAME);
        System.out.println("PASS "+checks+" exact metrics bounds, randomized ranks, immutable terminal and lifecycle/counter adversarial checks");
    }
}
