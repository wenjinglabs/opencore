#!/usr/bin/env python3
"""Exercise actual pure callback request gate on synthetic VSync timestamps (not device FPS)."""
from pathlib import Path
import subprocess,tempfile,shutil
root=Path(__file__).resolve().parents[1]
source=root/"src/io/opencore/voxelpreview/CallbackPacer.java"
test=r'''
package io.opencore.voxelpreview;
public class PacingFixture {
    static int checks;
    static void check(boolean v){if(!v)throw new AssertionError("case "+checks);checks++;}
    static int run(int target,int refresh,int seconds){
        CallbackPacer gate=new CallbackPacer();gate.configure(target);
        int requests=0;
        for(int i=0;i<refresh*seconds;i++){
            long timestamp=1000000000L+i*1000000000L/refresh;
            if(gate.request(timestamp))requests++;
            check(!gate.request(timestamp)); // same VSync cannot request twice
        }
        return requests;
    }
    public static void main(String[] args){
        for(int refresh:new int[]{24,30,48,60,90,120,144,165}){
            for(int target:new int[]{30,60}) {
                int requested=run(target,refresh,10);
                int expected=Math.min(target,refresh)*10;
                check(Math.abs(requested-expected)<=2);
            }
        }
        check(run(0,120,1)==0);
        for(int invalid:new int[]{-1,1,29,31,59,61,1000,Integer.MAX_VALUE})
            check(CallbackPacer.normalize(invalid)==0);
        CallbackPacer p=new CallbackPacer();p.configure(30);
        check(p.target()==30);
        check(p.request(1000000000L));
        check(!p.request(1000000001L));
        check(p.request(1033333333L));
        check(!p.request(1040000000L));
        // After a long render/system stall, only one request this VSync and no queued catch-up.
        check(p.request(8000000000L));check(!p.request(8000000000L));
        check(!p.request(8000000001L));
        p.reset();check(p.request(8000000001L));
        p.configure(60);check(p.target()==60);
        check(p.request(9000000000L));check(!p.request(9005000000L));check(p.request(9016666666L));
        // Non-monotonic frame clock starts a new phase; invalid timestamp ignored.
        check(p.request(1000000000L));check(!p.request(0));check(!p.request(Long.MAX_VALUE));
        p.configure(0);check(!p.request(12000000000L));
        // Bounded jitter around a nominal 60-Hz source should not halve the request rate.
        p.configure(60);int count=0;
        for(int i=0;i<600;i++){
            long timestamp=2000000000L+i*1000000000L/60+(i%3-1)*100000L;
            if(p.request(timestamp))count++;
        }
        check(count>=598&&count<=600);
        System.out.println("PASS "+checks+" callback pacing gate/configuration/refresh/stall/reset/assertions");
    }
}
'''
with tempfile.TemporaryDirectory() as td:
    t=Path(td)
    f=t/"PacingFixture.java";f.write_text(test,encoding="utf8")
    javac=shutil.which("javac")
    compiler=[javac] if javac else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
    subprocess.run(compiler+["-encoding","UTF-8","-d",str(t),str(source),str(f)],check=True)
    subprocess.run(["java","-cp",str(t),"io.opencore.voxelpreview.PacingFixture"],check=True)
