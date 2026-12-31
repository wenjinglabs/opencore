package io.opencore.voxelpreview;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.IOException;
import java.util.zip.CRC32;

/** Read-only inspection of the fixed original VXL1 format. No native load, world mutation or Minecraft import. */
final class WorldBackup {
    static final int HEADER=12, WIDTH=32, HEIGHT=24, DEPTH=32, VOLUME=WIDTH*HEIGHT*DEPTH;
    static final int MAX_ID=6, VXL_BYTES=HEADER+VOLUME/2+4, MAX_RAW_BYTES=64*1024;

    static final class Invalid extends IOException {
        final String code;
        Invalid(String code){super(code);this.code=code;}
    }
    static final class Info {
        final long seed;
        final int solidBlocks;
        Info(long seed,int solidBlocks){this.seed=seed;this.solidBlocks=solidBlocks;}
        String description(){return WIDTH+" × "+HEIGHT+" × "+DEPTH+" 个方块位置；非空气 "+solidBlocks+" 个；种子 "+seed+"；VXL1 v1 CRC32/方块 ID 校验通过。";}
    }
    static final class Committed {
        final byte[] bytes;
        final Info info; // null means raw corrupt committed bytes, not a valid VXL1 file.
        final String invalidCode;
        final boolean legacyBackup;
        Committed(byte[] bytes,Info info,String invalidCode,boolean legacyBackup){
            this.bytes=bytes;this.info=info;this.invalidCode=invalidCode;this.legacyBackup=legacyBackup;
        }
    }
    private WorldBackup(){}

    static Info inspect(byte[] bytes)throws Invalid {
        if(bytes==null||bytes.length!=VXL_BYTES)throw new Invalid("length");
        if(bytes[0]!='V'||bytes[1]!='X'||bytes[2]!='L'||bytes[3]!='1' ||
                (bytes[4]&255)!=1||(bytes[5]&255)!=WIDTH||(bytes[6]&255)!=HEIGHT||(bytes[7]&255)!=DEPTH)
            throw new Invalid("header");
        final int end=bytes.length-4;
        CRC32 crc=new CRC32();crc.update(bytes,0,end);
        if(crc.getValue()!=u32le(bytes,end))throw new Invalid("checksum");
        int solid=0;
        for(int i=HEADER;i<end;i++){
            int v=bytes[i]&255,lo=v&15,hi=v>>>4;
            if(lo>MAX_ID||hi>MAX_ID)throw new Invalid("block");
            if(lo!=0)solid++;
            if(hi!=0)solid++;
        }
        return new Info(u32le(bytes,8),solid);
    }
    private static long u32le(byte[] bytes,int at){
        return ((long)bytes[at]&255)|(((long)bytes[at+1]&255)<<8)|(((long)bytes[at+2]&255)<<16)|(((long)bytes[at+3]&255)<<24);
    }
    static String explain(String code){
        switch(code){
            case "length":return "文件长度不符合固定 12,304 字节的 VXL1，或超出读取上限。";
            case "header":return "不是受支持的 VXL1 v1 / 32×24×32 原创世界。";
            case "checksum":return "CRC32 未通过，文件可能已损坏。";
            case "block":return "存在不支持的方块状态 ID。";
            case "incomplete":return "只有未提交的临时存档，没有可导出的已提交存档。";
            default:return "无法读取或确认文件内容。";
        }
    }
    /** Read at most limit+1 bytes. Oversized input fails rather than accepting a valid prefix. */
    static byte[] boundedRead(InputStream in,int limit)throws IOException {
        if(in==null||limit<0||limit>MAX_RAW_BYTES)throw new IOException("invalid read");
        ByteArrayOutputStream out=new ByteArrayOutputStream(Math.min(limit,4096));
        byte[] buf=new byte[2048];
        for(;;){
            int room=limit-out.size();
            int n=in.read(buf,0,Math.min(buf.length,room+1));
            if(n<0)break;
            if(n==0)throw new IOException("non-progressing stream");
            if(n>room)throw new Invalid("length");
            out.write(buf,0,n);
        }
        return out.toByteArray();
    }
    /**
     * Read the last logical committed AtomicFile without calling AtomicFile.openRead(),
     * which could migrate a legacy .bak or delete an incomplete .new as a recovery side effect.
     * A legacy .bak is the old committed logical save; modern .new alone is not a commit.
     * No rename, delete or write takes place here.
     */
    static Committed readCommitted(File privateFiles)throws IOException {
        File base=new File(privateFiles,"voxel-world.bin");
        File legacy=new File(privateFiles,"voxel-world.bin.bak");
        File temp=new File(privateFiles,"voxel-world.bin.new");
        boolean useLegacy=legacy.exists();
        File selected=useLegacy?legacy:base;
        if(!selected.exists()){
            if(temp.exists())throw new Invalid("incomplete");
            return null;
        }
        if(!selected.isFile()||java.nio.file.Files.isSymbolicLink(selected.toPath()))
            throw new IOException("committed slot unreadable");
        final byte[] data;
        try(FileInputStream in=new FileInputStream(selected)){data=boundedRead(in,MAX_RAW_BYTES);}
        try{return new Committed(data,inspect(data),null,useLegacy);}
        catch(Invalid invalid){return new Committed(data,null,invalid.code,useLegacy);}
    }
}
