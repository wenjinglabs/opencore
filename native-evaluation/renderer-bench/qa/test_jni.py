#!/usr/bin/env python3
"""Exercise the exact C bridge on Linux JDK (not Android ART/device)."""
import argparse,os,subprocess,tempfile
from pathlib import Path
JAVA=r'''
package io.opencore.rendererbench;
public final class MainActivity {
  static native String nativeRun(int suite,int profile);
  static native int freeCount();
  static void need(boolean x){if(!x)throw new AssertionError();}
  public static void main(String[] args){
    System.load(args[0]);
    if(args[1].equals("real")){
      String invalid=nativeRun(17,9);need(invalid.contains("\"status\":\"error\""));
      System.out.print(nativeRun(Integer.parseInt(args[2]),Integer.parseInt(args[3])));
      return;
    }
    String mode=args[1];String report=nativeRun(1,0);
    switch(mode){
      case "ascii":need(report.equals("{\"status\":\"ok\"}"));break;
      case "empty":need(report.equals(""));break;
      case "cap":need(report.length()==131072);break;
      case "null":need(report.contains("native_null_report"));break;
      case "oversize":need(report.contains("oversized_report"));break;
      default:throw new AssertionError();
    }
    need(freeCount()==(mode.equals("null")?0:1));
    System.out.println("PASS "+mode);
  }
}
'''
C=r'''
#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
static int frees;
char *renderer_bench_run(int32_t suite,int32_t profile) {
  if(suite!=1||profile!=0)abort();
  const char *mode=getenv("MODE");
  if(!strcmp(mode,"null"))return 0;
  if(!strcmp(mode,"ascii"))return strdup("{\"status\":\"ok\"}");
  if(!strcmp(mode,"empty"))return strdup("");
  size_t n=131072+(!strcmp(mode,"oversize"));char*p=malloc(n+1);if(!p)abort();
  memset(p,'x',n);p[n]=0;return p;
}
void renderer_bench_free(char *p){if(!p)abort();frees++;free(p);}
JNIEXPORT jint JNICALL Java_io_opencore_rendererbench_MainActivity_freeCount(JNIEnv*e,jclass c){(void)e;(void)c;return frees;}
'''
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("jni_header",type=Path)
    p.add_argument("--bridge",type=Path,default=Path(__file__).resolve().parents[1]/"native/src/bench_jni.c")
    p.add_argument("--host-lib",type=Path);p.add_argument("--out",type=Path);p.add_argument("--profile",choices=["quick","full"],default="quick")
    a=p.parse_args()
    def run(*args,**kw):return subprocess.run([str(s) for s in args],check=True,**kw)
    with tempfile.TemporaryDirectory() as d:
        root=Path(d);(root/"jni.h").write_bytes(a.jni_header.read_bytes());(root/"MainActivity.java").write_text(JAVA);(root/"stub.c").write_text(C)
        run("java","-m","jdk.compiler/com.sun.tools.javac.Main","-d",root,root/"MainActivity.java")
        cc=["cc","-fPIC","-shared","-O2","-Wl,-z,defs","-I"+str(root),a.bridge];java=["java","-Xcheck:jni","-cp",root,"io.opencore.rendererbench.MainActivity"]
        test=root/"test.so";run(*cc,root/"stub.c","-o",test)
        for mode in ["ascii","empty","cap","null","oversize"]:run(*java,test,mode,env={**os.environ,"MODE":mode})
        if a.host_lib:
            import json
            real=root/"real.so";run(*cc,a.host_lib,"-ldl","-lm","-lpthread","-o",real)
            for i,suite in enumerate(["padding","sides"]):
                p=run(*java,real,"real",i,["quick","full"].index(a.profile),stdout=subprocess.PIPE,timeout=180)
                report=json.loads(p.stdout);assert report["status"]=="ok" and report["profile"]==a.profile
                if a.out:a.out.mkdir(parents=True,exist_ok=True);(a.out/f"jni-{suite}-{a.profile}.json").write_bytes(p.stdout)
                print("PASS native Rust",suite,a.profile,"through actual JNI bridge")
if __name__=="__main__":main()
