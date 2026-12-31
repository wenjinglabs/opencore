#!/usr/bin/env python3
"""Actual VXL1 Java validator + read-only committed-file and picker gate tests.
Optionally compile/read fixture from real Rust world module if RUSTC supplied.
"""
from pathlib import Path
import tempfile,subprocess,shutil,os
root=Path(__file__).resolve().parents[1]
source=root/"src/io/opencore/voxelpreview/WorldBackup.java"
gate=source.with_name("WorldDocumentGate.java")
test=r'''
package io.opencore.voxelpreview;
import java.nio.file.*;
import java.io.*;
import java.util.*;
import java.util.zip.CRC32;
public class BackupFixture {
    static int checks;
    static void check(boolean ok){if(!ok)throw new AssertionError("case "+checks);checks++;}
    interface Task {void run()throws Exception;}
    static void reject(Task t,String code)throws Exception{
        try{t.run();throw new AssertionError("accepted invalid "+code);}
        catch(WorldBackup.Invalid bad){check(code.equals(bad.code));}
    }
    static void rejectIO(Task t)throws Exception{
        try{t.run();throw new AssertionError("accepted invalid IO");}
        catch(IOException bad){checks++;}
    }
    static byte[] valid(long seed){
        byte[] b=new byte[WorldBackup.VXL_BYTES];b[0]='V';b[1]='X';b[2]='L';b[3]='1';
        b[4]=1;b[5]=32;b[6]=24;b[7]=32;
        for(int i=0;i<4;i++)b[8+i]=(byte)(seed>>>(8*i));
        for(int i=12;i<b.length-4;i++)b[i]=(byte)((i%7)|(((i+2)%7)<<4));
        checksum(b);return b;
    }
    static void checksum(byte[] b){
        CRC32 c=new CRC32();c.update(b,0,b.length-4);long crc=c.getValue();
        for(int i=0;i<4;i++)b[b.length-4+i]=(byte)(crc>>>(i*8));
    }
    static void exact(Path f,byte[] expected)throws Exception{check(Files.exists(f)&&Arrays.equals(Files.readAllBytes(f),expected));}
    static void cleanup(Path p)throws Exception{Files.deleteIfExists(p);}
    public static void main(String[] args)throws Exception {
        byte[] sample=valid(0xffffffffL),alt=valid(9L);
        WorldBackup.Info metadata=WorldBackup.inspect(sample);
        check(WorldBackup.VXL_BYTES==12304&&metadata.seed==4294967295L&&metadata.solidBlocks>0);
        check(metadata.description().contains("CRC32"));
        reject(()->WorldBackup.inspect(null),"length");
        reject(()->WorldBackup.inspect(Arrays.copyOf(sample,sample.length-1)),"length");
        reject(()->WorldBackup.inspect(Arrays.copyOf(sample,sample.length+1)),"length");
        for(int p=0;p<8;p++){byte[] bad=sample.clone();bad[p]^=1;checksum(bad);reject(()->WorldBackup.inspect(bad),"header");}
        byte[] crcBad=sample.clone();crcBad[crcBad.length-1]^=1;reject(()->WorldBackup.inspect(crcBad),"checksum");
        byte[] corruptPayload=sample.clone();corruptPayload[100]^=1;reject(()->WorldBackup.inspect(corruptPayload),"checksum");
        for(int badId=7;badId<=15;badId++){
            byte[] low=sample.clone(),high=sample.clone();
            low[12]=(byte)badId;checksum(low);high[12]=(byte)(badId<<4);checksum(high);
            reject(()->WorldBackup.inspect(low),"block");reject(()->WorldBackup.inspect(high),"block");
        }
        check(Arrays.equals(sample,WorldBackup.boundedRead(new ByteArrayInputStream(sample),WorldBackup.VXL_BYTES)));
        reject(()->WorldBackup.boundedRead(new ByteArrayInputStream(Arrays.copyOf(sample,sample.length+1)),WorldBackup.VXL_BYTES),"length");
        reject(()->WorldBackup.boundedRead(new ByteArrayInputStream(new byte[65537]),65536),"length");
        rejectIO(()->WorldBackup.boundedRead(new InputStream(){public int read(){return -1;}public int read(byte[] b,int o,int l){return 0;}},12304));
        check(WorldBackup.boundedRead(new ByteArrayInputStream(new byte[0]),65536).length==0);
        Path dir=Paths.get(args[0]),base=dir.resolve("voxel-world.bin"),bak=dir.resolve("voxel-world.bin.bak"),temp=dir.resolve("voxel-world.bin.new");
        check(WorldBackup.readCommitted(dir.toFile())==null);
        byte[] partial=new byte[]{1,2,3};
        Files.write(temp,partial);reject(()->WorldBackup.readCommitted(dir.toFile()),"incomplete");exact(temp,partial);
        Files.write(base,sample);
        WorldBackup.Committed committed=WorldBackup.readCommitted(dir.toFile());
        check(!committed.legacyBackup&&committed.info.seed==4294967295L);
        exact(base,sample);exact(temp,partial);
        // Old AtomicFile migration is NOT invoked by export. Both base and backup bytes survive.
        Files.write(bak,alt);
        committed=WorldBackup.readCommitted(dir.toFile());
        check(committed.legacyBackup&&committed.info.seed==9&&Arrays.equals(committed.bytes,alt));
        exact(bak,alt);exact(base,sample);exact(temp,partial);
        Files.write(bak,crcBad);
        committed=WorldBackup.readCommitted(dir.toFile());
        check(committed.info==null&&"checksum".equals(committed.invalidCode)&&Arrays.equals(committed.bytes,crcBad));
        exact(bak,crcBad);exact(base,sample);
        cleanup(bak);cleanup(temp);
        Files.write(base,new byte[0]);
        committed=WorldBackup.readCommitted(dir.toFile());check(committed.info==null&&committed.bytes.length==0);exact(base,new byte[0]);
        byte[] huge=new byte[65537];Files.write(base,huge);
        reject(()->WorldBackup.readCommitted(dir.toFile()),"length");exact(base,huge);
        cleanup(base);
        // Reject symlink masquerading as a committed world; do not read a different private record.
        Path secret=dir.resolve("unrelated.bin");Files.write(secret,new byte[]{7,8,9});
        Files.createSymbolicLink(base,secret);
        rejectIO(()->WorldBackup.readCommitted(dir.toFile()));
        exact(secret,new byte[]{7,8,9});check(Files.isSymbolicLink(base));cleanup(base);cleanup(secret);
        WorldDocumentGate g=new WorldDocumentGate();
        check(!g.busy()&&!g.suppressAutosave(false)&&g.suppressAutosave(true));
        check(!g.startExport(crcBad)&&!g.busy());
        check(g.startExport(sample)&&g.busy()&&g.suppressAutosave(false));
        check(!g.startInspection()&&!g.finishInspection(true)&&g.busy());
        check(g.finishExport(false)==null&&!g.busy()&&!g.suppressAutosave(false));
        byte[] original=sample.clone();check(g.startExport(original));original[0]=0;
        check(Arrays.equals(g.finishExport(true),sample)&&!g.busy());
        check(g.finishExport(true)==null);
        check(g.startInspection()&&g.suppressAutosave(false));
        check(!g.finishInspection(false)&&!g.busy()&&!g.suppressAutosave(false));
        check(g.startInspection()&&g.finishInspection(true)&&!g.busy());
        check(g.startExport(sample));g.clear();check(g.finishExport(true)==null&&!g.busy());
        if(args.length>1){
            byte[] actual=Files.readAllBytes(Paths.get(args[1]));
            WorldBackup.Info rust=WorldBackup.inspect(actual);
            check(rust.seed==0x87654321L&&rust.solidBlocks>0);
        }
        System.out.println("PASS "+checks+" VXL1, read-only recovery, bounded input and cancellation assertions"+(args.length>1?"; real Rust fixture":""));
    }
}
'''
with tempfile.TemporaryDirectory() as td:
    t=Path(td);(t/"files").mkdir()
    fixture=t/"BackupFixture.java";fixture.write_text(test,encoding="utf8")
    javac=shutil.which("javac")
    compiler=[javac] if javac else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
    subprocess.run(compiler+["-encoding","UTF-8","-d",str(t),str(source),str(gate),str(fixture)],check=True)
    args=[str(t/"files")]
    rustc=os.environ.get("RUSTC")
    if rustc:
        world=root.parent/"native/world.rs"
        rust=t/"fixture.rs"
        rust.write_text(f'#[path={str(world)!r}] mod world;'.replace("'",'"')+'\nfn main(){ use std::io::Write; std::io::stdout().write_all(&world::World::new(0x87654321).save()).unwrap(); }\n')
        exe=t/"native-fixture"
        subprocess.run([rustc,"--edition=2024","-A","dead_code",str(rust),"-o",str(exe)],check=True)
        binary=t/"rust-world.vxl"
        binary.write_bytes(subprocess.check_output([str(exe)]))
        args.append(str(binary))
    subprocess.run(["java","-cp",str(t),"io.opencore.voxelpreview.BackupFixture"]+args,check=True)
