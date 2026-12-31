package io.opencore.voxelpreview;

import java.io.IOException;
import java.util.zip.CRC32;

/** Isolated, read-only MCSR v1 inspector. No GL context, game world, save or network mutation. */
final class TypedSectionInspector {
    static final int FILE_BYTES=4120, CELLS=4096, STATES=72, HEADER=20, WORDS=92;
    private static native int[] nativeInspectTypedSection(byte[] section);
    private TypedSectionInspector(){}

    static final class Result {
        final String text;
        private TypedPreviewHandoff.Payload preview;
        Result(String text,TypedPreviewHandoff.Payload preview){this.text=text;this.preview=preview;}
        static Result message(String text){return new Result(text,null);}
        boolean canPreview(){return preview!=null;}
        int knownFaces(){return preview==null?-1:preview.knownFaces;}
        TypedPreviewHandoff.Payload takePreview(){TypedPreviewHandoff.Payload result=preview;preview=null;return result;}
        void discardPreview(){preview=null;}
    }
    private static int[] nativeReport(byte[] bytes)throws IOException{
        if(bytes==null||bytes.length!=FILE_BYTES)throw new IOException("MCSR length");
        System.loadLibrary("voxelpreview");
        return nativeInspectTypedSection(bytes);
    }
    static String inspect(byte[] bytes)throws IOException {
        return describe(bytes,nativeReport(bytes));
    }
    static Result inspectForPreview(byte[] bytes)throws IOException {
        int[] nativeReport=nativeReport(bytes);
        String text=describe(bytes,nativeReport);
        // Only a completely verified successful UNIT mesh gets the read-only preview offer.
        return new Result(text,TypedPreviewHandoff.fromVerified(bytes,nativeReport));
    }

