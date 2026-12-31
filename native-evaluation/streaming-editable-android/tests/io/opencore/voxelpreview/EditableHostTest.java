// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.security.*;
import java.util.*;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.EditableStreamingActivity.*;
import static io.opencore.voxelpreview.EditableHostEgl.*;
public class EditableHostTest {
    static int checks=0;
    static synchronized void check(boolean c,String what){checks++;if(!c)throw new AssertionError(what);}
    static void status(long actual,long expect,String what){check(actual==expect,what+" actual="+actual+" expected="+expect);}
    static byte[] digest(long[] v){ByteBuffer b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=11;i<15;i++)b.putLong(v[i]);return b.array();}
    static byte[] hash(byte[] b)throws Exception{return MessageDigest.getInstance("SHA-256").digest(b);}
    static long[] info(long s){
        long[] v=nativeEditableInfo(s);check(v!=null&&v.length==64&&v[0]==1&&v[1]==s,"info");
        check(v[2]>=0&&v[3]>=v[2]&&v[4]>0&&v[5]>=v[6]&&v[6]>=1&&v[7]>=1,"lifecycle");
        check(v[8]>=0&&v[8]<=16384&&v[9]>=0&&v[9]<=3&&v[10]>=0,"disk state");
        if(v[10]==0)for(int i=15;i<19;i++)check(v[i]==0,"absent pending digest");
        check(Math.abs(v[19])<=1874999&&Math.abs(v[20])<=1874999&&v[21]==1&&v[22]==0&&v[23]>=1&&v[24]>=1&&v[24]<=7,"window");
        check(v[25]==(v[5]==v[6]?0:1)&&v[26]>=0&&(v[27]==0||v[27]==1),"dirty/draw");
        check(v[40]==9&&v[41]==0&&v[42]==73728&&v[43]<=155708&&v[44]<1048576&&v[45]<=147456&&v[46]<=155708,"owner bounds");
        for(int i=48;i<=50;i++)check(Double.isFinite(Double.longBitsToDouble(v[i])),"global");
        for(int i=51;i<=53;i++)check(v[i]>=0&&v[i]<=0xffffffffL&&Float.isFinite(Float.intBitsToFloat((int)v[i])),"pose");
        if(v[27]==0)for(int i=28;i<40;i++)check(v[i]==0,"invalid draw cleared");
        else{check(v[2]>0&&v[28]>0&&v[30]==0&&v[31]>=0&&v[31]<=9,"draw geometry");check(v[32]+v[33]==9&&v[35]<=2097152&&v[39]<=9,"mesh bound");}
        if(v[54]==0)for(int i=55;i<=60;i++)check(v[i]==0,"absent receipt");
        else check(v[54]==1&&v[57]>=0&&v[57]<4096&&v[58]>=0&&v[58]<=7&&v[59]>=0&&v[59]<=7&&v[58]!=v[59]&&v[60]<=v[5],"exact edit receipt");
        for(int i=61;i<64;i++)check(v[i]==0,"reserved");
        return v;
    }
    static void samePose(long[]a,long[]b){for(int i=48;i<=53;i++)status(b[i],a[i],"pose "+i);}
    static void draw(long s,long g,float dt,float x,float z,float yaw,float pitch,boolean jump){
        status(nativeEditableFrame(s,g,dt,x,z,yaw,pitch,jump,160,120),0,"actual EGL frame");
    }
    static int edit(long s,long g,int action){long[]a=info(s);int e=nativeEditableEdit(s,g,a[5],a[4],a[23],action);samePose(a,info(s));return e;}
    static int move(long s,long g,int x,int z,int mode){long[]a=info(s);return nativeEditableMove(s,g,a[5],a[4],a[23],x,z,mode);}
    static int save(long s,long g){long[]a=info(s);return nativeEditableSave(s,g,a[5],a[4],digest(a));}
    static int close(long s){long[]a=info(s);return nativeEditableClose(s,a[5],a[4]);}
    static Path child(Path dir){return dir.resolve("opencore-swd-private-v1/streaming-world-delta-v1");}
    static Path primary(Path dir){return child(dir).resolve("world.swd1");}
    static Path prior(Path dir){return child(dir).resolve(".world.swd1.previous");}
    static void aim(long s,long g){draw(s,g,0,0,0,0,0.5f,false);}
    static void phase2(Path dir,long placed)throws Exception{
        Context c=new Context(dir.toFile());long s=nativeEditableOpen(c,false,-1,-1);check(s>0,"second JVM Ready open");
        status(info(s)[5],2,"saved revision");status(info(s)[24],1,"process selection reset");
        check(create(0),"new JVM EGL");status(nativeEditableRendererCreate(s,1),0,"new renderer");
        aim(s,1);status(pixelDigest(),placed,"exact saved pixels on fresh process");
        status(edit(s,1,1),0,"actual ray remove previous placed block");status(info(s)[8],0,"revert canonical delta");
        status(save(s,1),0,"actual process2 save");
        status(info(s)[5],3,"revision3");status(nativeEditableRelease(s,1),0,"process2 release");check(destroy(0),"process2 destroy");status(close(s),0,"process2 close");
        System.out.println("PASS second JVM exact pixel reopen and remove/save checks="+checks);
    }
    static void busy(Path dir)throws Exception{status(nativeEditableOpen(new Context(dir.toFile()),false,-1,-1),-3,"cross-process lease busy");}
    static void childJvm(String mode,Path dir,long value)throws Exception{
        Process p=new ProcessBuilder(System.getProperty("java.home")+"/bin/java","-Xcheck:jni","-Djava.library.path="+System.getProperty("java.library.path"),"-cp",System.getProperty("java.class.path"),EditableHostTest.class.getName(),mode,dir.toString(),Long.toString(value)).inheritIO().start();
        status(p.waitFor(),0,"child process");
    }
    public static void main(String[] args)throws Exception{
        Path dir=Path.of(args[1]);if(args[0].equals("phase2")){phase2(dir,Long.parseLong(args[2]));return;}if(args[0].equals("busy")){busy(dir);return;}
        Files.createDirectories(dir);Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwxrwx--x"));
        Context context=new Context(dir.resolve("not-a-files-dir").toFile(),new Context(dir.toFile()));
        status(nativeEditableOpen(null,true,-1,-1),-1,"null context");
        status(nativeEditableOpen(context,true,Integer.MAX_VALUE,0),-1,"invalid center before IO");
        check(!Files.exists(child(dir)),"invalid open no namespace");
        Path symlink=dir.resolveSibling(dir.getFileName()+"-link");Files.deleteIfExists(symlink);Files.createSymbolicLink(symlink,dir);
        status(nativeEditableOpen(new Context(symlink.toFile()),true,-1,-1),-14,"symlink parent refused");Files.delete(symlink);
        status(nativeEditableOpen(context,false,-1,-1),-12,"explicit open no implicit create");
        check(!Files.exists(primary(dir)),"no primary on open empty");
        long s=nativeEditableOpen(context,true,-1,-1);check(s>0,"explicit create");
        check(Files.getPosixFilePermissions(child(dir)).equals(PosixFilePermissions.fromString("rwx------")),"private child");
        check(Files.getPosixFilePermissions(dir).equals(PosixFilePermissions.fromString("rwxrwx--x")),"framework unchanged");
        long[] initial=info(s);check(initial[5]==1&&initial[6]==1&&initial[4]==1&&initial[8]==0,"initial clean");
        byte[] original=Files.readAllBytes(primary(dir));check(Arrays.equals(hash(original),digest(initial)),"exact native prior digest");
        status(nativeEditableOpen(context,false,-1,-1),-3,"same process busy");childJvm("busy",dir,0);
        status(nativeEditableRendererCreate(s,1),-4,"no EGL");check(create(0),"EGL create");
        status(nativeEditableRendererCreate(s,1),0,"renderer create");status(nativeEditableRendererCreate(s,2),-4,"no implicit takeover");
        status(nativeEditableContextLost(s,1),-4,"cannot declare own current live EGL lost");
        status(close(s),-4,"active close refused");
        status(nativeEditableFrame(s,1,Float.NaN,0,0,0,0,false,160,120),-1,"NaN control");
        aim(s,1);long base=pixelDigest();check(base>=0&&nonSky()>0,"visible base");
        status(nativeEditableSelect(s,1,7),0,"approved amber selection");status(nativeEditableSelect(s,1,8),-1,"invalid material");
        long[] before=info(s);status(nativeEditableEdit(s,1,before[5],before[4],before[23]+1,2),-11,"stale window rejects");
        status(edit(s,1,2),0,"actual place selected amber");
        long[] placed=info(s);check(placed[5]==2&&placed[6]==1&&placed[25]==1&&placed[54]==1&&placed[58]==0&&placed[59]==7,"receipt actual 0→7");
        status(nativeEditableEdit(s,1,before[5],before[4],before[23],1),-11,"old revision rejects");
        status(move(s,1,0,-1,0),-9,"dirty shift refused");
        draw(s,1,0,0,0,0,0,false);long placedPixels=pixelDigest();check(placedPixels!=base,"placed render changes pixels");
        status(nativeEditableSave(s,1,placed[5],placed[4],new byte[31]),-1,"wrong digest length");
        status(nativeEditableSave(s,1,placed[5],placed[4],new byte[32]),-11,"wrong digest");
        check(Arrays.equals(original,Files.readAllBytes(primary(dir))),"stale save no disk mutation");
        check(create(1),"foreign EGL context");
        long[] foreign=info(s);
        status(nativeEditableSelect(s,1,2),-4,"foreign select");status(edit(s,1,1),-4,"foreign edit");
        status(save(s,1),-4,"foreign save");status(move(s,1,0,-1,1),-4,"foreign move");
        status(nativeEditableRelease(s,1),-4,"foreign release");samePose(foreign,info(s));check(makeCurrent(0)&&destroy(1),"restore original context");
        status(save(s,1),0,"actual durable CAS save");
        long[] saved=info(s);byte[] actual=Files.readAllBytes(primary(dir));check(saved[5]==2&&saved[6]==2&&saved[7]==2&&saved[25]==0,"ack exact");
        check(Arrays.equals(hash(actual),digest(saved))&&Arrays.equals(Files.readAllBytes(prior(dir)),original),"actual authoritative/readback+previous");
        status(nativeEditableSave(s,1,saved[5],saved[4]-1,digest(saved)),-11,"stale op");
        status(save(s,1),0,"checked no-op save");
        check(Arrays.equals(actual,Files.readAllBytes(primary(dir))),"no-op same bytes");
        status(nativeEditableRelease(s,1),0,"owner release");check(destroy(0),"actual EGL destroy");
        status(close(s),0,"strict clean close");check(nativeEditableInfo(s)==null,"old session gone");
        childJvm("phase2",dir,placedPixels);
        long next=nativeEditableOpen(context,false,-1,-1);check(next>0&&next!=s,"fresh session");
        status(info(next)[5],3,"fresh readback rev3");check(create(0),"fresh EGL");status(nativeEditableRendererCreate(next,1),0,"fresh owner");
        aim(next,1);status(pixelDigest(),base,"revert same pixels");
        status(nativeEditableSelect(next,1,7),0,"set amber");status(edit(next,1,2),0,"another dirty edit");
        long[] dirty=info(next);status(nativeEditableDiscardReopen(next,1,dirty[5],dirty[4],false,-1,-1),-17,"must confirm");
        status(nativeEditableDiscardReopen(next,1,dirty[5],dirty[4],true,Integer.MIN_VALUE,0),-1,"invalid center");
        status(nativeEditableDiscardReopen(next,1,dirty[5],dirty[4],true,-1,-1),0,"explicit discard exact saved reopen");
        long[] discarded=info(next);check(discarded[5]==3&&discarded[6]==3&&discarded[23]==dirty[23]+1&&discarded[24]==1,"discard resets live and selected, increments window");
        status(nativeEditableEdit(next,1,discarded[5],dirty[4],dirty[23],2),-11,"old op/window action rejects");
        aim(next,1);status(pixelDigest(),base,"discard same pixels");
        status(move(next,1,0,-1,0),0,"clean overlap signed KeepPose");status(info(next)[19],0,"center committed");
        status(move(next,1,1874999,-1874999,1),0,"explicit far signed teleport");
        long[] far=info(next);check(far[19]==1874999&&far[20]==-1874999,"far center");
        draw(next,1,0,0,0,0,0,false);long farPixels=pixelDigest();
        check(destroy(0),"actual context loss");status(nativeEditableContextLost(next,1),0,"known destroyed generation retire");
        status(nativeEditableContextLost(next,1),-4,"stale retire");
        check(create(0),"new EGL");status(nativeEditableRendererCreate(next,1),-4,"reuse generation forbidden");
        status(nativeEditableRendererCreate(next,2),0,"new generation");draw(next,2,0,0,0,0,0,false);status(pixelDigest(),farPixels,"exact context recreation pixels");
        status(nativeEditableFrame(next,1,0,0,0,0,0,false,160,120),-4,"old generation frame");
        injectError();status(nativeEditableRelease(next,2),-6,"actual GL cleanup error latch");
        status(nativeEditableRelease(next,2),-4,"no false cleanup success");
        status(close(next),-4,"failed cleanup still active");
        check(destroy(0),"actual failed-cleanup context destroyed");status(nativeEditableContextLost(next,2),0,"trusted exact lost cleanup retirement");
        status(close(next),0,"close after actual retirement");
        // Actual store residue in test-authored dir to model interrupted
        // prepublication. No production FFI or fault injection.
        long blocked=nativeEditableOpen(context,false,-1,-1);check(blocked>0,"open for recovery");
        check(create(0),"recovery EGL");status(nativeEditableRendererCreate(blocked,1),0,"recovery owner");aim(blocked,1);
        status(nativeEditableSelect(blocked,1,7),0,"amber");status(edit(blocked,1,2),0,"unacknowledged edit");
        byte[] authoritative=Files.readAllBytes(primary(dir));
        Path pending=child(dir).resolve(".world.swd1.pending");Files.write(pending,authoritative,StandardOpenOption.CREATE_NEW);Files.setPosixFilePermissions(pending,PosixFilePermissions.fromString("rw-------"));
        status(save(blocked,1),-13,"actual residue blocks save");
        long[] b=info(blocked);check(b[9]!=0&&b[10]==b[5]&&b[25]==1,"blocked pending report");
        status(move(blocked,1,0,-1,0),-10,"blocked move");status(edit(blocked,1,1),-10,"blocked edit");
        long token=nativeEditablePrepareAbandon(blocked,b[5],b[4]);check(token>0,"exact recovery token");
        status(nativeEditableAbandon(blocked,token,true),-4,"active generation gate");
        status(nativeEditableAbandon(blocked,token,false),-17,"confirmation gate");
        status(nativeEditableRelease(blocked,1),0,"exact release");check(destroy(0),"destroy");
        status(nativeEditableAbandon(blocked,token+1,true),-11,"wrong token");
        status(nativeEditableAbandon(blocked,token,true),0,"explicit volatile abandonment");
        check(Arrays.equals(authoritative,Files.readAllBytes(primary(dir)))&&Arrays.equals(authoritative,Files.readAllBytes(pending)),"no file write/delete/fallback");
        status(nativeEditableOpen(context,false,-1,-1),-13,"unresolved open refuses");
        // Actual player can save a newly placed cube in the original
        // spawn body. Explicit alternative center is necessary; no hidden
        // spawn fallback, no deletion/migration of that valid world.
        Path spawn=dir.resolveSibling(dir.getFileName()+"-spawn");Files.createDirectory(spawn);Files.setPosixFilePermissions(spawn,PosixFilePermissions.fromString("rwxrwx--x"));
        Context spawnCtx=new Context(spawn.toFile());long spawnSession=nativeEditableOpen(spawnCtx,true,-1,-1);check(spawnSession>0,"spawn fixture create");
        check(create(0),"spawn EGL");status(nativeEditableRendererCreate(spawnSession,1),0,"spawn owner");
        for(int n=0;n<7;n++)draw(spawnSession,1,.1f,0,-1,0,0,false);
        draw(spawnSession,1,0,0,0,0,.24f,false);
        status(nativeEditableSelect(spawnSession,1,7),0,"spawn amber");status(edit(spawnSession,1,2),0,"actual place into old spawn");
        long[] cube=info(spawnSession);check(cube[55]==-1&&cube[56]==-1&&cube[57]==392&&cube[59]==7,"exact spawn-cell receipt "+java.util.Arrays.toString(java.util.Arrays.copyOfRange(cube,48,61)));
        status(save(spawnSession,1),0,"save valid spawn blocking cube");
        byte[] spawnWire=Files.readAllBytes(primary(spawn));
        status(nativeEditableRelease(spawnSession,1),0,"spawn release");check(destroy(0),"spawn destroy");status(close(spawnSession),0,"spawn close");
        status(nativeEditableOpen(spawnCtx,false,-1,-1),-5,"blocked original spawn refusal");
        check(Arrays.equals(spawnWire,Files.readAllBytes(primary(spawn))),"blocked open exact bytes retained");
        long alternative=nativeEditableOpen(spawnCtx,false,0,-1);check(alternative>0&&info(alternative)[19]==0,"explicit alternative center opens SAME save");
        long[] alt=info(alternative);
        status(nativeEditableDiscardReopen(alternative,0,alt[5],alt[4],true,-1,-1),-5,"explicit blocked discard center rejects");
        long[] retain=info(alternative);check(retain[19]==0&&retain[5]==alt[5]&&retain[23]==alt[23],"failed alternate discard retained exact active world");
        status(nativeEditableDiscardReopen(alternative,0,retain[5],retain[4],true,1,-1),0,"explicit valid alternate discard same primary");
        check(info(alternative)[19]==1&&Arrays.equals(spawnWire,Files.readAllBytes(primary(spawn))),"alternate spawn never rewrites save");
        status(close(alternative),0,"alternate close");
        // Authored full-cap SWD1 fixture (never a user save). Preserve
        // exact native-produced identity header; high Y>=5 always original
        // air, far sections sorted canonical. Independent Java CRC32.
        Path max=dir.resolveSibling(dir.getFileName()+"-max");Files.createDirectory(max);Files.setPosixFilePermissions(max,PosixFilePermissions.fromString("rwxrwx--x"));
        Context maxCtx=new Context(max.toFile());long empty=nativeEditableOpen(maxCtx,true,-1,-1);check(empty>0,"full cap fixture create");status(close(empty),0,"full cap fixture close");
        byte[] header=Files.readAllBytes(primary(max));check(header.length==108,"empty wire");
        ByteBuffer wire=ByteBuffer.allocate(196716).order(ByteOrder.LITTLE_ENDIAN);wire.put(header,0,104);wire.putLong(92,2);wire.putInt(100,16384);wire.position(104);
        for(int i=0;i<16384;i++){wire.putInt(100+i/2816);wire.putInt(0);wire.putShort((short)(1280+i%2816));wire.put((byte)0);wire.put((byte)7);}
        java.util.zip.CRC32 crc=new java.util.zip.CRC32();crc.update(wire.array(),0,wire.position());wire.putInt((int)crc.getValue());
        Files.write(primary(max),wire.array(),StandardOpenOption.TRUNCATE_EXISTING);
        long full=nativeEditableOpen(maxCtx,false,-1,-1);check(full>0,"actual max-cap Ready reopen");long[] maxInfo=info(full);check(maxInfo[5]==2&&maxInfo[8]==16384&&Arrays.equals(digest(maxInfo),hash(wire.array())),"max revision+exact wire digest");
        status(save(full,0),0,"max-cap no-op through actual store");
        check(create(0),"max EGL");status(nativeEditableRendererCreate(full,1),0,"max owner");aim(full,1);status(nativeEditableSelect(full,1,7),0,"max amber");
        long[] maxBefore=info(full);status(edit(full,1,2),-18,"full-cap new edit budget refusal");
        long[] maxAfter=info(full);check(maxAfter[5]==maxBefore[5]&&maxAfter[8]==16384&&maxAfter[25]==0&&Arrays.equals(Files.readAllBytes(primary(max)),wire.array()),"full-cap rejection exact same live/store");
        status(nativeEditableRelease(full,1),0,"max release");check(destroy(0),"max destroy");status(close(full),0,"full-cap strict close");
        System.out.println("PASS actual JDK/EGL durable editable JNI checks="+checks+" base="+base+" placed="+placedPixels+" far="+farPixels+" exact same/different context, two-process fsync/CAS/reopen, dirty/refused/confirmed discard/recovery");
    }
}
