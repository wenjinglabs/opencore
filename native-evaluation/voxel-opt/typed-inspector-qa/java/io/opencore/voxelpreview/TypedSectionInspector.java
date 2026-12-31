// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.*;
import java.util.concurrent.*;
import java.nio.*;
import java.util.zip.CRC32;
/** Host-only test class with production JNI binary name; never packaged in APK. */
public final class TypedSectionInspector{
    private static native int[] nativeInspectTypedSection(byte[] data);
    private static final int HEADER=20,N=4096,SIZE=4120,LEN=92;
    private static void check(boolean yes,String reason){if(!yes)throw new AssertionError(reason);}
    private static int at(int x,int y,int z){return x+16*z+256*y;}
    private static byte[] fixture(int x,int y,int z,int fill,int... edits){
        byte[] d=new byte[SIZE];
        ByteBuffer b=ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN);
        b.put(new byte[]{'M','C','S','R',1,1,0,0});b.putInt(x).putInt(y).putInt(z);
        Arrays.fill(d,HEADER,HEADER+N,(byte)fill);
        for(int i=0;i<edits.length;i+=2)d[HEADER+edits[i]]=(byte)edits[i+1];
        crc(d);return d;
    }
    private static void crc(byte[] data){
        CRC32 c=new CRC32();c.update(data,0,SIZE-4);
        ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN).putInt(SIZE-4,(int)c.getValue());
    }
    private static void invalid(byte[] d,int status){
        int[] r=nativeInspectTypedSection(d);check(r!=null&&r.length==LEN,"invalid report length");
        for(int i=0;i<LEN;i++){
            int v=i==0||i==6?1:i==1?status:i==7?72:-1;
            check(r[i]==v,"invalid-report sentinel "+i);
        }
    }
    private static boolean supported(int id){return id<=6||(id>=9&&id<=11);}
    private static int[] verify(byte[] data){
        int[] r=nativeInspectTypedSection(data);check(r!=null&&r.length==LEN,"report length");
        check(r[0]==1&&r[1]==0&&r[6]==1&&r[7]==72&&r[8]==N,"schema/import");
        ByteBuffer src=ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN);
        check(r[3]==src.getInt(8)&&r[4]==src.getInt(12)&&r[5]==src.getInt(16),"origin");
        int[] hist=new int[72];int unsupported=-1;
        for(int i=0;i<N;i++){
            int id=Byte.toUnsignedInt(data[HEADER+i]);check(id<72,"fixture state");hist[id]++;
            if(unsupported<0&&!supported(id))unsupported=i;
        }
        int distinct=0;for(int i=0;i<72;i++){if(hist[i]>0)distinct++;check(hist[i]==r[20+i],"histogram");}
        check(r[9]==distinct&&r[10]==hist[0]+hist[1]+hist[2]&&r[11]==N-r[10]
            &&r[12]==(distinct==1?0:1)&&r[13]==(distinct==1?0:N),"metadata/density");
        if(unsupported>=0){
            check(r[2]==16&&r[14]==-1&&r[15]==-1&&r[16]==Byte.toUnsignedInt(data[HEADER+unsupported])
              &&r[17]==unsupported%16&&r[18]==unsupported/256&&r[19]==(unsupported/16)%16,"unsupported mesh detection");
        }else{
            int known=0,deferred=0;int[][] dir={{1,0,0},{-1,0,0},{0,1,0},{0,-1,0},{0,0,1},{0,0,-1}};
            for(int y=0;y<16;y++)for(int z=0;z<16;z++)for(int x=0;x<16;x++){
                if(Byte.toUnsignedInt(data[HEADER+at(x,y,z)])<=2)continue;
                for(int[] d:dir){
                    int a=x+d[0],b=y+d[1],c=z+d[2];
                    if(a<0||b<0||c<0||a>=16||b>=16||c>=16)deferred++;
                    else if(Byte.toUnsignedInt(data[HEADER+at(a,b,c)])<=2)known++;
                }
            }
            check(r[2]==0&&r[14]==known&&r[15]==deferred,"exact unit mesh known/deferred");
            for(int i=16;i<20;i++)check(r[i]==-1,"supported location sentinel");
        }
        return r;
    }
    private static void sample(String label,byte[] data){System.out.println(label+","+Arrays.toString(verify(data)));}
    public static void main(String[] args)throws Exception{
        System.loadLibrary("voxelpreview");
        byte[] live=MainActivity.nativeSave();check(live!=null&&live.length==12304,"old VXL save ABI");
        byte[] rock=fixture(-16,32,0,3),air=fixture(0,0,0,2);
        byte[] mixed=fixture(-30000000,16,30000000,0,at(1,1,1),9,at(0,0,0),3,at(8,8,8),1,at(9,9,9),2);
        sample("rock",rock);sample("air",air);sample("mixed",mixed);
        for(int id=0;id<72;id++){
            byte[] uniform=fixture(16,0,-32,id);verify(uniform);
            byte[] single=fixture(0,0,0,0,at(4,7,12),id);verify(single);
        }
        byte[] checker=fixture(0,0,0,0);
        for(int y=0;y<16;y++)for(int z=0;z<16;z++)for(int x=0;x<16;x++)
            checker[HEADER+at(x,y,z)]=(byte)(((x+y+z)&1)==0?3:0);
        crc(checker);sample("checker",checker);
        byte[] lever=fixture(0,0,0,0,at(4,7,12),40);sample("unsupported_lever",lever);
        invalid(null,9);invalid(new byte[0],9);invalid(new byte[4119],9);invalid(new byte[4121],9);
        invalid(new byte[2*1024*1024],9); // length checked, no native copy/allocation.
        byte[] bad=rock.clone();bad[0]=0;invalid(bad,10);
        bad=rock.clone();bad[5]=2;crc(bad);invalid(bad,10);
        bad=rock.clone();bad[7]=1;crc(bad);invalid(bad,10);
        bad=rock.clone();bad[20]^=1;invalid(bad,11);
        bad=rock.clone();bad[20]=(byte)255;crc(bad);invalid(bad,13);
        bad=rock.clone();bad[8]=1;crc(bad);invalid(bad,3);
        bad=rock.clone();ByteBuffer.wrap(bad).order(ByteOrder.LITTLE_ENDIAN).putInt(8,30000016);crc(bad);invalid(bad,3);
        // Parallel typed inspections use independent bounded local Rust cores.
        ExecutorService pool=Executors.newFixedThreadPool(4);
        List<Future<?>> futures=new ArrayList<>();
        for(int t=0;t<4;t++)futures.add(pool.submit(()->{for(int i=0;i<32;i++){verify(checker);verify(lever);}}));
        for(Future<?> f:futures)f.get();pool.shutdown();
        check(Arrays.equals(live,MainActivity.nativeSave()),"inspector changed live world");
        check(!MainActivity.nativeLoad(rock),"MCSR must not enter VXL save path");
        check(Arrays.equals(live,MainActivity.nativeSave()),"invalid old-load path mutated live world");
        check(MainActivity.nativeLoad(live)&&Arrays.equals(live,MainActivity.nativeSave()),"old VXL roundtrip");
        System.out.println("PASS actual Java-JNI-Rust typed inspection: all72 states, exact independent exposed faces, invalid input, parallel isolation, old VXL ABI");
    }
}
