// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
/** Host-only JNI binary-name test; not packaged in Android app. */
public final class NativeModInspector{
    private static native byte[] nativeInspectNativeMod(byte[] data);
    private static final int[] LIMITS={48,17,512,96,96};
    private static void check(boolean yes,String text){if(!yes)throw new AssertionError(text);}
    private static int u16(byte[] b,int i){return (b[i]&255)|((b[i+1]&255)<<8);}
    private static String hex(byte[] b,int a,int z){return HexFormat.of().formatHex(b,a,z);}
    private static byte[] ascii(String s){return s.getBytes(StandardCharsets.US_ASCII);}
    private static String[] report(byte[] b,int status,int extensions,int items,int recipes){
        check(b!=null&&b.length>=94&&b.length<=863,"bounded report length");
        check(Arrays.equals(Arrays.copyOfRange(b,0,4),ascii("NMI1")),"magic");
        check(u16(b,4)==status&&u16(b,6)==2&&u16(b,8)==115&&u16(b,18)==0,"status/version/builtins/reserved");
        check(u16(b,10)==extensions&&u16(b,12)==items&&u16(b,14)==recipes&&u16(b,16)==(status==0?1:0),"exact counts");
        String[] result=new String[5];int at=84;
        for(int i=0;i<5;i++){
            check(at+2<=b.length,"length prefix");int n=u16(b,at);at+=2;
            check(n<=LIMITS[i]&&at+n<=b.length,"bounded text");
            for(int k=at;k<at+n;k++){int c=b[k]&255;check((c>=33&&c<=126)||(i==2&&c==9),"safe ASCII");}
            result[i]=new String(b,at,n,StandardCharsets.US_ASCII);at+=n;
        }
        check(at==b.length,"no trailing bytes");
        if(status!=0){check(b.length==94,"fixed error");for(int i=10;i<b.length;i++)check(b[i]==0,"all failure fields zero");}
        return result;
    }
    private static void error(String s,int status){report(nativeInspectNativeMod(ascii(s)),status,0,0,0);}
    // 65536 exact bytes, bounded lines and unique plain item names. Build a
    // deterministic valid maximal-length document independently of Rust parser.
    private static byte[] exact64k(){
        StringBuilder b=new StringBuilder("NMOD1\tboundary\t1.0.0\n");
        final int count=600;
        String suffix="\t64\tplain\n";
        int base=String.format(Locale.ROOT,"item\tboundary:x%04d",0).length()+suffix.length();
        int needed=65536-b.length()-count*base;
        check(needed>=0&&needed<=count*82,"valid boundary names");
        int average=needed/count,remainder=needed%count;
        for(int i=0;i<count;i++){
            String prefix=String.format(Locale.ROOT,"item\tboundary:x%04d",i);
            int padding=average+(i<remainder?1:0);
            check(padding<=82,"valid boundary name");
            b.append(prefix).append("a".repeat(padding)).append(suffix);
        }
        check(b.length()==65536,"exact input bound");return ascii(b.toString());
    }
    public static void main(String[] args)throws Exception{
        System.loadLibrary("voxelpreview");
        byte[] live=MainActivity.nativeSave();check(live!=null&&live.length==12304,"VXL ABI");
        byte[] demo=Files.readAllBytes(Path.of(args[0]));
        byte[] r=nativeInspectNativeMod(demo);
        check(Arrays.equals(report(r,0,2,2,1),new String[]{"native_demo","1.0.0","native_demo:amber_tile\tfinish=matte","native_demo:amber_tile","native_demo:make_amber_tile"}),"exact sample fields");
        check(hex(r,20,52).equals("a63d3734c68f4c134175b3fc3809c35680bdf01b559a274183f15a76d99fedfd"),"registry SHA");
        check(hex(r,52,84).equals("09d92d4377e8432e875427b10da6f8d7948c867cddf69422a4fc772b137a5c27"),"pack SHA");
        List<String> lines=new ArrayList<>(Arrays.asList(new String(demo,StandardCharsets.US_ASCII).stripTrailing().split("\n")));
        String header=lines.remove(0);Collections.reverse(lines);
        byte[] reversed=ascii(header+"\n"+String.join("\n",lines)+"\n");
        check(Arrays.equals(r,nativeInspectNativeMod(reversed)),"canonical reorder exact report");
        byte[] changed=nativeInspectNativeMod(ascii(new String(demo,StandardCharsets.US_ASCII).replace("slate_chunk=2","slate_chunk=3")));
        report(changed,0,2,2,1);
        check(hex(r,20,52).equals(hex(changed,20,52))&&!hex(r,52,84).equals(hex(changed,52,84)),"recipe change identity not state registry");
        byte[] empty=nativeInspectNativeMod(ascii("NMOD1\tempty\t65535.65535.65535"));
        check(Arrays.equals(report(empty,0,0,0,0),new String[]{"empty","65535.65535.65535","","",""}),"valid empty declarations");
        for(byte[] a:new byte[][]{null,new byte[0],new byte[65537],new byte[2*1024*1024]})report(nativeInspectNativeMod(a),1,0,0,0);
        byte[] max=exact64k();int maxItems=new String(max,StandardCharsets.US_ASCII).split("\n").length-1;
        report(nativeInspectNativeMod(max),0,0,maxItems,0);
        report(nativeInspectNativeMod(Arrays.copyOf(max,65537)),1,0,0,0);
        report(nativeInspectNativeMod(new byte[]{(byte)0xff}),2,0,0,0);
        error("NMOD2\ta\t1.0.0",4);
        error("NMOD1\tminecraft\t1.0.0",6);
        error("NMOD1\ta\t01.0.0",7);
        error("NMOD1\ta\t1.0.0\r\n",8);
        error("NMOD1\ta\t1.0.0\nscript\ta:x\tbin",10);
        error("NMOD1\ta\t1.0.0\nitem\ta:x\t1\tjava",11);
        error("NMOD1\ta\t1.0.0\ndepends\tb\t1.0.0",14);
        error("NMOD1\ta\t1.0.0\ndepends\ta\t1.0.0",16);
        error("NMOD1\ta\t1.0.0\nblock\ta:x\tstorage_only",20);
        error("NMOD1\ta\t1.0.0\nitem\ta:x\t1\tplain\nitem\ta:x\t1\tplain",21);
        error("NMOD1\ta\t1.0.0\nitem\ta:x\t1\tplain\nrecipe\ta:r\tshapeless\ta:x\t1\ta:x=1",25);
        error("NMOD1\ta\t1.0.0\nitem\ta:x\t0\tplain",26);
        // No implicit multi-package ingestion or ZIP/JAR dispatch.
        error("NMOD1\ta\t1.0.0\nNMOD1\tb\t1.0.0",10);
        error("PK\u0003\u0004ZIP",4);
        ExecutorService pool=Executors.newFixedThreadPool(4);
        List<Future<?>> fs=new ArrayList<>();
        for(int t=0;t<4;t++)fs.add(pool.submit(()->{for(int i=0;i<64;i++){
            check(Arrays.equals(r,nativeInspectNativeMod(demo)),"parallel identity");
            error("NMOD1\ta\t1.0.0\ndepends\tb\t1.0.0",14);
        }}));
        for(Future<?> f:fs)f.get();pool.shutdown();
        check(Arrays.equals(live,MainActivity.nativeSave()),"no VXL state mutation");
        check(!MainActivity.nativeLoad(demo),"NMOD1 not VXL");
        check(Arrays.equals(live,MainActivity.nativeSave())&&MainActivity.nativeLoad(live),"old VXL unchanged");
        System.out.println("NMI1 sample bytes="+r.length+" registry="+hex(r,20,52)+" pack="+hex(r,52,84));
        System.out.println("PASS actual Java-JNI-Rust NMOD1 original demo, exact 65536-byte input/"+maxItems+" items, 512 parallel inspections, errors/missing dep/canonical identity and VXL isolation");
    }
}
