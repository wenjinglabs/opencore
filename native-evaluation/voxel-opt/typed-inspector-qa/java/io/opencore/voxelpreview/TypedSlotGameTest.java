// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.*;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;
import java.util.zip.CRC32;
/** Actual production JNI, original EGL renderer, checked durable slot files. */
public final class TypedSlotGameTest{
    private static void check(boolean ok,String msg){if(!ok)throw new AssertionError(msg);}
    private static void code(int actual,int expected,String msg){check(actual==expected,msg+" expected="+expected+" actual="+actual);}
    private static void crc(byte[] d){CRC32 c=new CRC32();c.update(d,0,d.length-4);ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN).putInt(d.length-4,(int)c.getValue());}
    private static int idx(int x,int y,int z){return (y*32+z)*32+x;}
    private static void set(byte[]d,int x,int y,int z,int id){int i=idx(x,y,z),at=12+i/2,shift=(i%2)*4;d[at]=(byte)(((d[at]&255)&~(15<<shift))|(id<<shift));}
    private static int typed(byte[] b,int x,int y,int z){return Short.toUnsignedInt(ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).getShort(112+2*idx(x,y,z)));}
    private static void typedSet(byte[] b,int x,int y,int z,int raw){ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putShort(112+2*idx(x,y,z),(short)raw);crc(b);}
    private static byte[] flat(){
        byte[] d=new byte[12304];ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN)
            .put(new byte[]{'V','X','L','1',1,32,24,32}).putInt(9);
        for(int x=0;x<32;x++)for(int z=0;z<32;z++)set(d,x,0,z,1);
        set(d,16,2,13,3);crc(d);return d;
    }
    private static void status(String dir,int... expected){check(Arrays.equals(LauncherActivity.nativeListTypedSlots(dir),expected),"slot states "+Arrays.toString(LauncherActivity.nativeListTypedSlots(dir)));}
    private static void enter(){
        check(TypedSectionViewerActivity.nativeHostStart(),"host EGL context");
        check(MainActivity.nativeSurfaceCreated(),"actual native game renderer");
        MainActivity.nativeResize(160,120);
    }
    private static void place(){
        code(MainActivity.nativeFrame(0,0,0,0,-0.24f,2),0,"actual selected typed placement");
        int rgb=TypedSectionViewerActivity.nativeHostCenterColor();
        check(rgb>=0&&Math.abs(((rgb>>16)&255)-166)<=2&&Math.abs(((rgb>>8)&255)-102)<=2&&Math.abs((rgb&255)-34)<=2,
              "actual amber RGB "+Integer.toHexString(rgb));
    }
    private static void run(Path parent)throws Exception{
        String dir=parent.toString();Path child=parent.resolve("native-world-slots-v1");
        byte[] fixture=flat();status(dir,0,0,0);
        code(LauncherActivity.nativeCopyLegacySlot(dir,1,fixture),0,"explicit copy");
        code(LauncherActivity.nativeCreateTypedSlot(dir,2,123),0,"explicit new seed");
        status(dir,1,1,0);
        Path slot1=child.resolve("slot1.vxs2"),slot2=child.resolve("slot2.vxs2"),slot3=child.resolve("slot3.vxs2");
        byte[] original1=Files.readAllBytes(slot1),original2=Files.readAllBytes(slot2);
        check(original1.length==49268&&original2.length==49268,"exact stored VXS2 size");
        code(LauncherActivity.nativeCopyLegacySlot(dir,1,fixture),4,"occupied no overwrite");
        code(LauncherActivity.nativeCreateTypedSlot(dir,0,3),1,"slot0 cannot create VXS");
        code(LauncherActivity.nativeCopyLegacySlot(dir,3,new byte[2*1024*1024]),6,"bounded exact legacy copy input");
        check(Arrays.equals(Files.readAllBytes(slot1),original1),"no clobber");
        code(MainActivity.nativeActiveSlot(),-1,"inactive before GL");
        code(MainActivity.nativeActivateSlot(dir,1),2,"no GL activate");
        enter();code(MainActivity.nativeActiveSlot(),0,"default legacy");
        code(MainActivity.nativeActivateSlot("relative",0),1,"relative path rejected even no-op");
        code(MainActivity.nativeActivateSlot(dir+"/../untrusted",0),1,"traversal path rejected even no-op");
        status("relative",4,4,4);

        check(MainActivity.nativeLoad(fixture)&&MainActivity.nativeSetMaterial(6),"independent legacy fixture");
        check(MainActivity.nativeSetPacked(true),"legacy packed requested");
        code(MainActivity.nativeActivateSlot(dir,3),3,"missing no fallback");code(MainActivity.nativeActiveSlot(),0,"missing stayed legacy");
        check(MainActivity.nativeStats()!=null,"legacy packed unchanged on failure");
        code(MainActivity.nativeActivateSlot(dir,1),0,"activate typed exact");
        code(MainActivity.nativeActiveSlot(),1,"typed slot confirmed");code(MainActivity.nativeGetMaterial(),1,"typed default original1");
        check(MainActivity.nativeSave()==null&&!MainActivity.nativeLoad(fixture),"typed cannot cross old VXL API");
        check(!MainActivity.nativeSetPacked(true)&&MainActivity.nativeStats()==null,"typed only float renderer");
        check(!MainActivity.nativeSetMaterial(8)&&MainActivity.nativeSetMaterial(7),"only approved amber7");
        place();
        code(MainActivity.nativeActivateSlot(dir,0),8,"dirty cannot silently discard");
        code(MainActivity.nativeActivateSlot(dir,2),8,"dirty cannot switch to another");
        code(MainActivity.nativeActiveSlot(),1,"dirty retained");
        check(Arrays.equals(Files.readAllBytes(slot1),original1),"unsaved edit not automatically published");
        code(MainActivity.nativeReloadTypedSlot(dir,1),0,"explicit confirmed-style reload discards only volatile edit");
        code(MainActivity.nativeGetMaterial(),7,"reload retains process selection");
        place();code(MainActivity.nativeSaveTypedSlot(dir,2),1,"wrong active slot save rejected");
        code(MainActivity.nativeSaveTypedSlot(dir,1),0,"durable save CAS");
        byte[] edited=Files.readAllBytes(slot1);
        int amber=typed(edited,16,2,14);check(amber==256,"approved exact bound ID expected256 got "+amber);
        byte[] expected=original1.clone();typedSet(expected,16,2,14,256);
        check(Arrays.equals(edited,expected),"one intended cell and CRC changed exactly");
        check(Arrays.equals(Files.readAllBytes(child.resolve(".slot1.vxs2.previous")),original1),"previous exact old durable snapshot");
        check(Arrays.equals(Files.readAllBytes(slot2),original2),"other slot unchanged");
        code(MainActivity.nativeActivateSlot(dir,2),0,"switch clean independent");code(MainActivity.nativeActiveSlot(),2,"slot2 active");
        code(MainActivity.nativeGetMaterial(),1,"independent selection");
        code(MainActivity.nativeActivateSlot(dir,0),0,"restore original");
        check(MainActivity.nativeStats()!=null,"legacy packed restored");
        check(Arrays.equals(MainActivity.nativeSave(),fixture)&&MainActivity.nativeGetMaterial()==6&&!MainActivity.nativeSetMaterial(7),"legacy exact world and selection unchanged");
        code(MainActivity.nativeActivateSlot(dir,1),0,"reactivate saved typed");
        code(MainActivity.nativeGetMaterial(),7,"selection persists within process");
        check(TypedSectionViewerActivity.nativeHostForeignContext(true),"foreign EGL");
        code(MainActivity.nativeActiveSlot(),-1,"foreign owner");code(MainActivity.nativeSaveTypedSlot(dir,1),2,"foreign cannot save");
        code(MainActivity.nativeActivateSlot(dir,0),2,"foreign cannot switch");code(MainActivity.nativeReloadTypedSlot(dir,1),2,"foreign cannot reload");
        check(TypedSectionViewerActivity.nativeHostForeignContext(false),"restore owner");
        TypedSectionViewerActivity.nativeHostStop();enter();
        code(MainActivity.nativeActiveSlot(),1,"EGL recreation keeps slot");code(MainActivity.nativeGetMaterial(),7,"selection keeps");
        code(MainActivity.nativeActivateSlot(dir,1),0,"already active no reload");
        // Store CAS conflict: test-only out-of-band valid same-slot update,
        // exact CRC repaired. Native must not silently overwrite it.
        byte[] foreign=edited.clone();typedSet(foreign,1,1,1,typed(original1,16,2,13));
        Files.write(slot1,foreign);code(MainActivity.nativeFrame(0,0,0,0,-0.24f,1),0,"volatile remove before conflict");
        code(MainActivity.nativeSaveTypedSlot(dir,1),8,"CAS conflict exact old bytes");code(MainActivity.nativeActivateSlot(dir,0),8,"stale ticket not discarded");
        check(Arrays.equals(Files.readAllBytes(slot1),foreign),"conflict preserves authoritative primary");
        code(MainActivity.nativeReloadTypedSlot(dir,1),0,"explicit reload conflict primary ready");
        code(MainActivity.nativeActivateSlot(dir,0),0,"explicit reload clears dirty conflict");
        // Invalid/incompatible file and staging remain blocked, never repaired.
        Files.write(slot3,new byte[]{1,2,3},StandardOpenOption.CREATE_NEW);
        Files.setPosixFilePermissions(slot3,PosixFilePermissions.fromString("rw-------"));
        status(dir,1,1,3);code(MainActivity.nativeActivateSlot(dir,3),6,"corrupt slot refuse");code(MainActivity.nativeActiveSlot(),0,"no fallback switch");
        code(LauncherActivity.nativeCreateTypedSlot(dir,3,1),6,"corrupt no clobber");
        check(Arrays.equals(Files.readAllBytes(slot3),new byte[]{1,2,3}),"corrupt file preserved");
        Path pending=child.resolve(".slot2.vxs2.pending");Files.write(pending,original2,StandardOpenOption.CREATE_NEW);Files.setPosixFilePermissions(pending,PosixFilePermissions.fromString("rw-------"));
        status(dir,1,2,3);code(MainActivity.nativeActivateSlot(dir,2),5,"staging recovery refuse");
        check(Files.exists(pending)&&Arrays.equals(Files.readAllBytes(slot2),original2),"recovery evidence preserved");
        check(Arrays.equals(MainActivity.nativeSave(),fixture),"legacy final exact");
        // Two live game EGL threads: the newest successful one owns global
        // State; older context must not act on a newly selected slot.
        java.util.concurrent.CountDownLatch owned=new java.util.concurrent.CountDownLatch(1),release=new java.util.concurrent.CountDownLatch(1);
        final Throwable[] otherError={null};
        Thread newer=new Thread(()->{
            try{
                enter();code(MainActivity.nativeActiveSlot(),0,"newer GL owner");
                check(MainActivity.nativeSetMaterial(2),"newer owner material");
                owned.countDown();check(release.await(20,java.util.concurrent.TimeUnit.SECONDS),"release newer test owner");
                TypedSectionViewerActivity.nativeHostStop();
            }catch(Throwable e){otherError[0]=e;owned.countDown();}
        });
        newer.start();
        try{
            check(owned.await(20,java.util.concurrent.TimeUnit.SECONDS)&&otherError[0]==null,"newer context initialized");
            code(MainActivity.nativeActiveSlot(),-1,"old GL generation stale");
            code(MainActivity.nativeActivateSlot(dir,1),2,"old GL cannot switch slot");
            code(MainActivity.nativeSaveTypedSlot(dir,1),2,"old GL cannot save slot");
            code(MainActivity.nativeReloadTypedSlot(dir,1),2,"old GL cannot reload slot");
            code(MainActivity.nativeFrame(0,0,0,0,0,1),1,"old GL cannot step game");
            check(!MainActivity.nativeSetMaterial(3)&&!MainActivity.nativeSetPacked(true),"old GL cannot set controls/renderer");
            check(!MainActivity.nativeLoad(fixture)&&MainActivity.nativeSave()==null,"old GL cannot legacy load or snapshot");
        }finally{release.countDown();newer.join(20000);}
        check(otherError[0]==null&&!newer.isAlive(),"newer GL owner test completed");
        TypedSectionViewerActivity.nativeHostStop();enter();
        code(MainActivity.nativeGetMaterial(),2,"latest new generation selected material survived");
        // Failed init on new worker without EGL must NOT steal current owner.
        Thread failed=new Thread(()->{try{check(!MainActivity.nativeSurfaceCreated(),"expected failed new owner");}catch(Throwable e){otherError[0]=e;}});
        failed.start();failed.join(20000);check(otherError[0]==null&&!failed.isAlive(),"failure test complete");
        code(MainActivity.nativeActiveSlot(),0,"failed generation does not steal owner");
        check(Arrays.equals(MainActivity.nativeSave(),fixture),"stale generations never mutate legacy");
        TypedSectionViewerActivity.nativeHostStop();
        System.out.println("PASS production JNI typed slots: explicit create/copy, actual amber RGB/ID256, durable VXS2/CAS/previous, dirty switch and stale/failed GL generations, independent slots, explicit reload, recovery/corrupt blocked, original VXL+packed exact");
    }
    public static void main(String[] args)throws Exception{
        System.loadLibrary("voxelpreview");System.loadLibrary("hostegl");
        Path dir=Files.createTempDirectory("opencore-typed-host-");
        try{run(dir);}finally{
            try(var walk=Files.walk(dir)){for(Path p:walk.sorted(Comparator.reverseOrder()).toList())Files.deleteIfExists(p);}
        }
    }
}
