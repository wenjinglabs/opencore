// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.function.BooleanSupplier;

/** ATIS wire-1, storage registry-2, strict aggregate-only result.
 * Existing Rust decoder is authoritative. No filename, state text, origin,
 * checksum, world handle, or geometry enters the returned Java model. */
final class AtisInspection {
    static final int MAX_INPUT=262144,MIN_INPUT=72,CELLS=4096,BUILTINS=115,WORDS=28;
    enum Kind {OK,NATIVE_REFUSED,REPORT,READ,SIZE,CANCELED,UNAVAILABLE}
    static final class ReadFailure extends IOException {
        final Kind kind;
        ReadFailure(Kind kind){super("ATIS read refused");this.kind=kind;}
    }
    static final class Counts {
        final int entries,used,unused,cells,entriesProps,usedProps,cellsProps,palettePairs,cellPairs;
        private Counts(int[] a,int o){
            entries=a[o];used=a[o+1];unused=a[o+2];cells=a[o+3];entriesProps=a[o+4];usedProps=a[o+5];
            cellsProps=a[o+6];palettePairs=a[o+7];cellPairs=a[o+8];
        }
        private boolean valid(){
            if(entries<0||entries>CELLS||used<0||used>entries||unused!=entries-used||cells<0||cells>CELLS||used>cells||
                (used==0)!=(cells==0)||entriesProps<0||entriesProps>entries||usedProps<0||usedProps>used||usedProps>entriesProps||
                entriesProps-usedProps>unused||cellsProps<0||cellsProps>cells||usedProps>cellsProps||
                used-usedProps>cells-cellsProps||(usedProps==0)!=(cellsProps==0)||(used==usedProps)!=(cells==cellsProps)||
                palettePairs<entriesProps||palettePairs>64*entriesProps||cellPairs<cellsProps||cellPairs>64*cellsProps)return false;
            // Each used property-bearing identity occurs at least once.
            // Count unused keys separately and constrain the additional
            // weighted occurrences without attempting a second decoder.
            int unusedProps=entriesProps-usedProps,extra=cellsProps-usedProps;
            int low=Math.max(usedProps,palettePairs-64*unusedProps),high=Math.min(64*usedProps,palettePairs-unusedProps);
            return low<=high&&cellPairs>=low+extra&&cellPairs<=high+64*extra;
        }
        String text(){
            return "局部调色板条目 "+entries+"（使用 "+used+"，未使用 "+unused+"）\n实际格子 "+cells+
                "\n含属性条目 "+entriesProps+"（已使用 "+usedProps+"），含属性格子 "+cellsProps+
                "\n调色板属性对 "+palettePairs+"；实际格子加权属性对 "+cellPairs;
        }
    }
    static final class Result {
        final Kind kind;
        final int nativeStatus,paletteEntries;
        final Counts mapped,unsupported;
        private Result(Kind k,int nativeStatus,int palette,Counts mapped,Counts unsupported){
            kind=k;this.nativeStatus=nativeStatus;paletteEntries=palette;this.mapped=mapped;this.unsupported=unsupported;
        }
        static Result failure(Kind k){if(k==null||k==Kind.OK||k==Kind.NATIVE_REFUSED)throw new IllegalArgumentException();return new Result(k,-1,-1,null,null);}
        String message(){
            switch(kind){
                case OK:return "ATIS v1 · 储存登记表 v2（115 内置身份）\n4096 格子 · "+paletteEntries+" 个不同局部规范条目（含未使用）\n\n"+
                    "精确储存映射：\n"+mapped.text()+"\n\n未映射储存：\n"+unsupported.text()+
                    "\n\n这里只按经过验证的规范身份统计。映射不代表玩法、渲染、形状或模组兼容；未映射不视为空气或可玩内容。";
                case NATIVE_REFUSED:return "原生 ATIS 严格校验拒绝（固定状态 "+nativeStatus+"）。没有部分统计。";
                case REPORT:return "原生结果未通过一致性检查；没有统计。";
                case READ:return "文档读取未完成；没有统计。";
                case SIZE:return "仅接受 72 字节至 256 KiB 的完整 ATIS 文件。没有统计。";
                case CANCELED:return "检查已取消；没有统计。";
                default:return "原生检查暂不可用；没有统计。";
            }
        }
    }
    private AtisInspection(){}
    // The single new JNI declaration. Native bridge resolves only strict
    // complete selected bytes; no state/reference to an original game.
    private static native int[] nativeInspectAtis(byte[] selected);
    static Result inspect(byte[] exact){
        if(exact==null||exact.length<MIN_INPUT||exact.length>MAX_INPUT)return Result.failure(Kind.SIZE);
        try{
            System.loadLibrary("voxelpreview");
            return checked(nativeInspectAtis(exact),exact.length);
        }catch(RuntimeException|LinkageError unavailable){return Result.failure(Kind.UNAVAILABLE);}
    }
    static Result checked(int[] a,int actualInputLength){
        if(a==null||a.length!=WORDS||a[0]!=1||a[1]<0||a[1]>16||a[2]!=1||a[3]!=2||a[4]!=BUILTINS||a[5]!=MAX_INPUT)
            return Result.failure(Kind.REPORT);
        if(a[1]!=0){
            for(int i=6;i<WORDS;i++)if(a[i]!=-1)return Result.failure(Kind.REPORT);
            return new Result(Kind.NATIVE_REFUSED,a[1],-1,null,null);
        }
        if(actualInputLength<MIN_INPUT||actualInputLength>MAX_INPUT||a[6]!=CELLS||a[7]!=actualInputLength||
            (a[8]!=0&&a[8]!=1)||a[9]<1||a[9]>CELLS)return Result.failure(Kind.REPORT);
        Counts known=new Counts(a,10),unknown=new Counts(a,19);
        if(!known.valid()||!unknown.valid()||known.entries>BUILTINS||known.entries+unknown.entries!=a[9]||
            known.cells+unknown.cells!=CELLS)return Result.failure(Kind.REPORT);
        // Conservative minimum full frame length of those distinct keys,
        // property pairs, exact-width packed indices and claims. No key
        // decoding or registry lookup in Java.
        int bits=32-Integer.numberOfLeadingZeros(a[9]-1);
        int min=68+a[9]*(11+2*a[8])+512*bits+5*(known.palettePairs+unknown.palettePairs);
        if(min>actualInputLength)return Result.failure(Kind.REPORT);
        return new Result(Kind.OK,0,a[9],known,unknown);
    }
    private static void authority(BooleanSupplier stillAllowed)throws ReadFailure{
        if(stillAllowed==null||!stillAllowed.getAsBoolean())throw new ReadFailure(Kind.CANCELED);
    }
    static byte[] readBounded(InputStream in,BooleanSupplier stillAllowed)throws IOException{
        authority(stillAllowed);
        if(in==null)throw new ReadFailure(Kind.READ);
        byte[] buffer=new byte[MAX_INPUT];
        int size=0;
        while(size<MAX_INPUT){
            authority(stillAllowed);
            int n=in.read(buffer,size,MAX_INPUT-size);
            authority(stillAllowed);
            if(n==-1)break;
            if(n<=0||n>MAX_INPUT-size)throw new ReadFailure(Kind.READ);
            size+=n;
        }
        if(size==MAX_INPUT){
            authority(stillAllowed);
            int extra=in.read(); // exactly one extra byte to refuse over cap
            authority(stillAllowed);
            if(extra>=0&&extra<=255)throw new ReadFailure(Kind.SIZE);
            if(extra!=-1)throw new ReadFailure(Kind.READ);
        }
        if(size<MIN_INPUT)throw new ReadFailure(Kind.SIZE);
        return size==MAX_INPUT?buffer:Arrays.copyOf(buffer,size);
    }
}
