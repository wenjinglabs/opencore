#!/usr/bin/env python3
"""Actual pure creative material IDs/colors/confirmation/generation gate on host JDK."""
from pathlib import Path
import tempfile,subprocess,shutil
root=Path(__file__).resolve().parents[1]
source=root/"src/io/opencore/voxelpreview/CreativeMaterials.java"
test=r'''
package io.opencore.voxelpreview;
import java.util.*;
import java.util.concurrent.*;
public class CreativeFixture {
    static int checks;
    static void check(boolean ok){if(!ok)throw new AssertionError("check "+checks);checks++;}
    public static void main(String[] args)throws Exception{
        int[] rgb={0,0x59a647,0x7a4a29,0x7a828a,0xd6c27d,0x87572e,0x307a40};
        String[] name={"","草地","泥土","石材","沙色","木材","叶片"};
        check(CreativeMaterials.DEFAULT==1);
        for(int id=1;id<=6;id++){
            check(CreativeMaterials.valid(id)&&CreativeMaterials.rgb(id)==rgb[id]);
            check(CreativeMaterials.label(id).equals(name[id]));
            check(CreativeMaterials.confirmed(id)==id);
            for(int actual=-2;actual<=8;actual++){
                check(CreativeMaterials.selectionConfirmed(id,true,actual)==(actual==id));
                check(!CreativeMaterials.selectionConfirmed(id,false,actual));
            }
        }
        for(int bad:new int[]{0,-1,7,255,Integer.MIN_VALUE,Integer.MAX_VALUE}){
            check(!CreativeMaterials.valid(bad)&&CreativeMaterials.confirmed(bad)==0);
            check(!CreativeMaterials.selectionConfirmed(bad,true,bad));
        }
        check(CreativeMaterials.darkText(1)&&CreativeMaterials.darkText(3)&&CreativeMaterials.darkText(4));
        check(!CreativeMaterials.darkText(2)&&!CreativeMaterials.darkText(5)&&!CreativeMaterials.darkText(6));
        CreativeMaterials.Gate gate=new CreativeMaterials.Gate();
        check(gate.pollSync()==0&&!gate.current(0));
        long initial=gate.requestSync();check(gate.current(initial)&&gate.pollSync()==initial&&gate.pollSync()==0);
        long pendingOld=gate.requestSync(),select=gate.selection();
        check(!gate.current(pendingOld)&&gate.current(select)&&gate.pollSync()==0);
        long newer=gate.requestSync();check(!gate.current(select)&&gate.current(newer)&&gate.pollSync()==newer);
        long old=gate.requestSync(),latest=gate.requestSync();
        check(!gate.current(old)&&gate.pollSync()==latest&&gate.pollSync()==0);
        // Multiple lifecycle/GL threads can issue requests; epochs must remain unique.
        Set<Long> seen=ConcurrentHashMap.newKeySet();
        ExecutorService pool=Executors.newFixedThreadPool(4);
        List<Future<?>> futures=new ArrayList<>();
        for(int thread=0;thread<4;thread++)futures.add(pool.submit(()->{
            for(int i=0;i<5000;i++){
                long token=(i&1)==0?gate.requestSync():gate.selection();
                if(!seen.add(token))throw new AssertionError("duplicate token");
                long got=gate.pollSync();
                if(got<0)throw new AssertionError("invalid sync token");
            }
        }));
        for(Future<?> f:futures)f.get();pool.shutdown();
        check(seen.size()==20000);
        long finalSync=gate.requestSync();check(gate.pollSync()==finalSync&&gate.current(finalSync));
        check(gate.pollSync()==0);
        System.out.println("PASS "+checks+" creative material confirmation/color/generation assertions + "+seen.size()+" concurrent epoch operations");
    }
}
'''
with tempfile.TemporaryDirectory() as td:
    t=Path(td);f=t/"CreativeFixture.java";f.write_text(test,encoding="utf8")
    javac=shutil.which("javac")
    compiler=[javac] if javac else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
    subprocess.run(compiler+["-encoding","UTF-8","-d",str(t),str(source),str(f)],check=True)
    subprocess.run(["java","-cp",str(t),"io.opencore.voxelpreview.CreativeFixture"],check=True)
