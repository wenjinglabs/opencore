#!/usr/bin/env python3
"""Real isolated Rust typed inspector -> actual Java report validation, with corrupt vector rejection."""
from pathlib import Path
import subprocess,tempfile,shutil,os,struct,binascii,random
root=Path(__file__).resolve().parents[1]
native=root.parent/"native"
java=root/"src/io/opencore/voxelpreview/TypedSectionInspector.java"
rustc=os.environ.get("RUSTC") or shutil.which("rustc")
if not rustc:
    raise SystemExit("Set RUSTC to the restored host compiler to test the actual Rust->Java contract.")
def fixture(origin,states):
    assert len(states)==4096
    data=bytearray(b"MCSR\x01\x01\x00\x00"+struct.pack("<iii",*origin)+bytes(states))
    data+=struct.pack("<I",binascii.crc32(data)&0xffffffff)
    return bytes(data)
def recalc(data):
    return data[:-4]+struct.pack("<I",binascii.crc32(data[:-4])&0xffffffff)
fixtures=[]
for state in range(72):
    fixtures.append((f"state{state:02}",fixture((-16,32,0),[state]*4096)))
s=[0]*4096;s[0]=3;s[1+16+256]=9
fixtures.append(("mixed",fixture((0,0,0),s)))
checker=[3 if (x+y+z)%2==0 else 0 for y in range(16) for z in range(16) for x in range(16)]
fixtures.append(("checker",fixture((30000000,-30000000,0),checker)))
rng=random.Random(72)
fixtures.append(("random",fixture((16,0,-16),[rng.choice([0,1,2,3,4,5,6,9,10,11]) for _ in range(4096)])))
s=[0]*4096;s[4+16*12+256*7]=40
fixtures.append(("unsupported_sparse",fixture((0,0,0),s)))
base=fixture((0,0,0),[0]*4096)
b=bytearray(base);b[0]=0;fixtures.append(("bad_header",recalc(bytes(b))))
b=bytearray(base);b[20]^=1;fixtures.append(("bad_crc",bytes(b)))
b=bytearray(base);b[8]=1;fixtures.append(("bad_origin",recalc(bytes(b))))
b=bytearray(base);b[20]=72;fixtures.append(("bad_state",recalc(bytes(b))))
code=r'''
package io.opencore.voxelpreview;
import java.nio.*;
import java.nio.file.*;
import java.io.*;
import java.util.*;
public class TypedFixture{
    static int checks;
    static void check(boolean v){if(!v)throw new AssertionError("case "+checks);checks++;}
    static int[] load(Path f)throws IOException{
        byte[] raw=Files.readAllBytes(f);ByteBuffer b=ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN);
        int[] words=new int[92];for(int i=0;i<words.length;i++)words[i]=b.getInt();check(!b.hasRemaining());return words;
    }
    static void reject(byte[] file,int[] report)throws Exception{
        try{TypedSectionInspector.describe(file,report);throw new AssertionError("accepted wrong report");}catch(IOException bad){checks++;}
    }
    public static void main(String[] args)throws Exception{
        Path dir=Paths.get(args[0]);int fixtures=0;
        for(Path file:Files.newDirectoryStream(dir,"*.mcsr")){
            String label=file.getFileName().toString().replace(".mcsr","");
            byte[] bytes=Files.readAllBytes(file);
            int[] report=load(dir.resolve(label+".i32"));
            String text=TypedSectionInspector.describe(bytes,report);fixtures++;
            if(label.startsWith("bad_"))check(text.contains("未接受")&&!text.contains("已知可生成面"));
            else if(report[2]==16)check(text.contains("未构建")&&text.contains("不支持")&&!text.contains("已知可生成面"));
            else check(text.contains("UNIT 网格检查通过")&&text.contains("未知邻区暂缓"));
        }
        byte[] rock=Files.readAllBytes(dir.resolve("state03.mcsr"));
        int[] r=load(dir.resolve("state03.i32"));
        check(r[1]==0&&r[2]==0&&r[14]==0&&r[15]==1536);
        for(int i=0;i<r.length;i++){int[] wrong=r.clone();wrong[i]++;reject(rock,wrong);}
        reject(rock,null);reject(rock,Arrays.copyOf(r,91));reject(rock,Arrays.copyOf(r,93));
        reject(Arrays.copyOf(rock,4119),r);reject(Arrays.copyOf(rock,4121),r);
        byte[] wrongFile=rock.clone();wrongFile[20]=1;reject(wrongFile,r);
        byte[] other=Files.readAllBytes(dir.resolve("unsupported_sparse.mcsr"));
        int[] u=load(dir.resolve("unsupported_sparse.i32"));
        check(u[1]==0&&u[2]==16&&u[16]==40&&u[17]==4&&u[18]==7&&u[19]==12);
        for(int i:new int[]{14,15,16,17,18,19}){int[] wrong=u.clone();wrong[i]++;reject(other,wrong);}
        // Malformed import report must not carry data or pretend mesh was constructed.
        byte[] bad=Files.readAllBytes(dir.resolve("bad_crc.mcsr"));int[] badReport=load(dir.resolve("bad_crc.i32"));
        check(badReport[1]==11);
        for(int i=2;i<badReport.length;i++){int[] wrong=badReport.clone();wrong[i]++;reject(bad,wrong);}
        System.out.println("PASS real "+fixtures+" Rust report fixtures and "+checks+" Java consistency/rejection assertions");
    }
}
'''
with tempfile.TemporaryDirectory() as td:
    t=Path(td)
    rlib=t/"libtyped_core_safe.rlib"
    subprocess.run([rustc,"--edition=2024","--crate-name","typed_core_safe","--crate-type=rlib","-C","opt-level=2",str(native/"typed_core_safe.rs"),"-o",str(rlib)],check=True)
    h=t/"inspect.rs"
    h.write_text('#[path="'+str(native/"typed_inspector.rs")+'"] mod typed_inspector;\n'
      +'fn main(){use std::io::{Read,Write};let mut bytes=Vec::new();std::io::stdin().read_to_end(&mut bytes).unwrap();let mut out=[-777i32;92];'
      +'assert_eq!(unsafe{typed_inspector::voxel_inspect_typed_section(bytes.as_ptr(),bytes.len(),out.as_mut_ptr(),out.len())},1);let mut stdout=std::io::stdout();for v in out{stdout.write_all(&v.to_le_bytes()).unwrap();}}\n')
    cli=t/"inspect"
    subprocess.run([rustc,"--edition=2024","-C","opt-level=2","--extern","typed_core_safe="+str(rlib),str(h),"-o",str(cli)],check=True)
    for name,blob in fixtures:
        (t/(name+".mcsr")).write_bytes(blob)
        result=subprocess.check_output([str(cli)],input=blob)
        if len(result)!=92*4:raise AssertionError(name)
        (t/(name+".i32")).write_bytes(result)
    f=t/"TypedFixture.java";f.write_text(code,encoding="utf8")
    javac=shutil.which("javac")
    compiler=[javac] if javac else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
    subprocess.run(compiler+["-encoding","UTF-8","-d",str(t),str(java),str(java.with_name("TypedPreviewHandoff.java")),str(f)],check=True)
    subprocess.run(["java","-cp",str(t),"io.opencore.voxelpreview.TypedFixture",str(t)],check=True)