    /** Trust native success only when its fixed report agrees with the input and conservative UNIT counts. */
    static String describe(byte[] bytes,int[] r)throws IOException {
        require(bytes!=null&&bytes.length==FILE_BYTES,"file size");
        require(r!=null&&r.length==WORDS,"report length");
        require(r[0]==1&&r[6]==1&&r[7]==STATES,"report schema");
        require(r[1]>=0&&r[1]<=27,"import status");
        if(r[1]!=0){
            require(r[2]==-1,"mesh ran after import failure");
            for(int i=3;i<WORDS;i++)if(i!=6&&i!=7)require(r[i]==-1,"import failure sentinel");
            return "原生类型化核心未接受文件。MCSR 导入校验："+status(r[1])+
                "（"+r[1]+"）。未进行网格构建，也没有导入任何世界。";
        }

        // The payload is 4096 registry bytes, not a VXL1 game save or a raw Minecraft chunk.
        require(bytes[0]=='M'&&bytes[1]=='C'&&bytes[2]=='S'&&bytes[3]=='R'
            &&bytes[4]==1&&bytes[5]==1&&bytes[6]==0&&bytes[7]==0,"file header");
        CRC32 crc=new CRC32();crc.update(bytes,0,FILE_BYTES-4);
        require(crc.getValue()==(i32le(bytes,FILE_BYTES-4)&0xffffffffL),"file checksum");
        for(int axis=0;axis<3;axis++){
            int origin=i32le(bytes,8+axis*4);
            require(origin>=-30000000&&origin<=30000000&&origin%16==0&&r[3+axis]==origin,"origin");
        }
        require(r[8]==CELLS,"cell count");
        int[] counts=new int[STATES];
        for(int i=0;i<CELLS;i++){
            int id=bytes[HEADER+i]&255;require(id<STATES,"state ID");counts[id]++;
        }
        int kinds=0,air=0;boolean hasUnsupported=false;
        for(int i=0;i<STATES;i++){
            require(r[20+i]==counts[i],"histogram mismatch");
            if(counts[i]>0){kinds++;if(!supported(i))hasUnsupported=true;}
            if(i<=2)air+=counts[i];
        }
        require(r[9]==kinds&&r[10]==air&&r[11]==CELLS-air,"counts");
        require(r[12]==(kinds==1?0:1)&&r[13]==(kinds==1?0:CELLS),"dense storage");
        require(r[2]>=0&&r[2]<=27,"mesh status");
        StringBuilder text=new StringBuilder("MCSR v1 原生类型化区块检查通过（只读）");
        text.append("\n原点：").append(r[3]).append(", ").append(r[4]).append(", ").append(r[5])
            .append("\n登记表 v1 · 72 种状态 ID · 16³ / 4096 位置")
            .append("\n当前不同状态：").append(r[9]).append("；空气：").append(r[10]).append("；非空气：").append(r[11])
            .append("\n存储：").append(r[12]==0?"均一":"密集").append("；逻辑密集载荷 ").append(r[13])
            .append(" B（非进程 PSS/GPU 内存）");
        if(r[2]==0){
            require(!hasUnsupported,"unsupported cells reported rendered");
            require(r[16]==-1&&r[17]==-1&&r[18]==-1&&r[19]==-1,"empty unsupported detail");
            // Independent count-only cross-check; native generates the reported UNIT mesh.
            // Every outside neighbor of this isolated section is unknown; never treat that as air.
            int faces=0,deferred=0;
            for(int y=0;y<16;y++)for(int z=0;z<16;z++)for(int x=0;x<16;x++){
                int at=x+16*z+256*y;
                if((bytes[HEADER+at]&255)<=2)continue;
                if(x==0)deferred++;else if((bytes[HEADER+at-1]&255)<=2)faces++;
                if(x==15)deferred++;else if((bytes[HEADER+at+1]&255)<=2)faces++;
                if(z==0)deferred++;else if((bytes[HEADER+at-16]&255)<=2)faces++;
                if(z==15)deferred++;else if((bytes[HEADER+at+16]&255)<=2)faces++;
                if(y==0)deferred++;else if((bytes[HEADER+at-256]&255)<=2)faces++;
                if(y==15)deferred++;else if((bytes[HEADER+at+256]&255)<=2)faces++;
            }
            require(r[14]==faces&&r[15]==deferred,"UNIT face/deferred counts");
            text.append("\n\nUNIT 网格检查通过（仅受支持的全立方方块）")
                .append("\n已知可生成面/四边形：").append(r[14])
                .append("\n未知邻区暂缓的边界面：").append(r[15])
                .append("（外部区块未提供，不当作空气；暂缓面不生成）");
        }else{
            require(r[14]==-1&&r[15]==-1,"failed mesh counts");
            if(r[2]==16){
                int id=r[16],x=r[17],y=r[18],z=r[19];
                require(id>=0&&id<STATES&&!supported(id)&&x>=0&&x<16&&y>=0&&y<16&&z>=0&&z<16
                       &&(bytes[HEADER+x+16*z+256*y]&255)==id,"unsupported detail");
                text.append("\n\nUNIT 网格未构建：不支持该状态的形状/渲染行为。")
                    .append("\n状态 ID ").append(id).append("（").append(stateFamily(id)).append("）")
                    .append("，局部坐标 ").append(x).append(", ").append(y).append(", ").append(z)
                    .append("。保留类型化存储结果，不替换成不透明立方体，也不报告错误网格。");
            }else{
                require(r[16]==-1&&r[17]==-1&&r[18]==-1&&r[19]==-1,"failed mesh sentinel");
                text.append("\n\nUNIT 网格未构建：").append(status(r[2])).append("（").append(r[2]).append("）。无网格数据。");
            }
        }
        text.append("\n\n登记表 ID 直方图（ID:格数）");
        int printed=0;
        for(int i=0;i<STATES;i++)if(counts[i]>0){
            if(printed++%4==0)text.append("\n");
            else text.append("  ");
            text.append(i).append(':').append(r[20+i]);
        }
        text.append("\n\n这是隔离的类型化核心存储与网格诊断，不是完整 Minecraft、光照/红石/模组行为或游戏帧率验证。不导入当前原创世界，不修改 VXL1 存档，不发送数据。");
        return text.toString();
    }
    private static boolean supported(int id){return id>=0&&(id<=6||id>=9&&id<=11);}
    private static String stateFamily(int id){
        if(id==0)return "air";if(id==1)return "cave_air";if(id==2)return "void_air";
        if(id==3)return "stone";if(id==4)return "dirt";if(id==5)return "sand";if(id==6)return "emerald_block";
        if(id<=8)return "grass_block";if(id<=11)return "oak_log";if(id<=39)return "oak_leaves";
        if(id<=63)return "lever";return "snow";
    }
    private static int i32le(byte[] bytes,int at){
        return (bytes[at]&255)|((bytes[at+1]&255)<<8)|((bytes[at+2]&255)<<16)|(bytes[at+3]<<24);
    }
    private static void require(boolean okay,String reason)throws IOException{if(!okay)throw new IOException("typed report invalid: "+reason);}
    private static final String[] STATUS={
        "通过","区块未知/缺失","坐标无效","区块原点无效","区块预算限制","密集存储预算限制","重复区块",
        "分配失败","MCSR 无效","长度错误","头部/版本错误","CRC 校验失败","记录顺序无效","状态 ID 无效",
        "标记无效","非规范编码","不支持的形状/状态","模式无效","没有可用网格","范围无效","句柄不存在",
        "句柄限制","忙","传输不存在","传输未完成","参数无效","内部错误","传输预算限制"
    };
    static String status(int code){return code>=0&&code<STATUS.length?STATUS[code]:"未知错误";}
}
