package io.opencore.voxelpreview;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.CRC32;
public class BackupIndependentOracle{
 static int n;
 static void check(boolean v){if(!v)throw new AssertionError("case "+n);n++;}
 static void invalid(byte[] b,String code){
  try{WorldBackup.inspect(b);throw new AssertionError("accepted "+code);}catch(WorldBackup.Invalid e){check(e.code.equals(code));}
 }
 static void crc(byte[] b){CRC32 c=new CRC32();c.update(b,0,b.length-4);long v=c.getValue();for(int i=0;i<4;i++)b[b.length-4+i]=(byte)(v>>(8*i));}
 static Map<String,byte[]> files(Path d)throws Exception{
  Map<String,byte[]> m=new TreeMap<>();try(var stream=Files.list(d)){for(Path p:stream.toList())m.put(p.getFileName().toString(),Files.readAllBytes(p));}return m;
 }
 static void unchanged(Path d,Map<String,byte[]> before)throws Exception{
  Map<String,byte[]> after=files(d);check(after.keySet().equals(before.keySet()));for(String s:before.keySet())check(Arrays.equals(before.get(s),after.get(s)));
 }
 public static void main(String[] args)throws Exception{
  Path fixtures=Path.of(args[0]);byte[] base=null;
  try(var stream=Files.list(fixtures)){
   for(Path p:stream.filter(x->x.toString().endsWith(".vxl")).toList()){
    String[] name=p.getFileName().toString().replace(".vxl","").split("-");
    byte[] b=Files.readAllBytes(p);WorldBackup.Info info=WorldBackup.inspect(b);
    check(info.seed==Long.parseUnsignedLong(name[0]));check(info.solidBlocks==Integer.parseInt(name[1]));check(b.length==12304);base=b;
   }
  }
  check(base!=null);
  invalid(null,"length");for(int size:new int[]{0,1,4,8,11,12,12303,12305,65536})invalid(Arrays.copyOf(base,size),"length");
  for(int i=0;i<8;i++){byte[] b=base.clone();b[i]^=1;crc(b);invalid(b,"header");}
  for(int i=8;i<base.length;i+=37){byte[] b=base.clone();b[i]^=1;invalid(b,"checksum");}
  for(int i=12;i<base.length-4;i++){for(int shift:new int[]{0,4}){
    byte[] b=base.clone();b[i]=(byte)(((b[i]&255)&~(15<<shift))|(7<<shift));crc(b);invalid(b,"block");
  }}
  for(int sz:new int[]{0,1,7,2047,2048,2049,12304,65536}){
    byte[] b=new byte[sz];check(Arrays.equals(WorldBackup.boundedRead(new ByteArrayInputStream(b),sz),b));
    try{WorldBackup.boundedRead(new ByteArrayInputStream(new byte[sz+1]),sz);throw new AssertionError("oversize");}
    catch(WorldBackup.Invalid bad){check(bad.code.equals("length"));}
  }
  try{WorldBackup.boundedRead(new InputStream(){public int read(){return 0;}public int read(byte[] b,int off,int count){return 0;}},4096);throw new AssertionError("zero stream");}
  catch(IOException ok){check(true);}
  try{WorldBackup.boundedRead(new ByteArrayInputStream(new byte[0]),65537);throw new AssertionError("bad limit");}
  catch(IOException ok){check(true);}
  Path dir=Files.createTempDirectory("backup-readonly");
  try{
    Path main=dir.resolve("voxel-world.bin"),bak=dir.resolve("voxel-world.bin.bak"),tmp=dir.resolve("voxel-world.bin.new");
    check(WorldBackup.readCommitted(dir.toFile())==null);check(files(dir).isEmpty());
    Files.write(tmp,base);var before=files(dir);
    try{WorldBackup.readCommitted(dir.toFile());throw new AssertionError("new only accepted");}catch(WorldBackup.Invalid x){check(x.code.equals("incomplete"));}unchanged(dir,before);
    Files.write(main,base);before=files(dir);var committed=WorldBackup.readCommitted(dir.toFile());check(committed.info!=null&&!committed.legacyBackup&&Arrays.equals(committed.bytes,base));unchanged(dir,before);
    byte[] legacy=base.clone();legacy[8]^=1;crc(legacy);Files.write(bak,legacy);before=files(dir);
    committed=WorldBackup.readCommitted(dir.toFile());check(committed.info!=null&&committed.legacyBackup&&Arrays.equals(committed.bytes,legacy));unchanged(dir,before);
    legacy[20]^=1;Files.write(bak,legacy);before=files(dir);
    committed=WorldBackup.readCommitted(dir.toFile());check(committed.info==null&&committed.legacyBackup&&committed.invalidCode.equals("checksum"));check(Arrays.equals(committed.bytes,legacy));unchanged(dir,before);
    Files.delete(bak);Files.write(main,new byte[65536]);before=files(dir);committed=WorldBackup.readCommitted(dir.toFile());check(committed.info==null&&committed.bytes.length==65536);unchanged(dir,before);
    Files.write(main,new byte[65537]);before=files(dir);
    try{WorldBackup.readCommitted(dir.toFile());throw new AssertionError("oversize committed");}catch(WorldBackup.Invalid x){check(x.code.equals("length"));}unchanged(dir,before);
   }finally{try(var stream=Files.list(dir)){for(Path p:stream.toList())Files.delete(p);}Files.delete(dir);}
  System.out.println("PASS "+n+" independent native source fixtures + malformed VXL1 nibble/CRC/limits and read-only atomic-file combinations");
 }
}
