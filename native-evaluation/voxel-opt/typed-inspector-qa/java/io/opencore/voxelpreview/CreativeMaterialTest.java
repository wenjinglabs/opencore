// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.*;
import java.util.Arrays;
import java.util.zip.CRC32;
/** Actual host-JNI game GLSurfaceView-equivalent thread with an EGL pbuffer. */
public final class CreativeMaterialTest{
    private static final int SIZE=12304;
    private static void check(boolean ok,String msg){if(!ok)throw new AssertionError(msg);}
    private static void crc(byte[] d){CRC32 c=new CRC32();c.update(d,0,SIZE-4);ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN).putInt(SIZE-4,(int)c.getValue());}
    private static void set(byte[]d,int x,int y,int z,int id){
        int i=(y*32+z)*32+x,at=12+i/2,shift=(i%2)*4;
        d[at]=(byte)(((d[at]&255)&~(15<<shift))|(id<<shift));
    }
    private static byte[] flat(){
        byte[] d=new byte[SIZE];ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN)
            .put(new byte[]{'V','X','L','1',1,32,24,32}).putInt(9);
        for(int x=0;x<32;x++)for(int z=0;z<32;z++)set(d,x,0,z,1);
        set(d,16,2,13,3);crc(d);return d;
    }
    private static void enter(){
        check(TypedSectionViewerActivity.nativeHostStart(),"host EGL context");
        check(MainActivity.nativeSurfaceCreated(),"actual native game renderer");
        MainActivity.nativeResize(160,120);
    }
    public static void main(String[] args)throws Exception{
        System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");
        byte[] initial=MainActivity.nativeSave();check(initial!=null&&initial.length==SIZE,"old VXL ABI");
        check(MainActivity.nativeGetMaterial()==0&&!MainActivity.nativeSetMaterial(4),"inactive before GL");
        check(Arrays.equals(initial,MainActivity.nativeSave()),"inactive no world changes");
        enter();check(MainActivity.nativeGetMaterial()==1,"actual new-process default 1");
        byte[] fixture=flat();
        for(int id=1;id<=6;id++){
            check(MainActivity.nativeLoad(fixture),"old independently encoded VXL load");
            check(MainActivity.nativeSetMaterial(id)&&MainActivity.nativeGetMaterial()==id,"valid "+id);
            check(Arrays.equals(fixture,MainActivity.nativeSave()),"selection alone no save changes");
            for(int bad:new int[]{Integer.MIN_VALUE,-257,-1,0,7,255,256,257,Integer.MAX_VALUE}){
                check(!MainActivity.nativeSetMaterial(bad)&&MainActivity.nativeGetMaterial()==id,"invalid rejected "+bad);
                check(Arrays.equals(fixture,MainActivity.nativeSave()),"invalid selection no world changes");
            }
            if(id==6)check(MainActivity.nativeSetPacked(true),"optional renderer path");
            // Load resets camera pitch to -0.24; exact same existing placement
            // pulse, lookY=-0.24 -> horizontal ray into independently known target.
            check(MainActivity.nativeFrame(0f,0f,0f,0f,-0.24f,2)==0,"actual deliberate place");
            byte[] edited=fixture.clone();set(edited,16,2,14,id);crc(edited);
            check(Arrays.equals(edited,MainActivity.nativeSave()),"only selected block written "+id);
            check(MainActivity.nativeLoad(edited)&&MainActivity.nativeGetMaterial()==id,"load retains selected control");
            check(Arrays.equals(edited,MainActivity.nativeSave()),"placed block VXL reload exact");
            // Remove wins even if place also pulsed; original hit fixture remains.
            check(MainActivity.nativeFrame(0f,0f,0f,0f,-0.24f,3)==0,"actual remove priority");
            check(Arrays.equals(fixture,MainActivity.nativeSave()),"target removed only");
            if(id==6)check(MainActivity.nativeSetPacked(false),"restore original renderer");
        }
        final Throwable[] fail={null};
        Thread other=new Thread(()->check(MainActivity.nativeGetMaterial()==0&&!MainActivity.nativeSetMaterial(2),"wrong thread inactive"));
        other.setUncaughtExceptionHandler((t,e)->fail[0]=e);other.start();other.join();
        check(fail[0]==null&&MainActivity.nativeGetMaterial()==6,"other thread no change");
        check(TypedSectionViewerActivity.nativeHostForeignContext(true),"distinct unshared EGL context current");
        check(MainActivity.nativeGetMaterial()==0&&!MainActivity.nativeSetMaterial(2),"foreign current context cannot use stale game TLS");
        check(TypedSectionViewerActivity.nativeHostForeignContext(false),"original EGL owner restored");
        check(MainActivity.nativeGetMaterial()==6,"owner restored, selection unchanged");
        TypedSectionViewerActivity.nativeHostStop();
        check(MainActivity.nativeGetMaterial()==0&&!MainActivity.nativeSetMaterial(2),"lost EGL context inactive");
        check(!MainActivity.nativeSurfaceCreated(),"failed surface init without current EGL");
        enter();check(MainActivity.nativeGetMaterial()==6,"new EGL generation keeps selection");
        check(Arrays.equals(fixture,MainActivity.nativeSave()),"recreation no save change");
        check(MainActivity.nativeLoad(initial)&&MainActivity.nativeGetMaterial()==6,"reload old save keeps selection");
        check(Arrays.equals(initial,MainActivity.nativeSave()),"old save unchanged after restore");
        TypedSectionViewerActivity.nativeHostStop();
        System.out.println("PASS creative palette actual Java-JNI-EGL: 6 selected IDs, 54 invalid IDs, default1, exact VXL placement/remove/reload, both renderer modes, wrong-thread/foreign-context/no-context and failed init rejection, context recreation keeps selection");
    }
}
