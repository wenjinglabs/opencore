package io.opencore.voxelpreview;

import java.io.InputStream;
import java.io.IOException;
import java.util.Arrays;

/** No provider metadata/path trust; read at most MAX+1 actual bytes, fixed bound even unknown length. */
final class BenchmarkPlanBytes {
    private BenchmarkPlanBytes(){}
    static byte[] read(InputStream in)throws IOException{
        if(in==null)throw new IOException("unavailable");
        byte[] b=new byte[BenchmarkPlan.MAX_BYTES+1];int at=0;
        while(at<b.length){
            int n=in.read(b,at,b.length-at);
            if(n<0)break;
            if(n==0){int one=in.read();if(one<0)break;b[at++]=(byte)one;}
            else if(n>b.length-at)throw new IOException("invalid stream");
            else at+=n;
        }
        if(at==0||at>BenchmarkPlan.MAX_BYTES)throw new IOException("length");
        return Arrays.copyOf(b,at);
    }
}
