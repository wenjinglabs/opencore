package io.opencore.voxelpreview;
import java.util.*;
import java.nio.*;
import java.util.zip.CRC32;
import java.util.concurrent.*;
public class TypedSectionInspector {
 static native int[] nativeInspectTypedSection(byte[] data);
 static long checks;
 static synchronized void eq(boolean v){if(!v)throw new AssertionError("at assertion "+checks);checks++;}
 static void crc(byte[] d){CRC32 c=new CRC32();c.update(d,0,d.length-4);ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN).putInt(d.length-4,(int)c.getValue());}
 static byte[] fixture(int[] o,int[] cells){
  byte[] d=new byte[4120];ByteBuffer b=ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN);b.put(new byte[]{'M','C','S','R',1,1,0,0});
  for(int v:o)b.putInt(v);for(int v:cells)b.put((byte)v);crc(d);return d;
 }
 static boolean supported(int id){return id<=6||(id>=9&&id<=11);}
 static void verify(byte[] d){
  byte[] before=d.clone();int[] a=nativeInspectTypedSection(d);eq(Arrays.equals(d,before));eq(a!=null&&a.length==92);
  int[] hist=new int[72];int bad=-1;
  for(int i=0;i<4096;i++){int v=Byte.toUnsignedInt(d[20+i]);hist[v]++;if(bad<0&&!supported(v))bad=i;}
  int distinct=0;for(int i=0;i<72;i++){eq(a[20+i]==hist[i]);if(hist[i]>0)distinct++;}
  ByteBuffer f=ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN);
  eq(a[0]==1&&a[1]==0&&a[3]==f.getInt(8)&&a[4]==f.getInt(12)&&a[5]==f.getInt(16)&&a[6]==1&&a[7]==72&&a[8]==4096);
  int air=hist[0]+hist[1]+hist[2];
  eq(a[9]==distinct&&a[10]==air&&a[11]==4096-air&&a[12]==(distinct==1?0:1)&&a[13]==(distinct==1?0:4096));
  if(bad>=0){eq(a[2]==16&&a[14]==-1&&a[15]==-1&&a[16]==Byte.toUnsignedInt(d[20+bad])&&a[17]==bad%16&&a[18]==bad/256&&a[19]==bad/16%16);}
  else{
   int faces=0,deferred=0;int[][] dirs={{1,0,0},{-1,0,0},{0,1,0},{0,-1,0},{0,0,1},{0,0,-1}};
   for(int i=0;i<4096;i++){
    if(Byte.toUnsignedInt(d[20+i])<3)continue;
    int x=i%16,y=i/256,z=i/16%16;
    for(int[] dir:dirs){int px=x+dir[0],py=y+dir[1],pz=z+dir[2];
      if(px<0||px>15||py<0||py>15||pz<0||pz>15)deferred++;
      else if(Byte.toUnsignedInt(d[20+px+16*pz+256*py])<3)faces++;
    }
   }
   eq(a[2]==0&&a[14]==faces&&a[15]==deferred&&a[16]==-1&&a[17]==-1&&a[18]==-1&&a[19]==-1);
  }
 }
 static void reject(byte[] d,int status){
   int[] a=nativeInspectTypedSection(d);eq(a!=null&&a.length==92);
   for(int i=0;i<a.length;i++){int want=i==0||i==6?1:i==1?status:i==7?72:-1;eq(a[i]==want);}
 }
 public static void main(String[] args)throws Exception{
  System.load(args[0]);byte[] game=MainActivity.nativeSave();eq(game!=null&&game.length==12304);
  int[] cells=new int[4096];int[] origin={-30000000,30000000,-16};
  for(int raw=0;raw<72;raw++){Arrays.fill(cells,raw);verify(fixture(origin,cells));}
  Random r=new Random(0x8103facL);int[] allowed={0,1,2,3,4,5,6,9,10,11};
  byte[][] inputs=new byte[120][];
  for(int mode=0;mode<inputs.length;mode++){
   for(int i=0;i<4096;i++)cells[i]=switch(mode%6){case 0->i%72;case 1->allowed[r.nextInt(allowed.length)];case 2->r.nextInt(72);case 3->(i%16+i/16%16+i/256)%2==0?6:0;case 4->i%4093==0?11:1;default->i%37==0?3:2;};
   inputs[mode]=fixture(new int[]{((mode%5)-2)*16,0,((mode%7)-3)*16},cells);verify(inputs[mode]);
  }
  byte[] valid=fixture(origin,new int[4096]);
  reject(null,9);for(int n:new int[]{0,1,20,4119,4121,65536})reject(Arrays.copyOf(valid,n),9);
  for(int i=0;i<8;i++){byte[] b=valid.clone();b[i]^=1;crc(b);reject(b,10);}
  for(int i=8;i<20;i+=4){byte[] b=valid.clone();b[i]|=1;crc(b);reject(b,3);}
  for(int i=20;i<4116;i++){byte[] b=valid.clone();b[i]=(byte)(i%2==0?72:255);crc(b);reject(b,13);}
  for(int i=20;i<4120;i+=17){byte[] b=valid.clone();b[i]^=1;reject(b,11);}
  ExecutorService ex=Executors.newFixedThreadPool(8);List<Future<?>> fs=new ArrayList<>();
  for(int thread=0;thread<8;thread++){final int n=thread;fs.add(ex.submit(()->{for(int i=0;i<100;i++)verify(inputs[(i+n)%inputs.length]);}));}
  for(Future<?> f:fs)f.get();ex.shutdown();eq(Arrays.equals(game,MainActivity.nativeSave()));
  System.out.println("PASS "+checks+" independent actual JNI checks (histogram/mesh/deferred/errors/parallel), original game save byte-for-byte unchanged");
 }
}
