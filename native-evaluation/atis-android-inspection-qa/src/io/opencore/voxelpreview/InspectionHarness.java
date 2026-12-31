package io.opencore.voxelpreview;
import java.io.*;
import java.util.Arrays;
/** Private bounded host test transport. Neither frames nor user data printed. */
public final class InspectionHarness {
    public static void main(String[] args) throws Exception {
        DataInputStream in=new DataInputStream(new BufferedInputStream(System.in));
        DataOutputStream out=new DataOutputStream(new BufferedOutputStream(System.out));
        if(in.readInt()!=0x51414931) throw new IOException("fixture magic");
        int cases=in.readInt();
        if(cases<1||cases>512) throw new IOException("fixture count");
        out.writeInt(0x51414f31);out.writeInt(cases);
        for(int i=0;i<cases;i++) {
            int len=in.readInt(); if(len< -1||len>300000)throw new IOException("fixture length");
            byte[] input=len<0?null:new byte[len];if(input!=null)in.readFully(input);
            byte[] original=input==null?null:input.clone();
            int[] r=AtisInspection.nativeInspectAtis(input);
            if(r==null||r.length!=28||!Arrays.equals(original,input))throw new AssertionError("result or immutable input");
            out.writeInt(r.length);for(int x:r)out.writeInt(x);
        }
        if(in.read()!=-1)throw new IOException("fixture trailing");
        out.flush();
    }
}
