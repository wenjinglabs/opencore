// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;import java.nio.file.*;import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;import java.util.zip.CRC32;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
/** Actual original finite sample / owned host pbuffer, NEVER Android display proof. */
public final class Finite3DHostTest {
 static int checks,frames,swaps,placements,crafts,removals;
 static final int W=160,H=120;
 static void ok(boolean v){checks++;if(!v)throw new AssertionError("check "+checks);}
 static void eq(long a,long b){checks++;if(a!=b)throw new AssertionError("check "+checks+" got="+a+" expected="+b);}
 static void equal(byte[] a,byte[] b){ok(Arrays.equals(a,b));}
 static long[] info(long s){long[] v=nativeFinite3DInfo(s);ok(v!=null);eq(v.length,256);eq(v[0],3);eq(v[132],2);eq(v[224],1);eq(v[228],8);eq(v[231],1);eq(v[232],7);eq(v[150],7);eq(v[151],1);ok(v[133]>=v[225]&&v[134]>=v[226]);return v;}
 static long open(Path p,boolean create){return nativeFinite3DOpen(new Context(p.toFile()),create,41,-1,-2,-1,8.2f,16.001f,12.2f,0);}
 static Path dir(Path root,String name)throws Exception{Path p=Files.createDirectory(root.resolve(name));Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxrwx--x"));return p;}
 static Path store(Path p){return p.resolve("opencore-nwp-private-v2-3d/native-inventory-world-pair-v2-3d");}
 static Path primary(Path p){return store(p).resolve("world.nwp2");}
 static Path previous(Path p){return store(p).resolve(".world.nwp2.previous");}
 static byte[] digest(long[] v){ByteBuffer b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=142;i<146;i++)b.putLong(v[i]);return b.array();}
 static long begin(long s,long g){eq(nativeFinite3DRendererCreate(s,g,W,H),0);long route=nativeFinite3DDefaultAcquire(s,g,W,H);ok(route>0);return route;}
 static void egl(){ok(FiniteScene3DHostEgl.create(false,W,H));}
 static void retire(long s,long g){long[] v=info(s);if(v[113]!=0)eq(nativeFinite3DDefaultRetire(s,g,v[114]),0);eq(nativeFinite3DRelease(s,g),0);ok(FiniteScene3DHostEgl.destroy());eq(info(s)[2],0);}
 static void close(long s){long[] v=info(s);eq(nativeFinite3DClose(s,v[6],v[133],v[135]),0);ok(nativeFinite3DInfo(s)==null);}
 static int draw(long s,long g){long[] v=info(s);return nativeFinite3DDraw(s,g,v[6],v[133],v[135],v[151]);}
 static byte[] frame(long s,long g){eq(draw(s,g),0);byte[] a=FiniteScene3DHostEgl.snapshot(s,g,0),ref=FiniteScene3DHostEgl.snapshot(s,g,1);ok(a.length==W*H*8);equal(a,ref);frames++;
  long[] v=info(s);eq(v[108],1);eq(FiniteScene3DHostEgl.inject(s,g,0,false),0);
  eq(nativeFinite3DPresentDefault(s,g,v[6],v[133],v[135],v[151],v[56],v[114],v[130]),0);equal(Arrays.copyOf(a,W*H*4),FiniteScene3DHostEgl.snapshot(s,g,2));swaps++;
  v=info(s);eq(v[152],v[139]==0&&v[7]==0?1:0);return a;}
 static int craft(long s,long g,long[] v,int recipe){return nativeFinite3DCraft(s,g,v[6],v[133],v[135],v[151],recipe,v[56],v[114],v[120],v[153]);}
 static int edit(long s,long g,long[] v,int action){return nativeFinite3DEdit(s,g,v[6],v[133],v[135],v[151],7,v[56],v[114],v[120],v[153],action);}
 static void craftCheck(long s,long g){long[] before=info(s);eq(craft(s,g,before,1),0);long[] v=info(s);crafts++;
  eq(v[133],before[133]+1);eq(v[225],before[225]);eq(v[6],before[6]);eq(v[5],before[5]);eq(v[229],before[229]+1);eq(v[230],before[230]-2);eq(v[227],before[227]+1);
  eq(v[153],before[153]+1);eq(v[156],3);eq(v[157],0);eq(v[169],0);eq(v[152],0);eq(v[241],1);eq(v[242],before[229]);eq(v[243],before[230]);eq(v[245],v[229]);eq(v[246],v[230]);eq(v[248],v[225]);eq(v[249],1);eq(v[250],1);eq(v[251],2);eq(v[252],before[225]);
  ok(craft(s,g,before,1)<0);ok(Arrays.equals(v,info(s)));
 }
 static void placeCheck(long s,long g,int y,int local){long[] before=info(s);eq(edit(s,g,before,2),0);long[] v=info(s);placements++;
  eq(v[133],before[133]+1);eq(v[225],before[225]+1);eq(v[6],before[6]+1);eq(v[229],before[229]-1);eq(v[230],before[230]);eq(v[227],before[227]+1);
  eq(v[169],1);eq(v[171],y);eq(v[173]/256,local);ok(v[170]<0&&v[172]<0);eq(v[174],0);eq(v[175],7);eq(v[176],v[225]);eq(v[181],1);eq(v[249],0);eq(v[152],0);
 }
 static void aim(long s,long g){long[] v=info(s);float yaw=Float.intBitsToFloat((int)v[25]),pitch=Float.intBitsToFloat((int)v[26]);float dx=(float)(1.5*Math.PI)-yaw;if(dx>Math.PI)dx-=(float)(2*Math.PI);if(dx< -Math.PI)dx+=(float)(2*Math.PI);eq(nativeFinite3DControl(s,g,v[6],v[133],v[135],1,0,0,0,dx,pitch+0.9f),0);}
 static void teleport(long s,long g,float x,float y,float z){long[] v=info(s);eq(nativeFinite3DTeleportCurrent(s,g,v[6],v[133],v[135],x,y,z),0);}
 static void stream(long s,long g,int x,int y,int z,float fx,float fy,float fz){
  long[] old=info(s);long ticket=nativeFinite3DBeginTeleport(s,g,old[6],old[133],old[135],x,y,z,fx,fy,fz);ok(ticket>0);long[] stage=info(s);eq(stage[7],1);eq(stage[10],ticket);
  eq(craft(s,g,stage,1),-6);int total=(int)stage[9];ok(total>0&&total<=18);eq(nativeFinite3DCommit(s,g,ticket,0),-8);
  for(int i=0;i<total;i++){eq(nativeFinite3DStage(s,g,ticket,i),0);eq(nativeFinite3DStage(s,g,ticket,i),-7);}
  eq(nativeFinite3DStage(s,g,ticket,total),1);eq(nativeFinite3DCommit(s,g,ticket,total),0);
  long[] q=info(s);eq(q[7],0);eq(q[11],x);eq(q[12],y);eq(q[13],z);eq(q[133],old[133]);eq(q[225],old[225]);eq(q[229],old[229]);eq(q[230],old[230]);eq(nativeFinite3DStage(s,g,ticket,total),-7);
 }
 static void save(long s,long g,int expect){long[] v=info(s);eq(nativeFinite3DSave(s,g,v[6],v[133],v[135],digest(v)),expect);}
 static void crc(byte[] b){CRC32 c=new CRC32();c.update(b,0,b.length-4);eq(c.getValue(),Integer.toUnsignedLong(ByteBuffer.wrap(b,b.length-4,4).order(ByteOrder.LITTLE_ENDIAN).getInt()));}
 static void repair(byte[] b,int off,int len){CRC32 c=new CRC32();c.update(b,off,len-4);ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN).putInt(off+len-4,(int)c.getValue());}
 static byte[] addedSlate(byte[] source){byte[] b=source.clone();ByteBuffer x=ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN);int ir=212+x.getInt(200),n=x.getInt(ir+4),inv=ir+16;
  for(int i=inv+40;i<inv+n-4;i+=4){if(Short.toUnsignedInt(x.getShort(i))==257){b[i+2]++;repair(b,inv,n);repair(b,0,b.length);return b;}}
  throw new AssertionError("missing slate");
 }
 static void refuseSemantic(Path p,byte[] bad,byte[] exact)throws Exception{
  Files.write(primary(p),bad);eq(open(p,false),-20);equal(Files.readAllBytes(primary(p)),bad);Files.write(primary(p),exact);
 }
 static void wire(byte[] bytes,long gen,long dr,int entries,int amber,int slate,long[] info){
  crc(bytes);ByteBuffer b=ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);eq(b.getInt(),0x3250574e);eq(b.getInt(),2);eq(b.getLong(),gen);
  for(int i=233;i<237;i++)eq(b.getLong(),info[i]);for(int i=237;i<241;i++)eq(b.getLong(),info[i]);b.position(196);
  eq(b.getInt(),0x32445753);int n=b.getInt();eq(b.getLong(),gen);byte[] delta=new byte[n];b.get(delta);crc(delta);
  ByteBuffer d=ByteBuffer.wrap(delta).order(ByteOrder.LITTLE_ENDIAN);eq(d.getInt(),0x32445753);eq(d.getLong(92),dr);eq(d.getInt(100),entries);
  eq(b.getInt(),0x4e494d4e);int in=b.getInt();eq(b.getLong(),gen);byte[] inv=new byte[in];b.get(inv);crc(inv);eq(b.position(),bytes.length-4);
  ByteBuffer i=ByteBuffer.wrap(inv).order(ByteOrder.LITTLE_ENDIAN);eq(i.getInt(),0x4e494d4e);eq(i.get(6),8);i.position(40);
  int a=0,s=0;for(int slot=0;slot<8;slot++){int raw=Short.toUnsignedInt(i.getShort()),k=Byte.toUnsignedInt(i.get());eq(i.get(),0);if(raw==256)a+=k;else if(raw==257)s+=k;else{eq(raw,0);eq(k,0);}}
  eq(a,amber);eq(s,slate);
 }
 static void staleAndSurface(long s,long g)throws Exception{
  long[] v=info(s);ok(v[152]==1);int[] result={999};Thread t=new Thread(()->result[0]=craft(s,g,v,1));t.start();t.join();eq(result[0],-4);ok(Arrays.equals(v,info(s)));
  ok(FiniteScene3DHostEgl.bind(1,1));int rc=craft(s,g,v,1);ok(rc<0);long[] next=info(s);eq(next[133],v[133]);eq(next[229],v[229]);eq(next[230],v[230]);eq(next[153],v[153]);
  ok(FiniteScene3DHostEgl.bind(0,0));eq(nativeFinite3DDefaultRetire(s,g,next[114]),0);ok(nativeFinite3DDefaultAcquire(s,g,W,H)>0);
 }
 static void normal(Path root)throws Exception{
  Path p=dir(root,"normal");long s=open(p,true);ok(s>0);long[] v=info(s);eq(v[133],1);eq(v[225],1);eq(v[229],0);eq(v[230],8);byte[] old=Files.readAllBytes(primary(p));wire(old,1,1,0,0,8,v);
  eq(open(p,false),-3);eq(craft(s,1,v,1),-4);egl();long g=11;begin(s,g);
  byte[] before=frame(s,g);v=info(s);eq(craft(s,g,v,2),-1);eq(edit(s,g,v,3),-1);ok(Arrays.equals(v,info(s)));
  staleAndSurface(s,g);frame(s,g);craftCheck(s,g);equal(before,frame(s,g));
  aim(s,g);frame(s,g);placeCheck(s,g,-2,15);
  teleport(s,g,12.2f,17.001f,12.2f);aim(s,g);frame(s,g);craftCheck(s,g);frame(s,g);placeCheck(s,g,-1,0);
  v=info(s);eq(v[133],5);eq(v[225],3);eq(v[229],0);eq(v[230],4);eq(v[138],1);
  eq(nativeFinite3DBeginShift(s,g,v[6],v[133],v[135],0,1,0),-18);frame(s,g);
  long[] no=info(s);eq(edit(s,g,no,2),-26);v=info(s);eq(v[133],no[133]);eq(v[225],no[225]);eq(v[229],0);eq(v[153],no[153]+1);eq(v[157],-26);eq(v[152],0);eq(v[245],0);eq(v[246],4);
  // Pair generation is not world delta revision. Stale (old D224 meaning)
  // save input refuses, then real full old-byte CAS save and readback.
  eq(nativeFinite3DSave(s,g,v[6],v[225],v[135],digest(v)),-5);save(s,g,0);v=info(s);eq(v[134],5);eq(v[226],3);eq(v[138],0);
  byte[] saved=Files.readAllBytes(primary(p));wire(saved,5,3,2,0,4,v);equal(Files.readAllBytes(previous(p)),old);
  ok(!Files.exists(p.resolve("opencore-swd-private-v2-3d")));ok(v[202]<=1313691L&&v[202]>0);
  stream(s,g,1_874_999,62,-1_874_999,19.2f,14.001f,12.2f);
  stream(s,g,-1,-2,-1,12.2f,17.001f,12.2f);v=info(s);equal(Files.readAllBytes(primary(p)),saved);
  eq(nativeFinite3DClose(s,v[6],v[133],v[135]),-4);retire(s,g);save(s,0,0);equal(Files.readAllBytes(primary(p)),saved);close(s);
  // Structurally CRC-valid pair with excess placed stock, or a final
  // delta material not reachable through approved remove/amber place.
  refuseSemantic(p,addedSlate(saved),saved);
  byte[] alien=saved.clone();int dn=ByteBuffer.wrap(alien).order(ByteOrder.LITTLE_ENDIAN).getInt(200);eq(alien[212+104+15],7);alien[212+104+15]=1;repair(alien,212,dn);repair(alien,0,alien.length);refuseSemantic(p,alien,saved);
  long q=nativeFinite3DOpen(new Context(p.toFile()),false,41,-1,-2,-1,12.2f,17.001f,12.2f,0);ok(q>s);ok(nativeFinite3DInfo(s)==null);v=info(q);eq(v[229],0);eq(v[230],4);eq(v[133],5);equal(Files.readAllBytes(primary(p)),saved);
  egl();g=1;begin(q,g);aim(q,g);frame(q,g);long[] prev=info(q);eq(edit(q,g,prev,1),0);removals++;v=info(q);eq(v[174],7);eq(v[175],0);eq(v[229],prev[229]);eq(v[230],prev[230]);eq(v[227],prev[227]);eq(v[133],6);eq(v[225],4);
  save(q,g,0);v=info(q);wire(Files.readAllBytes(primary(p)),6,4,1,0,4,v);equal(Files.readAllBytes(previous(p)),saved);retire(q,g);close(q);
 }
 static void errorAndRecovery(Path root)throws Exception{
  Path p=dir(root,"recover");long s=open(p,true);ok(s>0);egl();long g=5;begin(s,g);frame(s,g);long[] v=info(s);
  ok(FiniteScene3DHostEgl.rawEglError());eq(nativeFinite3DCraft(s,g,v[6],v[133],v[135],v[151],1,v[56],v[114],v[120],v[153]+1),-5);ok(Arrays.equals(v,info(s)));
  eq(craft(s,g,v,1),-13);long[] err=info(s);eq(err[53],2);eq(err[133],1);eq(err[229],0);eq(err[230],8);eq(err[153],0);
  eq(nativeFinite3DContextLost(s,g),-4);ok(FiniteScene3DHostEgl.destroy());eq(nativeFinite3DContextLost(s,g),0);egl();g=6;begin(s,g);frame(s,g);craftCheck(s,g);aim(s,g);frame(s,g);placeCheck(s,g,-2,15);
  eq(FiniteScene3DHostEgl.inject(s,g,11,false),0);save(s,g,-19);v=info(s);eq(v[139],1);eq(v[134],1);eq(v[133],3);wire(Files.readAllBytes(primary(p)),3,2,1,0,6,v);
  eq(nativeFinite3DReconcile(s,g,v[6],v[133],v[135]-1),-5);eq(nativeFinite3DReconcile(s,g,v[6],v[133],v[135]),0);v=info(s);eq(v[134],3);eq(v[226],2);eq(v[139],0);retire(s,g);
  // Distinct clean close obstruction recovery, exact current typed failed
  // close receipt, repair wins and forces separately requested normal close.
  Files.setPosixFilePermissions(store(p),PosixFilePermissions.fromString("rwxr-xr-x"));v=info(s);eq(nativeFinite3DClose(s,v[6],v[133],v[135]),-21);v=info(s);eq(v[209],1);
  long token=nativeFinite3DPrepareCloseRecovery(s,v[6],v[133],v[135],v[210]);ok(token>0);Files.setPosixFilePermissions(store(p),PosixFilePermissions.fromString("rwx------"));
  eq(nativeFinite3DConfirmCloseRecovery(s,token,true),-25);
  byte[] committed=Files.readAllBytes(primary(p));
  Files.setPosixFilePermissions(store(p),PosixFilePermissions.fromString("rwxr-xr-x"));v=info(s);eq(nativeFinite3DClose(s,v[6],v[133],v[135]),-21);
  v=info(s);long current=nativeFinite3DPrepareCloseRecovery(s,v[6],v[133],v[135],v[210]);ok(current>token);
  eq(nativeFinite3DConfirmCloseRecovery(s,token,true),-7);eq(nativeFinite3DConfirmCloseRecovery(s,current,true),0);ok(nativeFinite3DInfo(s)==null);
  equal(Files.readAllBytes(primary(p)),committed);Files.setPosixFilePermissions(store(p),PosixFilePermissions.fromString("rwx------"));
  s=open(p,false);ok(s>0);v=info(s);eq(v[133],3);eq(v[229],0);eq(v[230],6);close(s);
  p=dir(root,"pending");s=open(p,true);ok(s>0);byte[] old=Files.readAllBytes(primary(p));egl();g=1;begin(s,g);frame(s,g);craftCheck(s,g);
  eq(FiniteScene3DHostEgl.inject(s,g,10,false),0);save(s,g,-19);v=info(s);eq(v[133],2);eq(v[134],1);eq(v[229],1);equal(Files.readAllBytes(primary(p)),old);
  retire(s,g);v=info(s);long a=nativeFinite3DPrepareDiscard(s,v[6],v[133],v[135]);ok(a>0);
  eq(nativeFinite3DConfirmDiscard(s,a,false),-22);eq(nativeFinite3DConfirmDiscard(s,a,true),-7);long b=nativeFinite3DPrepareDiscard(s,v[6],v[133],v[135]);ok(b>a);eq(nativeFinite3DConfirmDiscard(s,b,true),0);ok(nativeFinite3DInfo(s)==null);
  equal(Files.readAllBytes(primary(p)),old);ok(Files.exists(store(p).resolve(".world.nwp2.pending")));eq(open(p,false),-20);
 }
 public static void main(String[] args)throws Exception{
  Path root=Path.of(args[0]);Path guard=dir(root,"semantic");long st=open(guard,true);ok(st>0);byte[] initial=Files.readAllBytes(primary(guard));close(st);
  refuseSemantic(guard,addedSlate(initial),initial);st=open(guard,false);ok(st>0);eq(info(st)[230],8);close(st);
  normal(root);errorAndRecovery(root);
  System.out.printf("PASS %d actual JDK JNI checks, %d exact Mesa RGBA8+D24 frames (%d pixels), %d accepted explicit pbuffer swaps, %d actual crafts %d placements %d no-drop removal; signed seam/full paired disk reopen and actual fault gates%n",checks,frames,frames*W*H,swaps,crafts,placements,removals);
 }
}
