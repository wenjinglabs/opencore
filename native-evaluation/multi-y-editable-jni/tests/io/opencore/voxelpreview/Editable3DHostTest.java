// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import android.content.Context;
import java.nio.*;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;
import java.util.concurrent.atomic.AtomicReference;
import java.util.zip.CRC32;
import static io.opencore.voxelpreview.EditableScene3DPreview.*;
import static io.opencore.voxelpreview.EditableScene3DHostEgl.*;
/** Actual host JDK/JNI/EGL original SWD2. Synthetic private folders only;
 * actual pbuffer swap acceptance is not physical display. */
public final class Editable3DHostTest {
 static final int SEED=-193721, X=-101,Y=-2,Z=99;static final float FX=8.2f,FY=16.001f,FZ=12.2f;
 static int checks,frames,swaps,edits;static synchronized void ok(boolean b,String l){checks++;if(!b)throw new AssertionError(l);}
 static void eq(long a,long b,String l){ok(a==b,l+" got="+a+" want="+b);}
 static Path fixture(Path root,String name)throws Exception{Path p=Files.createDirectory(root.resolve(name));Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxrwx--x"));return p;}
 static Path primary(Path p){return p.resolve("opencore-swd-private-v2-3d/streaming-world-delta-v2-3d/world.swd2");}
 static byte[] bytes(Path p)throws Exception{return Files.readAllBytes(primary(p));}
 static long open(Path p,boolean create,int seed,int profile){return nativeEditable3DOpen(new Context(p.toFile()),create,seed,X,Y,Z,FX,FY,FZ,profile);}
 static byte[] digest(long[] a,int index){ByteBuffer b=ByteBuffer.allocate(32).order(ByteOrder.LITTLE_ENDIAN);for(int i=0;i<4;i++)b.putLong(a[index+i]);return b.array();}
 static long[] info(long s){
  long[] a=nativeEditable3DInfo(s);ok(a!=null&&a.length==224&&a[0]==2&&a[1]==s&&a[112]==1&&a[132]==1,"exact schema");
  ok(a[2]>=0&&a[3]>=a[2]&&a[4]>0&&a[5]>0&&a[6]>0&&a[7]>=0&&a[7]<=1,"actual owner horizon");
  ok(a[8]>=0&&a[9]>=a[8]&&a[9]<=18&&(a[7]==0?a[8]==0&&a[9]==0&&a[10]==0:a[10]>0),"pending");
  eq(a[14],1,"radius");eq(a[15],2,"multiY height");eq(a[16],(a[11]-1)*16,"min anchor X");eq(a[17],a[12]*16,"Y anchor");eq(a[18],(a[13]-1)*16,"Z anchor");
  for(int i=19;i<=21;i++)ok(Double.isFinite(Double.longBitsToDouble(a[i])),"global finite");
  for(int i=22;i<=27;i++)ok(a[i]>=0&&a[i]<=0xffffffffL&&Float.isFinite(Float.intBitsToFloat((int)a[i])),"exact local float");
  eq(a[41],18,"actual hot sections");eq(a[43],18*8192,"actual hot bytes");eq(a[44],a[42]*8192,"actual staged bytes");ok(a[32]<=a[38]&&a[35]<=a[38]&&a[33]<=a[39]&&a[36]<=a[39]&&a[34]<=a[40]&&a[37]<=a[40],"bounded owner");
  ok(a[53]>=0&&a[53]<=2,"fault");if(a[54]==0){for(int i=55;i<66;i++)eq(a[i],0,"absent front zero");}
  else{ok(a[56]>0&&a[57]==a[4]&&a[58]<=a[5]&&a[59]<=a[6],"historical front");if(a[55]==1)ok(a[58]==a[5]&&a[59]==a[6],"CPU exact current front");}
  for(int i=93;i<108;i++)eq(a[i],0,"reserved no offscreen copy target");for(int i=109;i<112;i++)eq(a[i],0,"reserved");
  if(a[108]==1)ok(a[55]==1&&a[53]==0,"complete eligible source");
  if(a[113]==0){for(int i=114;i<132;i++)eq(a[i],0,"no default route");}
  else{ok(a[2]>0&&a[114]>0&&a[115]==a[50]&&a[116]==a[51]&&a[117]>0,"checked route");ok(a[127]>=a[128]&&a[128]>=a[129]&&a[129]>=a[130]&&a[127]==a[130]+a[131],"actual transfer attempts");
   if(a[118]==0){for(int i=119;i<127;i++)eq(a[i],0,"no swap receipt");}
   else{ok(a[120]>0&&a[120]==a[130]&&a[121]>0&&a[122]>0&&a[123]==a[4]&&a[124]<=a[5]&&a[125]<=a[6]&&a[126]==a[50]*a[51]*8,"actual accepted source");if(a[119]==1)ok(a[108]==1&&a[122]==a[56]&&a[124]==a[5]&&a[125]==a[6],"source eligible only");}
  }
  if(a[2]==0){for(int i=50;i<83;i++)eq(a[i],0,"inactive GL no state");eq(a[108],0,"inactive eligibility");eq(a[113],0,"inactive no route");}
  ok(a[133]>=a[134]&&a[134]>=1&&a[135]>=1&&a[136]>=1&&a[136]<=a[133]&&a[137]>=0&&a[137]<=16384,"durable revision/cap");
  ok(a[138]==0||a[138]==1,"dirty");if(a[138]==0)eq(a[133],a[134],"clean exact rev");ok(a[139]>=0&&a[139]<=3,"blocked reason");
  if(a[140]==0){eq(a[141],0,"no candidate rev");for(int i=146;i<150;i++)eq(a[i],0,"no candidate hash");}
  else{ok(a[139]>0&&a[141]==a[133],"candidate exact live");}
  ok(a[150]>=1&&a[150]<=7&&a[151]>=1&&a[153]>=0,"material/selection/attempts");
  if(a[152]==1)ok(a[7]==0&&a[139]==0&&a[108]==1&&a[119]==1&&a[2]>0,"one-use eligible accepted source");
  if(a[154]==0){for(int i=155;i<182;i++)eq(a[i],0,"no accepted edit report");}
  else{eq(a[155],a[153],"exact latest attempt serial");ok(a[156]==1||a[156]==2,"actual action");
   ok(a[158]<=a[167]&&a[159]<=a[168]&&a[160]<=a[135]&&a[163]<=a[3]&&a[164]>0&&a[165]>0&&a[166]>0,"exact edit authority receipt");
   if(a[157]==0){eq(a[169],1,"changed receipt");eq(a[167],a[158]+1,"scene step");eq(a[168],a[159]+1,"delta step");eq(a[176],a[168],"receipt delta");eq(a[177],a[4],"receipt owner");ok(a[171]>=-64&&a[171]<=63&&a[173]>=0&&a[173]<4096&&a[174]!=a[175]&&a[181]==1,"actual stamped signed edit");}
   else{eq(a[169],0,"miss/refuse no delta receipt");eq(a[167],a[158],"unchanged scene");eq(a[168],a[159],"unchanged delta");for(int i=170;i<182;i++)eq(a[i],0,"no fabricated edit");}
  }
  if(a[182]==0){for(int i=183;i<191;i++)eq(a[i],0,"no discard token");}
  else{ok(a[2]==0&&a[183]>0&&a[184]==a[6]&&a[185]==a[133]&&a[186]==a[135]&&a[187]==a[134]&&a[188]==a[139]&&a[189]==a[5]&&a[190]==a[4],"exact retired discard consent scope");}
  eq(a[191],0,"reserved");if(a[192]==0){for(int i=193;i<205;i++)eq(a[i],0,"no disk result");}
  else{ok(a[193]==1||a[193]==2,"disk op kind");eq(a[198],a[196]+1,"accepted exact durable op");ok(a[198]<=a[135]&&a[199]<=a[133],"historical disk result");}
  eq(a[205],SEED,"explicit seed");eq(a[206],0,"reserved");eq(a[207],0,"reserved");eq(a[208],1,"clean close recovery schema");
  if(a[209]==0){for(int i=210;i<221;i++)eq(a[i],0,"no actual close rejection");}
  else{ok(a[2]==0&&a[138]==0&&a[139]==0&&a[210]>0&&a[211]<0,"actual clean disk close rejection");eq(a[212],a[6],"close scope scene");eq(a[213],a[133],"close scope delta");eq(a[214],a[135],"close scope op");eq(a[215],a[5],"close scope epoch");eq(a[216],a[4],"close scope owner");ok(Arrays.equals(digest(a,217),digest(a,142)),"close scope prior digest");}
  if(a[221]==0){eq(a[222],0,"no recovery consent");eq(a[223],0,"no recovery rejection scope");}
  else{ok(a[209]==1&&a[222]>0&&a[223]==a[210]&&a[182]==0,"distinct clean recovery token scope");}
  return a;
 }
 static void same(long[]a,long[]b,String l){ok(Arrays.equals(a,b),l);}
 static long renderer(long s,long g){ok(create(false,160,120),"actual strict color pbuffer");eq(nativeEditable3DRendererCreate(s,g,160,120),0,"scene create");long route=nativeEditable3DDefaultAcquire(s,g,160,120);ok(route>0,"actual default route");return route;}
 static void retire(long s,long g,long route){eq(nativeEditable3DDefaultRetire(s,g,route),0,"retire route");eq(nativeEditable3DRelease(s,g),0,"actual owning renderer release");ok(destroy(),"actual EGL teardown");eq(info(s)[2],0,"inactive");}
 static void close(long s){long[]a=info(s);eq(nativeEditable3DClose(s,a[6],a[133],a[135]),0,"strict clean close");ok(nativeEditable3DInfo(s)==null,"old lease released");}
 static void aim(long s,long g,float yaw,float pitch){long[]a=info(s);float oldYaw=Float.intBitsToFloat((int)a[25]),oldPitch=Float.intBitsToFloat((int)a[26]);float y=yaw-oldYaw;if(y>Math.PI)y-=2*Math.PI;if(y< -Math.PI)y+=2*Math.PI;eq(nativeEditable3DControl(s,g,a[6],a[133],a[135],1,0,0,0,y,oldPitch-pitch),0,"actual look");}
 static void tp(long s,long g,float x,float y,float z){long[]a=info(s);eq(nativeEditable3DTeleportCurrent(s,g,a[6],a[133],a[135],x,y,z),0,"checked local pose");}
 static byte[] draw(long s,long g){long[]a=info(s);eq(nativeEditable3DDraw(s,g,a[6],a[133],a[135],a[151]),0,"actual completed private draw");
  byte[] got=snapshot(s,g,0),ref=snapshot(s,g,1);ok(got!=null&&got.length==153600&&Arrays.equals(got,ref),"exact RGBA8+quantized D24 reference");frames++;return got;}
 static byte[] present(long s,long g,long route,byte[] p){long[]a=info(s);eq(inject(s,g,0,false),0,"actual preswap capture");eq(nativeEditable3DPresentDefault(s,g,a[6],a[133],a[135],a[151],a[56],route,a[130]),0,"exact actual accepted explicit pbuffer swap");
  long[]b=info(s);eq(b[130],a[130]+1,"one accepted swap");eq(b[120],b[130],"same accepted count receipt");eq(b[122],a[56],"exact drawn front source");byte[] color=snapshot(s,g,2);ok(Arrays.equals(color,Arrays.copyOf(p,76800)),"actual preswap color exact private source");swaps++;return p;}
 static byte[] frame(long s,long g,long route){return present(s,g,route,draw(s,g));}
 static int edit(long s,long g,int action){long[]a=info(s);return nativeEditable3DEdit(s,g,a[6],a[133],a[135],a[151],(int)a[150],a[56],a[114],a[130],a[153],action);}
 static int save(long s,long g){long[]a=info(s);return nativeEditable3DSave(s,g,a[6],a[133],a[135],digest(a,142));}
 static int reconcile(long s,long g){long[]a=info(s);return nativeEditable3DReconcile(s,g,a[6],a[133],a[135]);}
 static void receipt(long s,int action,int y,int baseY){long[]a=info(s);eq(a[157],0,"actual changed");eq(a[156],action,"action receipt");eq(a[171],y,"exact signed Y section");eq(a[173]/256,baseY,"exact local y");eq(a[175],action==1?0:7,"material");eq(a[152],0,"consumed authorization");edits++;}
 static void wire(byte[]b,long rev,int entries){
  ByteBuffer q=ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN);ok(b.length==108+16*entries&&q.getInt(0)==0x32445753&&q.getInt(4)==2&&q.getInt(8)==SEED,"exact SWD2 wire");
  eq(q.getLong(92),rev,"saved revision");eq(q.getInt(100),entries,"saved entries");CRC32 crc=new CRC32();crc.update(b,0,b.length-4);eq(crc.getValue(),Integer.toUnsignedLong(q.getInt(b.length-4)),"exact wire CRC");
  int px=Integer.MIN_VALUE,py=Integer.MIN_VALUE,pz=Integer.MIN_VALUE,pc=-1;
  for(int i=0;i<entries;i++){int v=104+i*16;int x=q.getInt(v),y=q.getInt(v+4),z=q.getInt(v+8),cell=Short.toUnsignedInt(q.getShort(v+12));
   ok(y>=-64&&y<=63&&cell<4096&&b[v+14]>=0&&b[v+14]<=7&&b[v+15]>=0&&b[v+15]<=7&&b[v+14]!=b[v+15],"bounded canonical record");
   ok(x>px||x==px&&(y>py||y==py&&(z>pz||z==pz&&cell>pc)),"strict sorted unique signed keys");px=x;py=y;pz=z;pc=cell;
  }
 }
 static void fill(long s,long g,long token){
  while(true){long[]a=info(s);int expected=(int)a[8];int rc=nativeEditable3DStage(s,g,token,expected);
   if(rc==1){eq(a[8],a[9],"all staged");return;}eq(rc,0,"actual one-section stage");
   long[]b=info(s);eq(b[8],a[8]+1,"one actual staged");eq(b[6],a[6],"old committed rev");eq(nativeEditable3DStage(s,g,token,expected),-7,"lost stage callback cannot stage another");same(b,info(s),"stale stage unchanged");
  }
 }
 static void mainRoute(Path root)throws Exception{
  Path p=fixture(root,"main");Path old=Files.createDirectory(p.resolve("opencore-swd-private-v1"));Files.write(old.resolve("sentinel"),new byte[]{1,2,3});
  eq(nativeEditable3DOpen(new Context(p.toFile()),true,SEED,X,Y,Z,8.2f,0,12.2f,0),-9,"blocked create spawn");ok(!Files.exists(primary(p)),"no primary on invalid spawn");
  long s=open(p,true,SEED,0);ok(s>0,"actual SWD2 create");byte[] empty=bytes(p);wire(empty,1,0);eq(open(p,false,SEED,0),-3,"one active lease");
  eq(nativeEditable3DRendererCreate(s,1,160,120),-4,"no actual GL");
  ok(create(true,160,120),"actual depth EGL");eq(nativeEditable3DRendererCreate(s,1,160,120),0,"private presenter");eq(nativeEditable3DDefaultAcquire(s,1,160,120),-17,"unsupported default actual config");eq(nativeEditable3DRelease(s,1),0,"no default route");ok(destroy(),"actual old EGL retired");
  long g=2,route=renderer(s,g);eq(nativeEditable3DDefaultAcquire(s,g,160,120),-3,"one route");eq(nativeEditable3DRelease(s,g),-3,"explicit route retirement");eq(nativeEditable3DContextLost(s,g),-4,"still actual current context");eq(edit(s,g,1),-15,"no completed accepted source");
  aim(s,g,0,-1.50f);byte[] before=draw(s,g);eq(edit(s,g,1),-15,"draw alone not edit authority");
  // Actual foreign read/draw pair; even refused transfer consumes this
  // attempted complete source, never permit retry to mint a new authority.
  ok(bind(1,0),"foreign actual draw");long[]a=info(s);eq(nativeEditable3DPresentDefault(s,g,a[6],a[133],a[135],a[151],a[56],route,a[130]),-16,"foreign actual surface");ok(bind(0,0),"actual route restored");eq(info(s)[152],0,"no authority");
  eq(nativeEditable3DPresentDefault(s,g,a[6],a[133],a[135],a[151],a[56],route,a[130]),-15,"fresh draw required");
  before=frame(s,g,route);a=info(s);eq(a[152],1,"exact accepted horizon");
  ok(bind(1,1),"actual same-size foreign surface after accepted swap");eq(edit(s,g,1),-16,"past accepted frame cannot authorize edit against a different actual surface");eq(info(s)[153],a[153],"surface refusal no edit attempt");eq(info(s)[152],0,"foreign surface invalidates cached edit authority");
  ok(bind(0,0),"restore exact leased pair");eq(edit(s,g,1),-15,"restore requires fresh draw and swap");
  before=frame(s,g,route);a=info(s);
  eq(nativeEditable3DSelect(s,g,a[6],a[133],a[135],a[151],(int)a[150]),0,"deliberate same-material selection consumes serial/horizon");eq(info(s)[151],a[151]+1,"same-material selection new serial");eq(edit(s,g,1),-15,"selection needs fresh accepted frame");
  before=frame(s,g,route);a=info(s);
  eq(nativeEditable3DPresentDefault(s,g,a[6],a[133],a[135],a[151],a[56],route,a[130]),-7,"same exact source cannot re-swap");same(a,info(s),"duplicate swap no effect");
  eq(nativeEditable3DEdit(s,g,a[6],a[133],a[135],a[151],(int)a[150],a[56],route,a[130],a[153]+1,1),-5,"stale attempt CAS");same(a,info(s),"no fresh edit report");
  eq(edit(s,g,1),0,"actual lower signed ray");receipt(s,1,-2,15);
  long[]b=info(s);eq(b[134],1,"no auto save");eq(bytes(p).length,empty.length,"authoritative primary untouched");ok(Arrays.equals(empty,bytes(p)),"no hidden save");
  eq(nativeEditable3DEdit(s,g,a[6],a[133],a[135],a[151],(int)a[150],a[56],route,a[130],a[153],1),-5,"lost result stale old scope");same(b,info(s),"exact prior receipt unchanged");
  eq(edit(s,g,1),-15,"no reuse current frame after edit");
  byte[] changed=frame(s,g,route);ok(!Arrays.equals(before,changed),"actual edited pixels differ");
  tp(s,g,12.2f,17.001f,12.2f);frame(s,g,route);eq(edit(s,g,1),0,"actual upper signed ray");receipt(s,1,-1,0);
  // A genuine ray miss consumes the accepted frame and records no forged cell.
  aim(s,g,0,1.50f);frame(s,g,route);a=info(s);eq(edit(s,g,1),1,"actual sky miss");b=info(s);eq(b[155],a[153]+1,"one accepted miss attempt");eq(b[157],1,"miss report");eq(b[169],0,"no fake edit");eq(edit(s,g,1),-15,"miss consumes horizon");
  a=info(s);eq(nativeEditable3DSelect(s,g,a[6],a[133],a[135],a[151],7),0,"select amber explicit");eq(info(s)[150],7,"selected");eq(info(s)[151],a[151]+1,"selection revision");
  boolean placed=false;
  outer:for(float x:new float[]{4.2f,8.2f,12.2f})for(float yaw:new float[]{0,1.57f,3.14f,4.71f})for(float pitch:new float[]{-.3f,-.6f,-.9f}){
   a=info(s);float y=14+(int)x/4+.001f;
   if(nativeEditable3DTeleportCurrent(s,g,a[6],a[133],a[135],x,y,12.2f)!=0)continue;
   aim(s,g,yaw,pitch);frame(s,g,route);int rc=edit(s,g,2);ok(rc==0||rc==1,"actual place or miss");
   if(rc==0){b=info(s);eq(b[175],7,"actual amber placement");edits++;placed=true;break outer;}
  }
  ok(placed,"actual selected placement");a=info(s);eq(a[138],1,"dirty");
  eq(nativeEditable3DBeginShift(s,g,a[6],a[133],a[135],1,0,0),-18,"any dirty shift refused");same(a,info(s),"dirty move no mutation");
  eq(nativeEditable3DSave(s,g,a[6],a[133],a[135],new byte[32]),-5,"stale prior digest");same(a,info(s),"no disk op on stale digest");
  // Exact accepted source/pose for same-camera saved image.
  tp(s,g,FX,FY,FZ);aim(s,g,0,-1.50f);byte[] edited=frame(s,g,route);
  eq(save(s,g),0,"explicit actual save");a=info(s);eq(a[134],a[133],"clean");eq(a[139],0,"no blocked");eq(a[197],0,"actual disk result");eq(a[200],1,"changed save");
  byte[] stored=bytes(p);wire(stored,a[133],(int)a[137]);ok(Arrays.equals(empty,Files.readAllBytes(primary(p).resolveSibling(".world.swd2.previous"))),"exact prior backup");ok(Arrays.equals(edited,frame(s,g,route)),"save ack no pixel change");
  // Actual pending shift, stale stage CAS, context retirement/resume.
  a=info(s);long t=nativeEditable3DBeginTeleport(s,g,a[6],a[133],a[135],101,62,-101,19.2f,14.001f,12.2f);ok(t>0,"explicit far vertical move");
  eq(nativeEditable3DCommit(s,g,t,0),-8,"incomplete no publish");eq(nativeEditable3DStage(s,g,t,0),0,"one exact staged payload");eq(nativeEditable3DStage(s,g,t,0),-7,"duplicate stage refused");
  eq(save(s,g),-6,"pending save refusal");frame(s,g,route);eq(edit(s,g,1),-6,"pending no edit");
  retire(s,g,route);eq(info(s)[10],t,"pending CPU retained");g++;route=renderer(s,g);eq(nativeEditable3DStage(s,g-1,t,1),-4,"old context staged command reject");
  fill(s,g,t);a=info(s);eq(nativeEditable3DCommit(s,g,t,(int)a[8]),0,"exact complete signed vertical commit");a=info(s);eq(a[12],62,"new vertical layer");frame(s,g,route);
  long back=nativeEditable3DBeginTeleport(s,g,a[6],a[133],a[135],X,Y,Z,FX,FY,FZ);ok(back>0,"return saved signed window");fill(s,g,back);a=info(s);eq(nativeEditable3DCommit(s,g,back,(int)a[8]),0,"return actual saved overlay");aim(s,g,0,-1.50f);ok(Arrays.equals(edited,frame(s,g,route)),"saved layer re-materialization exact pixels");
  // Actual concurrent reader and wrong owner cannot mutate current lease.
  final long fs=s,fg=g;AtomicReference<Throwable> f=new AtomicReference<>();Thread w=new Thread(()->{try{for(int j=0;j<500;j++){long[]v=nativeEditable3DInfo(fs);ok(v[152]==1&&v[2]==fg,"coherent accepted frame");eq(nativeEditable3DEdit(fs,fg,v[6],v[133],v[135],v[151],(int)v[150],v[56],v[114],v[130],v[153],1),-4,"wrong GL owner");}}catch(Throwable e){f.set(e);}});w.start();w.join();ok(f.get()==null,"concurrent exact read");
  retire(s,g,route);close(s);eq(open(p,true,SEED,0),-24,"no clobber existing");eq(open(p,false,SEED+1,0),-20,"wrong seed refuses");
  long reopen=open(p,false,SEED,0);ok(reopen>s,"new process lease serial");eq(info(reopen)[150],1,"selection process-only");long rr=renderer(reopen,1);aim(reopen,1,0,-1.50f);ok(Arrays.equals(edited,frame(reopen,1,rr)),"actual clean reopen same camera pixels");ok(Arrays.equals(stored,bytes(p)),"no reopen mutation");
  retire(reopen,1,rr);close(reopen);ok(Arrays.equals(new byte[]{1,2,3},Files.readAllBytes(old.resolve("sentinel"))),"old namespace untouched");
 }
 static void recover(Path root)throws Exception{
  Path p=fixture(root,"recover");long s=open(p,true,SEED,0),g=1,route=renderer(s,g);byte[] old=bytes(p);
  aim(s,g,0,-1.50f);frame(s,g,route);eq(edit(s,g,1),0,"actual edit before failing save");
  eq(inject(s,g,11,false),0,"actual postpublication cut injection");eq(save(s,g),-19,"uncertain actual CAS");long[]a=info(s);ok(a[139]>0&&a[140]==1&&a[134]==1&&a[197]==-19,"blocked exact candidate");
  byte[] published=bytes(p);ok(!Arrays.equals(old,published),"candidate published before sync error");eq(edit(s,g,1),-19,"blocked edit");eq(nativeEditable3DBeginShift(s,g,a[6],a[133],a[135],1,0,0),-19,"blocked shift");
  eq(nativeEditable3DReconcile(s,g,a[6],a[133],a[135]-1),-5,"stale reconciliation");eq(reconcile(s,g),0,"exact current candidate re-sync");a=info(s);eq(a[134],a[133],"candidate clean");ok(Arrays.equals(published,bytes(p)),"no rewritten bytes");
  // True GL and EGL failure separately, actual known teardown.
  frame(s,g,route);long[] before=info(s);eq(inject(s,g,1,false),0,"actual GL error inject");draw(s,g);a=info(s);eq(nativeEditable3DPresentDefault(s,g,a[6],a[133],a[135],a[151],a[56],route,a[130]),-13,"real postblit GL failure");
  bFault(s,g,route,before[130]);g++;route=renderer(s,g);draw(s,g);a=info(s);eq(inject(s,g,2,false),0,"actual EGL swap failure");
  eq(nativeEditable3DPresentDefault(s,g,a[6],a[133],a[135],a[151],a[56],route,a[130]),-13,"real EGL failure");bFault(s,g,route,a[130]);close(s);
  // Pending residue must not magically recover, explicit retired consent.
  s=open(p,false,SEED,0);g=1;route=renderer(s,g);tp(s,g,12.2f,17.001f,12.2f);aim(s,g,0,-1.50f);frame(s,g,route);eq(edit(s,g,1),0,"actual second floor edit");
  old=bytes(p);eq(inject(s,g,10,false),0,"actual fsynced pending failure");eq(save(s,g),-19,"blocked residue");Path pending=primary(p).resolveSibling(".world.swd2.pending");byte[] candidate=Files.readAllBytes(pending);
  ok(Arrays.equals(old,bytes(p))&&!Arrays.equals(candidate,old),"old primary exact pending separate");
  eq(reconcile(s,g),-19,"no implicit fallback");retire(s,g,route);a=info(s);eq(nativeEditable3DClose(s,a[6],a[133],a[135]),-19,"blocked strict close");
  long consent=nativeEditable3DPrepareDiscard(s,a[6],a[133],a[135]);ok(consent>0,"exact retired discard token");eq(nativeEditable3DConfirmDiscard(s,consent,false),-22,"cancel consent");eq(nativeEditable3DConfirmDiscard(s,consent,true),-7,"consumed token");
  a=info(s);consent=nativeEditable3DPrepareDiscard(s,a[6],a[133],a[135]);eq(nativeEditable3DConfirmDiscard(s,consent,true),0,"explicit volatile discard release");ok(nativeEditable3DInfo(s)==null,"no live owner");
  eq(open(p,false,SEED,0),-20,"reopen residue refuses");ok(Arrays.equals(old,bytes(p))&&Arrays.equals(candidate,Files.readAllBytes(pending)),"no deletion or fallback");
 }
 static void bFault(long s,long g,long route,long completed){long[]a=info(s);eq(a[53],2,"uncertain actual GL retirement");eq(a[130],completed,"no accepted swap");eq(a[152],0,"no authority");eq(edit(s,g,1),-13,"uncertain no edit");
  eq(nativeEditable3DDefaultRetire(s,g,route),-13,"uncertain no fake retire");eq(nativeEditable3DRelease(s,g),-13,"uncertain no fake release");eq(nativeEditable3DContextLost(s,g),-4,"still current EGL");ok(destroy(),"actual known EGL destroy");eq(nativeEditable3DContextLost(s,g),0,"trusted actual retirement");}
 static void child(Path p,String mode)throws Exception{
  long s=open(p,false,SEED,0);ok(s>0,"actual child open");long route=renderer(s,1);aim(s,1,0,-1.50f);frame(s,1,route);eq(edit(s,1,1),0,"actual child ray");
  if(mode.equals("dirty"))Runtime.getRuntime().halt(93);
  if(mode.equals("pending"))eq(inject(s,1,10,true),0,"cut pending child");
  if(mode.equals("published"))eq(inject(s,1,11,true),0,"cut published child");
  eq(save(s,1),0,"actual child save");Runtime.getRuntime().halt(93);
 }
 static void cross(Path root)throws Exception{
  for(String mode:new String[]{"dirty","saved","pending","published"}){
   Path p=fixture(root,"cross-"+mode);long s=open(p,true,SEED,0);byte[] old=bytes(p);close(s);
   Process process=new ProcessBuilder(Path.of(System.getProperty("java.home"),"bin","java").toString(),"-Xcheck:jni","-ea","-Djava.library.path="+System.getProperty("java.library.path"),"-cp",System.getProperty("java.class.path"),Editable3DHostTest.class.getName(),"child",p.toString(),mode).redirectErrorStream(true).start();
   byte[] log=process.getInputStream().readAllBytes();eq(process.waitFor(),93,"actual child exit "+mode+" "+new String(log));
   if(mode.equals("pending")){ok(Arrays.equals(old,bytes(p))&&Files.exists(primary(p).resolveSibling(".world.swd2.pending")),"actual cut pending residue");eq(open(p,false,SEED,0),-20,"no fallback after abrupt child");}
   else{s=open(p,false,SEED,0);long[]a=info(s);eq(a[133],mode.equals("dirty")?1:2,"explicit actual cross-JVM reopen");if(mode.equals("dirty"))ok(Arrays.equals(old,bytes(p)),"no auto save on process death");else wire(bytes(p),2,1);close(s);}
  }
 }
 static void discardDirty(Path root)throws Exception{
  Path p=fixture(root,"dirty-discard");long s=open(p,true,SEED,0);byte[] old=bytes(p);long route=renderer(s,1);aim(s,1,0,-1.50f);frame(s,1,route);eq(edit(s,1,1),0,"actual unsaved ray");
  long[]a=info(s);eq(nativeEditable3DPrepareDiscard(s,a[6],a[133],a[135]),-4,"consent only exact retired owner");retire(s,1,route);a=info(s);eq(nativeEditable3DClose(s,a[6],a[133],a[135]),-18,"dirty close refuses");
  long token=nativeEditable3DPrepareDiscard(s,a[6],a[133],a[135]);ok(token>0,"exact dirty consent");
  long rr=renderer(s,2);retire(s,2,rr);eq(nativeEditable3DConfirmDiscard(s,token,true),-7,"new context invalidates prior consent");
  a=info(s);token=nativeEditable3DPrepareDiscard(s,a[6],a[133],a[135]);eq(nativeEditable3DConfirmDiscard(s,token,true),0,"explicit dirty volatile discard");
  ok(Arrays.equals(old,bytes(p)),"authoritative unchanged");s=open(p,false,SEED,0);eq(info(s)[133],1,"explicit reopen old clean");close(s);
 }
 static void entryError(Path root)throws Exception{
  // Each operation gets a genuinely pending thread EGL_BAD_SURFACE error.
  // Stale scalar/lease validation must not consume it or falsely latch.
  for(int kind=0;kind<3;kind++){
   Path p=fixture(root,"entry-error-"+kind);long s=open(p,true,SEED,0),g=1;
   ok(create(false,160,120),"actual pbuffer for entry error");eq(nativeEditable3DRendererCreate(s,g,160,120),0,"create before entry error");
   long route=0;if(kind!=0)route=nativeEditable3DDefaultAcquire(s,g,160,120);
   if(kind==1)draw(s,g);if(kind==2)frame(s,g,route);
   long[]a=info(s);ok(rawEglError(),"actual EGL_BAD_SURFACE remains thread-local");
   if(kind==0)eq(nativeEditable3DDefaultAcquire(s,g,161,120),-1,"bad size before entry capture");
   if(kind==1)eq(nativeEditable3DPresentDefault(s,g,a[6]-1,a[133],a[135],a[151],a[56],route,a[130]),-5,"stale swap before entry capture");
   if(kind==2)eq(nativeEditable3DEdit(s,g,a[6],a[133],a[135],a[151],(int)a[150],a[56],route,a[130],a[153]+1,1),-5,"stale ray before entry capture");
   same(a,info(s),"stale/bad request has no EGL authority side-effect");
   if(kind==0)eq(nativeEditable3DDefaultAcquire(s,g,160,120),-13,"owned entry error before acquire getters latches");
   if(kind==1)eq(nativeEditable3DPresentDefault(s,g,a[6],a[133],a[135],a[151],a[56],route,a[130]),-13,"owned entry error before present getters latches");
   if(kind==2)eq(edit(s,g,1),-13,"owned entry error before edit getters latches");
   long[]b=info(s);eq(b[53],2,"actual uncertainty");eq(b[127],a[127],"no transfer attempt");eq(b[130],a[130],"no new accepted swap");eq(b[153],a[153],"no ray attempt");eq(b[133],a[133],"no world delta");
   eq(nativeEditable3DContextLost(s,g),-4,"still live actual context");ok(destroy(),"actual known teardown");eq(nativeEditable3DContextLost(s,g),0,"explicit known loss");close(s);
  }
 }
 static void cleanCloseRecovery(Path root)throws Exception{
  for(boolean repairFirst:new boolean[]{true,false}){
   Path p=fixture(root,repairFirst?"close-repaired":"close-obstruction");long s=open(p,true,SEED,0);byte[] old=bytes(p);
   Path dir=primary(p).getParent();Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwxr-xr-x"));
   long[]a=info(s);eq(nativeEditable3DClose(s,a[6]-1,a[133],a[135]),-5,"stale close no disk receipt");same(a,info(s),"no fabricated close attempt");
   eq(nativeEditable3DClose(s,a[6],a[133],a[135]),-21,"actual clean close disk guard rejection");a=info(s);eq(a[209],1,"actual clean rejection receipt");
   eq(nativeEditable3DPrepareDiscard(s,a[6],a[133],a[135]),-1,"dirty discard not clean recovery");eq(nativeEditable3DPrepareCloseRecovery(s,a[6],a[133],a[135],a[210]+1),-7,"wrong exact rejection id");
   long token=nativeEditable3DPrepareCloseRecovery(s,a[6],a[133],a[135],a[210]);ok(token>0,"distinct clean token");eq(nativeEditable3DConfirmDiscard(s,token,true),-7,"wrong discard API");
   eq(nativeEditable3DConfirmCloseRecovery(s,token+1,true),-7,"wrong clean token");eq(nativeEditable3DConfirmCloseRecovery(s,token,false),-22,"explicit cancel consumes distinct token");
   eq(nativeEditable3DConfirmCloseRecovery(s,token,true),-7,"old canceled token stale");
   a=info(s);token=nativeEditable3DPrepareCloseRecovery(s,a[6],a[133],a[135],a[210]);ok(token>0,"fresh exact clean token");
   long oldRejection=a[210];eq(nativeEditable3DClose(s,a[6],a[133],a[135]),-21,"new actual normal close refusal");eq(info(s)[210],oldRejection+1,"fresh actual rejection serial");eq(nativeEditable3DConfirmCloseRecovery(s,token,true),-7,"new rejection invalidates prior consent");
   a=info(s);token=nativeEditable3DPrepareCloseRecovery(s,a[6],a[133],a[135],a[210]);ok(token>0,"latest exact clean token");
   if(repairFirst){
    Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwx------"));eq(nativeEditable3DConfirmCloseRecovery(s,token,true),-25,"repaired disk normal close precedence, no automatic release");eq(info(s)[209],0,"old obstruction cleared");close(s);
   }else{
    eq(nativeEditable3DConfirmCloseRecovery(s,token,true),0,"explicit same actual obstruction release");ok(nativeEditable3DInfo(s)==null,"clean volatile owner released only after confirmation");
    Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwx------"));
   }
   ok(Arrays.equals(old,bytes(p)),"clean recovery never writes or deletes");s=open(p,false,SEED,0);eq(info(s)[133],1,"authoritative explicit reopen after repair");close(s);
  }
 }
 public static void main(String[]args)throws Exception{
  if(args.length==3&&args[0].equals("child")){child(Path.of(args[1]),args[2]);return;}
  Path root=Path.of(args[0]);mainRoute(root);recover(root);discardDirty(root);entryError(root);cleanCloseRecovery(root);cross(root);
  System.out.println("PASS actual SWD2 editable 3D JNI checks="+checks+" exact RGBA+D24 frames="+frames+" pixels="+(frames*19200)+" accepted explicit swaps="+swaps+" exact default-color pixels="+(swaps*19200)+" stamped seam/placement edits="+edits+"; four actual subprocess cuts; no physical display claim");
 }
}
