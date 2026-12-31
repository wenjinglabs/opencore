#!/usr/bin/env python3
"""Exercise the actual C JNI adapter on a host JVM; no Android UI or ARM emulation."""
import argparse, os, shutil, subprocess, tempfile
from pathlib import Path

JAVA = '''
package com.wenjinglabs.opencorebench.adaptive;
public final class MainActivity {
    static native String nativeRun(int profile,int mask,int multiplier);
    static native int freeCount();
    private static void check(boolean ok) { if (!ok) throw new AssertionError(); }
    public static void main(String[] a) {
        System.load(a[0]);
        try { nativeRun(-7,511,1); throw new AssertionError("accepted bad profile"); }
        catch (IllegalStateException expected) { check(expected.getMessage().contains("profile")); }
        for (int[] v:new int[][]{{0,0,1},{0,512,1},{1,1,0},{1,1,5}}) {
            try {nativeRun(v[0],v[1],v[2]);throw new AssertionError("invalid config passed");}
            catch(IllegalStateException ok){check(ok.getMessage().contains("config"));}
        }
        if (a.length == 1) { System.out.print(nativeRun(0,64,2)); return; }
        String mode = a[1];
        try {
            String result = nativeRun(1,257,4);
            if (mode.equals("unicode")) check(result.equals("世界🌍"));
            else if (mode.equals("cap")) check(result.length() == (1<<20));
            else throw new AssertionError("accepted bad result");
        } catch (IllegalStateException e) {
            if (mode.equals("null")) check(e.getMessage().contains("no report"));
            else if (mode.equals("empty") || mode.equals("oversize")) check(e.getMessage().contains("length"));
            else throw e;
        }
        check(freeCount() == (mode.equals("null") ? 0 : 1));
        System.out.println("PASS " + mode);
    }
}
'''
STUB = r'''
#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
static int nfree;
char *opencore_bench_run_configured(int32_t profile,int32_t mask,int32_t multiplier) {
    if (profile != 1 || mask != 257 || multiplier != 4) abort();
    char *mode=getenv("TEST_MODE");
    if (!strcmp(mode,"null")) return NULL;
    if (!strcmp(mode,"empty")) return strdup("");
    if (!strcmp(mode,"unicode")) return strdup("世界🌍");
    size_t n=(1u<<20)+(!strcmp(mode,"oversize")); char *s=malloc(n+1); if (!s) abort();
    memset(s,'a',n);s[n]='\0';return s;
}
void opencore_bench_free(char *p) { if (!p) abort(); ++nfree;free(p); }
JNIEXPORT jint JNICALL Java_com_wenjinglabs_opencorebench_adaptive_MainActivity_freeCount(JNIEnv *e,jclass c){ (void)e;(void)c;return nfree; }
'''
def run(*cmd,**kw):
    subprocess.run([str(s) for s in cmd],check=True,**kw)
def main():
    p=argparse.ArgumentParser(description=__doc__); p.add_argument("--jni-header",type=Path,required=True,help="Android NDK jni.h")
    p.add_argument("--bridge",type=Path,default=Path(__file__).resolve().parents[1]/"android/jni/bench_jni.c")
    p.add_argument("--rust-static",type=Path,help="optional production Rust host archive")
    p.add_argument("--real-json",type=Path)
    a=p.parse_args()
    with tempfile.TemporaryDirectory() as root:
        r=Path(root); shutil.copyfile(a.jni_header,r/"jni.h")
        (r/"MainActivity.java").write_text(JAVA);(r/"stub.c").write_text(STUB)
        run("java","-m","jdk.compiler/com.sun.tools.javac.Main","-d",r,r/"MainActivity.java")
        fake=r/"fake.so"
        cc=["cc","-fPIC","-shared","-O2","-Wl,-z,defs","-I"+str(r),a.bridge]
        run(*cc,r/"stub.c","-o",fake)
        java=["java","-Xcheck:jni","-cp",r,"com.wenjinglabs.opencorebench.adaptive.MainActivity"]
        for mode in ["unicode","cap","oversize","empty","null"]:
            run(*java,fake,mode,env={**os.environ,"TEST_MODE":mode})
        if a.rust_static:
            import json
            real=r/"real.so";run(*cc,a.rust_static,"-lm","-lpthread","-ldl","-o",real)
            report=subprocess.check_output([str(c) for c in java+[real]])
            obj=json.loads(report); assert obj["status"]=="ok" and obj["case_mask"]==64 and obj["operation_multiplier"]==2 and len(obj["results"])==1 and obj["results"][0]["id"]=="topk_small_random" and obj["results"][0]["operations"]==24
            if a.real_json: a.real_json.write_bytes(report)
            print("PASS configured quick report, single case (mask 64), operations=24, through actual JVM C JNI + Rust on host")
if __name__=="__main__":main()
