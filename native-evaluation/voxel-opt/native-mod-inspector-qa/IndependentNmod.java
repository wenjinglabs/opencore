package io.opencore.voxelpreview;
import java.util.*;
import java.nio.charset.StandardCharsets;
import java.lang.reflect.Method;
import java.nio.file.*;
import java.io.IOException;
public final class IndependentNmod {
 static byte[] ascii(String s){return s.getBytes(StandardCharsets.US_ASCII);}
 static int u16(byte[] b,int n){return (b[n]&255)|((b[n+1]&255)<<8);}
 static void ck(boolean x){if(!x)throw new AssertionError();}
 static Method raw;
 static byte[] run(byte[] b)throws Exception{return(byte[])raw.invoke(null,(Object)b);}
 static void rejected(byte[] selected,byte[] a)throws Exception{try{NativeModInspector.describe(selected,a);throw new AssertionError("accepted broken report");}catch(IOException ok){}}
 public static void main(String[] args)throws Exception {
  System.loadLibrary("voxelpreview");
  raw=NativeModInspector.class.getDeclaredMethod("nativeInspectNativeMod",byte[].class);raw.setAccessible(true);
  byte[] sample=Files.readAllBytes(Path.of(args[0]));
  ck(Arrays.equals(sample,NativeModInspector.sampleBytes()));
  byte[] base=run(sample);ck(NativeModInspector.describe(sample,base).contains("原生 Rust NMOD1 声明检查通过"));
  int valid=0,invalid=0;
  Random rng=new Random(0x21357);
  for(int j=0;j<320;j++) {
   String owner="review_"+j, block=owner+":terrain/sub_"+j, a=owner+":a",b=owner+":b",recipe=owner+":r";
   String hdr="NMOD1\t"+owner+"\t"+(j%2==0?"0.0.0":"65535.65535.65535")+"\n";
   ArrayList<String> lines=new ArrayList<>(List.of("block\t"+block+"\tstorage_only","state\t"+block+(j%3==0?"":"\tz=domain:value\ta=path/a.b-c"),"item\t"+a+"\t4\tplain","item\t"+b+"\t64\tblock_state\t"+block+(j%3==0?"":"\ta=path/a.b-c\tz=domain:value"),"recipe\t"+recipe+"\tshapeless\t"+b+"\t1\t"+a+"=1"));
   String text=hdr+String.join("\n",lines)+(j%2==0?"\n":"");
   byte[] sel=ascii(text);byte[] r=run(sel);ck(u16(r,4)==0&&u16(r,10)==1&&u16(r,12)==2&&u16(r,14)==1);
   String rendered=NativeModInspector.describe(sel,r);ck(rendered.contains(owner)&&rendered.contains("原生 Rust NMOD1 声明检查通过"));
   Collections.shuffle(lines,rng);byte[] perm=ascii(hdr+String.join("\n",lines)+"\n");ck(Arrays.equals(r,run(perm)));ck(NativeModInspector.describe(perm,r).contains("原生 Rust NMOD1 声明检查通过"));
   // Inconsistency between selected input and returned native metadata rejects.
   byte[] changed=ascii(text.replace("NMOD1\t"+owner+"\t","NMOD1\t"+owner+"x\t"));rejected(changed,r);
   // Error and success outputs are never interpreted equivalently.
   byte[] missing=ascii(hdr+"depends\tunknown\t1.0.0\n");byte[] err=run(missing);ck(u16(err,4)==14&&err.length==94&&NativeModInspector.describe(missing,err).contains("未生成"));for(int i=10;i<err.length;i++)ck(err[i]==0);
   valid+=2;invalid++;
  }
  // Boundaries of one valid ASCII file, no accepted prefix.
  String head="NMOD1\tboundary2\t1.0.0\n";
  StringBuilder big=new StringBuilder(head);int count=650,num=65536-head.length();String tail="\t64\tplain\n";
  int basic="item\tboundary2:x0000".length()+tail.length();int remain=num-basic*count;ck(remain>=0&&remain/count<=75);
  for(int i=0;i<count;i++)big.append(String.format(Locale.ROOT,"item\tboundary2:x%04d",i)).append("a".repeat(remain/count+(i<remain%count?1:0))).append(tail);
  byte[] full=ascii(big.toString());ck(full.length==65536&&u16(run(full),4)==0&&NativeModInspector.inspect(full).contains("物品声明：650"));
  ck(u16(run(Arrays.copyOf(full,65537)),4)==1);
  // Native report malformed sentinels/lengths reject before rendering.
  int neg=0;
  for(int cut=0;cut<base.length;cut++){rejected(sample,Arrays.copyOf(base,cut));neg++;}
  for(int off:new int[]{0,4,6,8,10,12,14,16,18,84,85}){byte[] b=base.clone();b[off]^=(byte)0x80;rejected(sample,b);neg++;}
  byte[] b=base.clone();Arrays.fill(b,20,52,(byte)0);rejected(sample,b);neg++;b=base.clone();Arrays.fill(b,52,84,(byte)0);rejected(sample,b);neg++;
  b=Arrays.copyOf(base,base.length+1);rejected(sample,b);neg++;
  byte[] err=run(ascii("NMOD1\tx\t1.0.0\ndepends\ty\t1.0.0\n"));
  for(int off:new int[]{10,16,18,20,52,84,90}){b=err.clone();b[off]=1;rejected(sample,b);neg++;}
  System.out.println("PASS "+valid+" valid actual JNI+production Java reports (permuted metadata), "+invalid+" strict dependency errors/input mismatch, "+neg+" report boundary/tamper rejects; exact 65536-byte/650-item input, 65537 rejected");
 }
}
