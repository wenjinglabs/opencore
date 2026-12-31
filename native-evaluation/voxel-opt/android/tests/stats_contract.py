#!/usr/bin/env python3
"""Host Java verification of the actual formatter and process-wide sampling algorithm."""
from pathlib import Path
import tempfile,subprocess
p=Path(__file__).resolve().parents[1]/"src/io/opencore/voxelpreview/MainActivity.java"
src=p.read_text(encoding="utf-8")
formatter=src[src.index("    private static String formatStats"):src.index("    private void publishStats")]
sampler=src[src.index("        private void sampleStats("):src.index("        void save(boolean manual)")]
fixture=r"""
public class StatsFixture {
    static final java.util.concurrent.atomic.AtomicLong LAST_STATS_NS=new java.util.concurrent.atomic.AtomicLong();
    static long time;
    static int reads, publications;
    static class SystemClock{static long elapsedRealtimeNanos(){return time;}}
    static long[] nativeStats(){reads++;return new long[]{1000,12000,16000,5,2};}
    static void publishStats(String t){publications++;if(!t.contains("12,000 B"))throw new AssertionError(t);}
    static void check(boolean ok){if(!ok)throw new AssertionError();}
    public static void main(String[] args){
        StatsFixture a=new StatsFixture(),b=new StatsFixture();
        String txt=formatStats(new long[]{1000,12000,16000,5,2});
        check(txt.contains("1,000")&&txt.contains("12,000 B")&&txt.contains("16,000 B")&&txt.contains("非")==false&&txt.contains("不代表"));
        for(long[] invalid:new long[][]{null,{},{1,2,3,-4,5},{1,4,3,5,0},{1,2,3,4,5}})
            check(formatStats(invalid).contains("数据不可用"));
        time=1000;a.sampleStats(500);check(reads==1&&publications==1);
        time=1000000999;b.sampleStats(1000000999);check(reads==1);
        time=1000001000;b.sampleStats(1000001000);check(reads==2);
        time=1000002000;a.sampleStats(1000002000);check(reads==2);
        // A fresh renderer/context cannot bypass the process-wide sampling gate.
        time=2000001000;new StatsFixture().sampleStats(2000001000);check(reads==3);
        System.out.println("PASS stats schema, logical-byte labels, invalid stats suppression, 1-second process-scoped cadence");
    }
"""
with tempfile.TemporaryDirectory() as d:
    f=Path(d)/"StatsFixture.java"
    f.write_text(fixture+formatter+sampler+"}\n",encoding="utf8")
    subprocess.run(["java",str(f)],check=True)
