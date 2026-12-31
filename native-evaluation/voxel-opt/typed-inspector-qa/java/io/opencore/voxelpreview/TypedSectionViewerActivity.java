// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.*;
import java.nio.*;
import java.util.zip.CRC32;
/** Host-only JNI binary-name test; distinct from the actual Android Activity. */
public final class TypedSectionViewerActivity {
    private static native int nativeViewerCreate(byte[] section);
    private static native void nativeViewerResize(int w,int h);
    private static native int nativeViewerDraw(float yaw,float pitch,float zoom);
    private static native void nativeViewerRelease();
    static native boolean nativeHostStart();
    static native void nativeHostStop();
    static native boolean nativeHostForeignContext(boolean enabled);
    static native int nativeHostCenterColor();
    private static native long[] nativeHostPixels();
    private static void check(boolean yes,String text){if(!yes)throw new AssertionError(text);}
    private static void crc(byte[] d){CRC32 c=new CRC32();c.update(d,0,4116);ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN).putInt(4116,(int)c.getValue());}
    private static byte[] fixture(int fill,int state){byte[] d=new byte[4120];ByteBuffer b=ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN);
        b.put(new byte[]{'M','C','S','R',1,1,0,0}).putInt(-16).putInt(32).putInt(0);
        Arrays.fill(d,20,4116,(byte)fill);if(state>=0)d[20+8+8*16+8*256]=(byte)state;crc(d);return d;}
    private static long[] draw(float yaw,float pitch,float zoom){check(nativeViewerDraw(yaw,pitch,zoom)==0,"draw");long[] a=nativeHostPixels();check(a!=null&&a.length==2,"actual color readback");return a;}
    public static void main(String[] args)throws Exception{
        System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");
        byte[] live=MainActivity.nativeSave();check(live!=null&&live.length==12304,"VXL save");
        byte[] data=fixture(0,6),solid=fixture(3,-1),unsupported=fixture(0,40),bad=data.clone();bad[20]^=1;
        for(byte[] v:new byte[][]{null,new byte[0],new byte[4119],new byte[4121],new byte[2*1024*1024]})
            check(nativeViewerCreate(v)==9,"exact wrong length before copying");
        check(nativeViewerCreate(data)==100,"valid data without context fails");
        nativeViewerResize(200,200);check(nativeViewerDraw(0f,0f,1f)==101,"inactive no context");nativeViewerRelease();nativeViewerRelease();
        check(nativeHostStart(),"host EGL generation 1");
        check(nativeViewerCreate(unsupported)==16,"unsupported shape reject with context");
        check(nativeViewerCreate(bad)==11,"CRC rejection with context");
        check(nativeViewerCreate(data)==0,"valid native scene");nativeViewerResize(160,120);
        check(nativeViewerDraw(Float.NaN,0f,1f)==102,"invalid camera");
        long[] first=draw(0.75f,0.45f,1f);check(first[0]>0,"nonempty geometry actually draws");
        check(Arrays.equals(first,draw(0.75f,0.45f,1f)),"same camera stable");
        long[] zoomed=draw(0.75f,0.45f,0.75f);check(zoomed[0]>first[0],"zoom changes actual pixel coverage");
        Thread other=new Thread(()->{check(nativeViewerDraw(0,0,1)==101,"other thread inactive");nativeViewerRelease();});
        final Throwable[] error={null};other.setUncaughtExceptionHandler((t,e)->error[0]=e);other.start();other.join();check(error[0]==null,"thread isolation");
        check(Arrays.equals(first,draw(0.75f,0.45f,1f)),"other thread did not alter scene");
        nativeHostStop();check(nativeViewerDraw(0,0,1)==101,"lost context no draw");
        check(nativeHostStart(),"host EGL generation 2");check(nativeViewerCreate(data)==0,"context recreation");nativeViewerResize(160,120);
        check(Arrays.equals(first,draw(0.75f,0.45f,1f)),"context recreation exact color");
        nativeViewerRelease();nativeViewerRelease();check(nativeViewerDraw(0,0,1)==101,"release clears");
        check(nativeViewerCreate(solid)==0,"uniform solid known zero scene");nativeViewerResize(160,120);
        check(draw(0.75f,0.45f,1f)[0]==0,"unknown boundaries sky only");
        nativeViewerRelease();nativeHostStop();check(nativeViewerDraw(0,0,1)==101,"released after context destruction");
        check(Arrays.equals(live,MainActivity.nativeSave()),"viewer touched live save");check(!MainActivity.nativeLoad(data),"no MCSR live load");
        check(Arrays.equals(live,MainActivity.nativeSave())&&MainActivity.nativeLoad(live),"old VXL unchanged");
        System.out.println("PASS integrated Java-JNI-EGL typed viewer: no-context/length/CRC/unsupported/NaN, nonempty pixels="+first[0]+", zoom="+zoomed[0]+", context recreation, thread isolation, deferred sky and VXL unchanged");
    }
}
