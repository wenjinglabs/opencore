#!/usr/bin/env python3
"""Actual host JNI NMOD1 parser -> application NMI1 validation/formatting.
Set HOST_JNI_DIR to native inspector host libvoxelpreview.so from the separate native build.
"""
from pathlib import Path
import os,tempfile,shutil,subprocess
root=Path(__file__).resolve().parents[1]
source=root/"src/io/opencore/voxelpreview/NativeModInspector.java"
sample=root.parent.parent/"native-mod-manifest/samples/native-demo.nmod"
lib=os.environ.get("HOST_JNI_DIR")
if not lib: raise SystemExit("Set HOST_JNI_DIR to actual host JNI libvoxelpreview.so directory")
fixture=r'''
package io.opencore.voxelpreview;
import java.nio.file.*;
import java.nio.charset.StandardCharsets;
import java.lang.reflect.*;
import java.io.*;
import java.util.*;
public class NmodFixture {
    static int checks;
    static Method nativeInspect;
    static void check(boolean ok){if(!ok)throw new AssertionError("case "+checks);checks++;}
    static byte[] b(String s){return s.getBytes(StandardCharsets.US_ASCII);}
    static byte[] call(byte[] input)throws Exception{return (byte[])nativeInspect.invoke(null,(Object)input);}
    static int u16(byte[] raw,int at){return(raw[at]&255)|((raw[at+1]&255)<<8);}
    static void set16(byte[] raw,int at,int value){raw[at]=(byte)value;raw[at+1]=(byte)(value>>8);}
    static void reject(byte[] input,byte[] report)throws Exception{
        try{NativeModInspector.describe(input,report);throw new AssertionError("accepted wrong NMI1 report");}
        catch(IOException expected){checks++;}
    }
    static String pass(byte[] input)throws Exception{
        byte[] r=call(input);
        check(u16(r,4)==0);
        String text=NativeModInspector.describe(input,r);
        check(text.contains("声明检查通过")&&text.contains("SHA-256"));
        return text;
    }
    static byte[] fail(byte[] input,int expected)throws Exception{
        byte[] r=call(input);
        check(u16(r,4)==expected&&r.length==94);
        String text=NativeModInspector.describe(input,r);
        check(text.contains("未通过")&&text.contains("没有安装"));
        check(!text.contains("状态登记表 SHA-256："));
        return r;
    }
    public static void main(String[] args)throws Exception{
        System.loadLibrary("voxelpreview");
        nativeInspect=NativeModInspector.class.getDeclaredMethod("nativeInspectNativeMod",byte[].class);
        nativeInspect.setAccessible(true);
        byte[] sample=NativeModInspector.sampleBytes();
        check(sample.length==448&&Arrays.equals(sample,Files.readAllBytes(Paths.get(args[0]))));
        String text=pass(sample);
        check(text.contains("native_demo · 1.0.0")&&text.contains("内置状态 115，新增声明状态 2"));
        check(text.contains("物品声明：2；无序配方声明：1"));
        check(text.contains("a63d3734c68f4c134175b3fc3809c35680bdf01b559a274183f15a76d99fedfd"));
        check(text.contains("09d92d4377e8432e875427b10da6f8d7948c867cddf69422a4fc772b137a5c27"));
        check(text.equals(NativeModInspector.inspect(sample)));
        pass(b("NMOD1\tempty\t0.0.0\n".replace("\\t","\t").replace("\\n","\n")));
        pass(b("NMOD1\tx.y-z_9\t65535.65535.65535\n".replace("\\t","\t").replace("\\n","\n")));
        // Native orders explicit properties by KEY, not by whole "key=value" string.
        pass(b("NMOD1\treorder\t1.0.0\nblock\treorder:x/y\tstorage_only\nstate\treorder:x/y\ta0=v\ta=v\nitem\treorder:i\t1\tplain\n"
             .replace("\\t","\t").replace("\\n","\n")));
        fail(b("NMOD1\tx\t1.0.0\ndepends\tmissing\t0.0.1\n".replace("\\t","\t").replace("\\n","\n")),14);
        fail(b("NMOD1\tx\t01.0.0\n".replace("\\t","\t").replace("\\n","\n")),7);
        fail(b("NMOD1\tminecraft\t1.0.0\n".replace("\\t","\t").replace("\\n","\n")),6);
        fail(b("NMOD1\tx\t1.0.0\nscript\tx:code\n".replace("\\t","\t").replace("\\n","\n")),10);
        fail(b("NMOD1\tx\t1.0.0\nblock\tx:foo\tredstone\n".replace("\\t","\t").replace("\\n","\n")),11);
        fail(b("NMOD1\tx\t1.0.0\n".replace("\\t","\t").replace("\\n","\n")+"\u00c1"),4); // corrected below for true non-ASCII.
        byte[] nonAscii=sample.clone();nonAscii[0]=(byte)0xff;fail(nonAscii,2);
        StringBuilder boundary=new StringBuilder("NMOD1\tcap\t1.0.0\n");
        for(int i=0;i<600;i++){
            String prefix=String.format(java.util.Locale.ROOT,"item%03d",i);
            int nameLength=i<120?91:90;
            boundary.append("item\tcap:").append(prefix).append("x".repeat(nameLength-prefix.length())).append("\t64\tplain\n");
        }
        byte[] max=b(boundary.toString());
        check(max.length==65536);
        check(pass(max).contains("物品声明：600"));
        byte[] over=Arrays.copyOf(max,max.length+1);
        byte[] sizeError=call(over);check(sizeError.length==94&&u16(sizeError,4)==1);

        byte[] report=call(sample);
        reject(sample,null);reject(sample,Arrays.copyOf(report,93));reject(sample,Arrays.copyOf(report,864));
        reject(sample,Arrays.copyOf(report,report.length-1));reject(sample,Arrays.copyOf(report,report.length+1));
        for(int i=0;i<20;i++){
            byte[] forged=report.clone();forged[i]^=0x40;reject(sample,forged);
        }
        byte[] zeroRegistry=report.clone();Arrays.fill(zeroRegistry,20,52,(byte)0);reject(sample,zeroRegistry);
        byte[] zeroPack=report.clone();Arrays.fill(zeroPack,52,84,(byte)0);reject(sample,zeroPack);
        int at=84;
        for(int i=0;i<5;i++){
            int len=u16(report,at);byte[] badLength=report.clone();set16(badLength,at,65535);reject(sample,badLength);
            if(len>0){byte[] control=report.clone();control[at+2]=0;reject(sample,control);}
            at+=2+len;
        }
        check(at==report.length);
        // Successful response must describe the selected input's actual identity and counts.
        byte[] other=sample.clone();other[6]='x';reject(other,report);
        byte[] missing=Arrays.copyOf(sample,sample.length-1);reject(Arrays.copyOf(missing,2),report);
        byte[] bad=fail(b("NMOD1\tx\t1.0.0\ndepends\tmissing\t0.0.1\n".replace("\\t","\t").replace("\\n","\n")),14);
        byte[] dep=b("NMOD1\tx\t1.0.0\ndepends\tmissing\t0.0.1\n".replace("\\t","\t").replace("\\n","\n"));
        for(int i=6;i<bad.length;i++){byte[] wrong=bad.clone();wrong[i]^=1;reject(dep,wrong);}
        Random rng=new Random(881);
        for(int i=0;i<2500;i++){
            byte[] random=new byte[rng.nextInt(880)];rng.nextBytes(random);reject(sample,random);
        }
        System.out.println("PASS "+checks+" actual Rust/JNI NMOD1 inspection and Java NMI1 rejection assertions");
    }
}
'''
# Python raw Java fixture uses literal Java escape sequences. The non-ASCII malformed test is
# covered by modifying actual raw bytes; remove any ASCII replacement-dependent test.
fixture="\n".join(line for line in fixture.splitlines() if "corrected below for true" not in line)
with tempfile.TemporaryDirectory() as td:
    t=Path(td);f=t/"NmodFixture.java";f.write_text(fixture,encoding="utf8")
    javac=shutil.which("javac")
    compiler=[javac] if javac else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
    subprocess.run(compiler+["-encoding","UTF-8","-d",str(t),str(source),str(f)],check=True)
    subprocess.run(["java","-Xcheck:jni","-Djava.library.path="+lib,"-cp",str(t),"io.opencore.voxelpreview.NmodFixture",str(sample)],check=True)
