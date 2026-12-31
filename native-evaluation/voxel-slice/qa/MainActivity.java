package io.opencore.voxelpreview;
import java.util.Arrays;
import java.util.zip.CRC32;
public class MainActivity {
    static native byte[] nativeSave();
    static native boolean nativeLoad(byte[] data);
    static native int nativeFrame(float dt,float strafe,float fwd,float lx,float ly,int actions);
    static void check(boolean x){if(!x)throw new AssertionError("JNI save/load contract");}
    static void checksum(byte[] data){CRC32 crc=new CRC32();int n=data.length-4;crc.update(data,0,n);long v=crc.getValue();for(int i=0;i<4;i++)data[n+i]=(byte)(v>>(8*i));}
    static void reject(byte[] b,byte[] prior){check(!nativeLoad(b));check(Arrays.equals(nativeSave(),prior));}
    public static void main(String[] args){
        System.load(args[0]);byte[] initial=nativeSave();check(initial!=null&&initial.length==12304);
        check(nativeLoad(initial));check(Arrays.equals(initial,nativeSave()));
        reject(null,initial);reject(new byte[0],initial);reject(new byte[65537],initial);
        reject(Arrays.copyOf(initial,12303),initial);reject(Arrays.copyOf(initial,12305),initial);
        byte[] bad=initial.clone();bad[12303]^=4;reject(bad,initial);
        byte[] invalidId=initial.clone();invalidId[12]|=15;checksum(invalidId);reject(invalidId,initial);
        byte[] invalidVersion=initial.clone();invalidVersion[4]=2;checksum(invalidVersion);reject(invalidVersion,initial);
        byte[] edited=initial.clone();edited[12]=(byte)((edited[12]&0xf0)|((edited[12]&0xf)==0?1:0));checksum(edited);
        check(nativeLoad(edited));check(Arrays.equals(nativeSave(),edited));
        // No EGL context in this test: frame must return not-ready and leave saved world intact.
        check(nativeFrame(Float.NaN,Float.POSITIVE_INFINITY,1f,0f,0f,7)!=0);
        check(Arrays.equals(nativeSave(),edited));check(nativeLoad(initial));check(Arrays.equals(initial,nativeSave()));
        System.out.println("PASS actual host Java/C JNI/Rust load+save roundtrip; invalid input preserves prior world; no EGL context used");
    }
}
