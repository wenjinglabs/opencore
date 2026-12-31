#!/usr/bin/env python3
"""Compile actual ExitPolicy on host JDK; synthetic exit evidence, not Android runtime."""
from pathlib import Path
import os, shutil, subprocess, tempfile
root=Path(__file__).resolve().parents[1]
source=root/"src/io/opencore/voxelpreview/ExitPolicy.java"
test=r'''
package io.opencore.voxelpreview;
import java.util.*;
import java.io.*;
public class ExitFixture {
    static final byte[] token=new byte[16];
    static final long start=1234567890000L,now=start+90000L;
    static final String privateName="test.private.process";
    static final int pid=49123;
    static final ExitPolicy.Marker marker=new ExitPolicy.Marker(pid,privateName,start,token);
    static int passed;
    static void check(boolean ok){if(!ok)throw new AssertionError("case "+passed);passed++;}
    static ExitPolicy.Sample sample(int reason){return new ExitPolicy.Sample(pid,privateName,start+100,token,reason);}
    static ExitPolicy.Report run(int reason){return ExitPolicy.classify(marker,List.of(sample(reason)),now,35,false);}
    static void expect(ExitPolicy.Reason reason,List<ExitPolicy.Sample> samples){
        ExitPolicy.Report report=ExitPolicy.classify(marker,samples,now,35,false);
        check(report.reason==reason);
    }
    interface Throwing { void call()throws Exception; }
    static void reject(Throwing f)throws Exception {try{f.call();throw new AssertionError("accepted malformed record");}catch(IOException expected){passed++;}}
    public static void main(String[] args)throws Exception {
        // API 35's numeric reason contract; platform reasons remain independent.
        ExitPolicy.Reason[] expected={ExitPolicy.Reason.ANDROID_UNKNOWN,ExitPolicy.Reason.SELF_EXIT,ExitPolicy.Reason.SIGNALED,
            ExitPolicy.Reason.LOW_MEMORY,ExitPolicy.Reason.JAVA_CRASH,ExitPolicy.Reason.NATIVE_CRASH,ExitPolicy.Reason.ANR,
            ExitPolicy.Reason.INIT_FAILURE,ExitPolicy.Reason.PERMISSION_CHANGE,ExitPolicy.Reason.RESOURCE_LIMIT,
            ExitPolicy.Reason.USER_REQUESTED,ExitPolicy.Reason.USER_STOPPED,ExitPolicy.Reason.DEPENDENCY_DIED,
            ExitPolicy.Reason.ANDROID_OTHER,ExitPolicy.Reason.FREEZER,ExitPolicy.Reason.PACKAGE_STATE,ExitPolicy.Reason.PACKAGE_UPDATED};
        for(int i=0;i<expected.length;i++){
            ExitPolicy.Report r=run(i);check(r.reason==expected[i]);check(r.reason.matched);
            byte[] encoded=ExitPolicy.encodeReport(r);ExitPolicy.Report read=ExitPolicy.decodeReport(encoded);
            check(r.reason==read.reason&&r.api==read.api&&r.recordedMs==read.recordedMs);
            String json=r.json();
            check(json.contains("\"classification\": \""+r.reason.code+"\"")&&!json.contains(privateName)
                &&!json.contains(Long.toString(start))&&!json.contains(Integer.toString(pid))
                &&!json.contains("timestamp")&&!json.contains("device_id")&&!json.contains("description")&&!json.contains("stacktrace"));
        }
        check(run(99).reason==ExitPolicy.Reason.ANDROID_UNKNOWN);check(run(-1).reason==ExitPolicy.Reason.ANDROID_UNKNOWN);
        check(run(6).reason!=ExitPolicy.Reason.JAVA_CRASH&&run(10).reason!=ExitPolicy.Reason.JAVA_CRASH);
        expect(ExitPolicy.Reason.UNKNOWN_NO_MATCH,List.of());
        expect(ExitPolicy.Reason.UNKNOWN_NO_MATCH,List.of(new ExitPolicy.Sample(pid+1,privateName,start+100,token,4)));
        expect(ExitPolicy.Reason.UNKNOWN_NO_MATCH,List.of(new ExitPolicy.Sample(pid,"another.process",start+100,token,5)));
        expect(ExitPolicy.Reason.UNKNOWN_NO_MATCH,List.of(new ExitPolicy.Sample(pid,privateName,start-1,token,4)));
        expect(ExitPolicy.Reason.UNKNOWN_NO_MATCH,List.of(new ExitPolicy.Sample(pid,privateName,now+1,token,4)));
        byte[] other=token.clone();other[5]=23;
        // PID reused after another process exited: no token means no classification.
        expect(ExitPolicy.Reason.UNKNOWN_NO_MATCH,List.of(new ExitPolicy.Sample(pid,privateName,start+500,other,4)));
        expect(ExitPolicy.Reason.UNKNOWN_NO_MATCH,List.of(new ExitPolicy.Sample(pid,privateName,start+500,null,5)));
        expect(ExitPolicy.Reason.UNKNOWN_AMBIGUOUS,List.of(sample(4),sample(6)));
        expect(ExitPolicy.Reason.NATIVE_CRASH,List.of(new ExitPolicy.Sample(pid,privateName,start+700,other,4),sample(5)));
        check(ExitPolicy.classify(marker,List.of(sample(4)),now,29,false).reason==ExitPolicy.Reason.UNKNOWN_PLATFORM);
        check(ExitPolicy.classify(new ExitPolicy.Marker(pid,privateName,start,null),List.of(sample(4)),now,35,false).reason==ExitPolicy.Reason.UNKNOWN_TOKEN);
        check(ExitPolicy.classify(marker,null,now,35,true).reason==ExitPolicy.Reason.UNKNOWN_QUERY);
        check(ExitPolicy.classify(marker,null,start-1,35,false).reason==ExitPolicy.Reason.UNKNOWN_CLOCK);
        check(ExitPolicy.classify(marker,List.of(sample(4)),start+ExitPolicy.RETENTION_MS+1,35,false)==null);
        check(ExitPolicy.classify(null,List.of(sample(4)),now,35,false)==null);
        check(!ExitPolicy.expired(start,start+ExitPolicy.RETENTION_MS));check(ExitPolicy.expired(start,start+ExitPolicy.RETENTION_MS+1));
        byte[] m=ExitPolicy.encodeMarker(marker);
        ExitPolicy.Marker r=ExitPolicy.decodeMarker(m);
        check(r.pid==pid&&privateName.equals(r.processName)&&r.startedMs==start&&Arrays.equals(token,r.token));
        check(ExitPolicy.decodeMarker(ExitPolicy.encodeMarker(new ExitPolicy.Marker(pid,privateName,start,null))).token==null);
        reject(()->ExitPolicy.decodeMarker(new byte[1025]));
        reject(()->ExitPolicy.decodeMarker(Arrays.copyOf(m,m.length-1)));
        reject(()->ExitPolicy.decodeMarker(Arrays.copyOf(m,m.length+1)));
        reject(()->ExitPolicy.encodeMarker(new ExitPolicy.Marker(0,privateName,start,token)));
        reject(()->ExitPolicy.encodeMarker(new ExitPolicy.Marker(pid,privateName,start,new byte[15])));
        byte[] encoded=ExitPolicy.encodeReport(run(5));
        reject(()->ExitPolicy.decodeReport(new byte[1025]));
        reject(()->ExitPolicy.decodeReport(Arrays.copyOf(encoded,encoded.length-1)));
        reject(()->ExitPolicy.decodeReport(Arrays.copyOf(encoded,encoded.length+1)));
        reject(()->ExitPolicy.encodeReport(new ExitPolicy.Report(ExitPolicy.Reason.NATIVE_CRASH,29,now)));
        System.out.println("PASS "+passed+" exit policy/correlation/persistence/privacy assertions");
    }
}
'''
with tempfile.TemporaryDirectory() as td:
    t=Path(td)
    fixture=t/"ExitFixture.java"
    fixture.write_text(test,encoding="utf8")
    javac=shutil.which("javac")
    compiler=[javac] if javac else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
    subprocess.run(compiler+["-encoding","UTF-8","-d",str(t),str(source),str(fixture)],check=True)
    subprocess.run(["java","-cp",str(t),"io.opencore.voxelpreview.ExitFixture"],check=True)
