#!/usr/bin/env python3
"""Host Java checks of actual bounded frame sampling and nearest-rank quantiles. No device timing fabricated."""
from pathlib import Path
import tempfile,subprocess,shutil
root=Path(__file__).resolve().parents[1]
source=root/"src/io/opencore/voxelpreview/FrameTiming.java"
test=r'''
package io.opencore.voxelpreview;
public class FrameFixture {
    static int n;
    static void check(boolean okay){if(!okay)throw new AssertionError("case "+n);n++;}
    static long frame(FrameTiming ring,long start,int sampledIndex,long cpu,long interval){
        // Deliberately vary the non-sampled callback gaps; the recorded interval must be the
        // last adjacent callback gap, not the duration between two sampled callbacks.
        for(int i=0;i<4;i++){
            start+=i==3?interval:100000L+i;
            boolean sample=ring.begin(start);
            check(sample== (i==3));
            if(sample)ring.complete(sampledIndex*1000L,cpu);
        }
        return start;
    }
    public static void main(String[] args){
        FrameTiming ring=new FrameTiming();long start=1000000;
        FrameTiming.Snapshot empty=ring.snapshot(false,100,100);
        check(empty.wall.count==0&&!empty.wall.ready()&&!empty.cpu.ready()&&!empty.interval.ready());
        // Seven observations: report warm-up with no fabricated percentile.
        for(int i=1;i<=7;i++)start=frame(ring,start,i,-1,i*10000L);
        FrameTiming.Snapshot warm=ring.snapshot(false,640,480);
        check(warm.wall.count==7&&warm.wall.p50==-1&&!warm.wall.ready());
        check(warm.cpu.count==0&&warm.cpu.p99==-1);
        check(warm.interval.count==7&&warm.display().contains("累积中"));
        start=frame(ring,start,8,100,8*10000L);
        FrameTiming.Snapshot eight=ring.snapshot(true,1920,1080);
        check(eight.wall.ready()&&eight.wall.p50==4000&&eight.wall.p95==8000&&eight.wall.p99==8000);
        check(eight.interval.p50==40000&&eight.interval.p95==80000&&eight.interval.p99==80000);
        check(eight.cpu.count==1&&!eight.cpu.ready()&&eight.packed&&eight.width==1920&&eight.height==1080);
        check(eight.display().contains("非呈现 FPS"));
        FrameTiming.Snapshot capped=ring.snapshot(true,1920,1080,30);
        check(capped.callbackTarget==30&&capped.display().contains("30Hz请求目标"));
        check(ring.snapshot(true,1920,1080,99).callbackTarget==0);
        for(int i=9;i<=160;i++)start=frame(ring,start,i,i*100L,i*10000L);
        FrameTiming.Snapshot overwritten=ring.snapshot(true,2560,1440);
        // Last 128 samples: sample indices 33..160, nearest ranks ceil(n*p/100).
        check(overwritten.wall.count==128&&overwritten.wall.p50==96000
            &&overwritten.wall.p95==154000&&overwritten.wall.p99==159000);
        check(overwritten.interval.count==128&&overwritten.interval.p50==960000
            &&overwritten.interval.p95==1540000&&overwritten.interval.p99==1590000);
        check(overwritten.cpu.count==128&&overwritten.cpu.p50==9600&&overwritten.cpu.p99==15900);
        // A new segment (pause/resize/path-switch) must not include any past values.
        ring.reset();start+=100000000000L;
        for(int i=1;i<=8;i++) start=frame(ring,start,i,0,120000L);
        FrameTiming.Snapshot fresh=ring.snapshot(false,640,480);
        check(fresh.wall.count==8&&fresh.wall.p50==4000&&fresh.interval.p99==120000);
        check(fresh.cpu.count==0&&!fresh.cpu.ready()&&!fresh.packed);
        ring.reset();
        // Invalid wall intervals do not become measurements; duplicate complete cannot double count.
        for(int i=1;i<=4;i++)if(ring.begin(i))ring.complete(-1,12);
        check(ring.size()==0);
        for(int i=5;i<=8;i++)if(ring.begin(i)){ring.complete(10,20);ring.complete(10,20);}
        check(ring.size()==1);
        ring.reset();
        check(ring.snapshot(false,1,1).interval.count==0);
        System.out.println("PASS "+n+" frame timing sample/ring/quantile/reset/invalid data assertions");
    }
}
'''
with tempfile.TemporaryDirectory() as td:
    t=Path(td)
    f=t/"FrameFixture.java";f.write_text(test,encoding="utf8")
    javac=shutil.which("javac")
    compiler=[javac] if javac else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
    subprocess.run(compiler+["-encoding","UTF-8","-d",str(t),str(source),str(source.with_name("CallbackPacer.java")),str(f)],check=True)
    subprocess.run(["java","-cp",str(t),"io.opencore.voxelpreview.FrameFixture"],check=True)
