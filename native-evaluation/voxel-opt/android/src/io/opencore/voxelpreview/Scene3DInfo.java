package io.opencore.voxelpreview;

import java.util.Arrays;

/** Strict immutable decoder for frozen source-only OriginalScene3DPreview Info112 schema1.
 * A checked vector describes native CPU state / historical offscreen receipts,
 * not a fresh draw, current EGL ownership, screen or physical presentation.
 */
final class Scene3DInfo {
    static final int LENGTH=112, RADIUS=1, HEIGHT=2, SECTIONS=18, HOT=8192, WIRE=8252;
    static final int LIMIT_XZ=1_874_999, LAYER_MIN=-64,LAYER_MAX=62;
    static final int SCRATCH=16384*24, CACHE_CPU=512*1024,CACHE_GPU=2*1024*1024;
    private static final int METADATA_MAX=1024*1024;
    private final long[] v;
    private Scene3DInfo(long[] checked){v=checked;}
    long at(int index){return v[index];}
    long lease(){return v[1];} long generation(){return v[2];} long lastGeneration(){return v[3];}
    long owner(){return v[4];} long epoch(){return v[5];} long revision(){return v[6];}
    boolean pending(){return v[7]==1;} int staged(){return (int)v[8];} int total(){return (int)v[9];} long ticket(){return v[10];}
    int x(){return (int)v[11];} int layer(){return (int)v[12];} int z(){return (int)v[13];}
    int pendingX(){return (int)v[28];} int pendingLayer(){return (int)v[29];} int pendingZ(){return (int)v[30];}
    int profile(){return (int)v[31];}
    int width(){return (int)v[50];} int height(){return (int)v[51];} int fault(){return (int)v[53];}
    boolean frontPresent(){return v[54]==1;} boolean frontCpuCurrent(){return v[55]==1;}
    long frontSequence(){return v[56];} long completed(){return v[67];}
    boolean frontEligible(){return v[108]==1;}
    boolean targetPresent(){return v[96]==1;} long targetSerial(){return v[97];}
    boolean copyPresent(){return v[100]==1;} boolean copyCurrent(){return v[101]==1;} long copySequence(){return v[106];}
    float local(int i){if(i<0||i>=6)throw new IllegalArgumentException("pose");return Float.intBitsToFloat((int)v[22+i]);}
    double global(int i){if(i<0||i>=3)throw new IllegalArgumentException("position");return Double.longBitsToDouble(v[19+i]);}
    long rawLocal(int i){return v[22+i];} long rawGlobal(int i){return v[19+i];}
    boolean exact(Scene3DInfo b){return b!=null&&Arrays.equals(v,b.v);}
    boolean sameIdentity(Scene3DInfo b){return b!=null&&lease()==b.lease()&&owner()==b.owner()&&profile()==b.profile();}
    boolean sameWindow(Scene3DInfo b){return sameIdentity(b)&&epoch()==b.epoch()&&x()==b.x()&&layer()==b.layer()&&z()==b.z();}
    boolean sameCommitted(Scene3DInfo b){return sameWindow(b)&&revision()==b.revision()&&samePose(b);}
    boolean exactCpu(Scene3DInfo b){return sameIdentity(b)&&rangeEq(v,b.v,4,50)&&rangeEq(v,b.v,83,93);}
    boolean freshRenderer(){return zero(v,54,73)&&zero(v,96,109)&&v[74]==0&&zero(v,76,83);}
    boolean zeroCpuCounters(){return zero(v,83,93);}
    boolean samePose(Scene3DInfo b){return b!=null&&rangeEq(v,b.v,19,28);}
    boolean sameGlobal(Scene3DInfo b){return b!=null&&rangeEq(v,b.v,19,22);}
    boolean sameAngles(Scene3DInfo b){return b!=null&&rangeEq(v,b.v,25,27);}
    boolean sameVelocity(Scene3DInfo b){return b!=null&&v[27]==b.v[27];}
    boolean samePending(Scene3DInfo b){return b!=null&&rangeEq(v,b.v,7,11)&&rangeEq(v,b.v,28,31);}
    boolean sameGeneration(Scene3DInfo b){return sameIdentity(b)&&generation()==b.generation()&&lastGeneration()==b.lastGeneration()&&width()==b.width()&&height()==b.height();}
    boolean sameFrontReceipt(Scene3DInfo b){return b!=null&&v[54]==b.v[54]&&rangeEq(v,b.v,56,66);}
    boolean sameTarget(Scene3DInfo b){return b!=null&&rangeEq(v,b.v,96,100);}
    boolean sameCopyReceipt(Scene3DInfo b){return b!=null&&v[100]==b.v[100]&&rangeEq(v,b.v,102,108);}
    boolean localFeet(float x,float y,float z){return v[22]==bits(x)&&v[23]==bits(y)&&v[24]==bits(z);}
    boolean initialPose(float x,float y,float z){return localFeet(x,y,z)&&v[25]==bits(0f)&&v[26]==bits(-0.24f)&&v[27]==bits(0f);}
    static long bits(float f){return Integer.toUnsignedLong(Float.floatToRawIntBits(f));}
    private static boolean rangeEq(long[] a,long[] b,int l,int h){for(int i=l;i<h;i++)if(a[i]!=b[i])return false;return true;}
    private static boolean zero(long[] a,int l,int h){for(int i=l;i<h;i++)if(a[i]!=0)return false;return true;}
    private static boolean within(long x,long l,long h){return x>=l&&x<=h;}
    private static boolean flag(long x){return x==0||x==1;}
    static boolean center(long x,long y,long z){return within(x,-LIMIT_XZ,LIMIT_XZ)&&within(y,LAYER_MIN,LAYER_MAX)&&within(z,-LIMIT_XZ,LIMIT_XZ);}
    static boolean feet(float x,float y,float z){return Float.isFinite(x)&&Float.isFinite(y)&&Float.isFinite(z)&&x>=.29f&&z>=.29f&&x<=48f-.29f&&z<=48f-.29f&&y>=0f&&y<=32f-1.78f;}
    static boolean size(int w,int h){return within(w,1,512)&&within(h,1,512);}
    static int incoming(int x,int y,int z,int tx,int ty,int tz){
        return SECTIONS-Math.max(0,3-Math.abs(x-tx))*Math.max(0,2-Math.abs(y-ty))*Math.max(0,3-Math.abs(z-tz));
    }
    static long next(long v){return v>=0&&v<Long.MAX_VALUE?v+1:-1;}
    private static long satAdd(long a,long b){return a>Long.MAX_VALUE-b?Long.MAX_VALUE:a+b;}
    private static boolean structural(long[] a,long expected){
        if(a==null||a.length!=LENGTH||expected<=0||a[0]!=1||a[1]!=expected||a[2]<0||a[3]<0||
                a[2]!=0&&a[2]!=a[3]||a[4]<=0||a[5]<=0||a[6]<a[5]||!flag(a[7])||a[14]!=RADIUS||a[15]!=HEIGHT||
                !center(a[11],a[12],a[13])||!within(a[31],0,2))return false;
        if(a[16]!=(a[11]-1)*16||a[17]!=a[12]*16||a[18]!=(a[13]-1)*16)return false;
        for(int i=22;i<28;i++)if(!within(a[i],0,0xffff_ffffL)||!Float.isFinite(Float.intBitsToFloat((int)a[i])))return false;
        float x=Float.intBitsToFloat((int)a[22]),y=Float.intBitsToFloat((int)a[23]),z=Float.intBitsToFloat((int)a[24]);
        float yaw=Float.intBitsToFloat((int)a[25]),pitch=Float.intBitsToFloat((int)a[26]);
        if(!feet(x,y,z)||yaw<0f||yaw>(float)(2*Math.PI)||pitch< -1.54f||pitch>1.54f)return false;
        for(int i=0;i<3;i++)if(a[19+i]!=Double.doubleToRawLongBits((double)a[16+i]+(double)Float.intBitsToFloat((int)a[22+i])))return false;
        if(a[7]==0){if(!zero(a,8,11)||!zero(a,28,31))return false;}
        else if(a[10]<=0||!center(a[28],a[29],a[30])||a[9]!=incoming((int)a[11],(int)a[12],(int)a[13],(int)a[28],(int)a[29],(int)a[30])||
                !within(a[8],0,a[9]))return false;
        long planned=SECTIONS+a[9],limitBytes=a[31]==2?18L*HOT+2L*WIRE:36L*HOT+3L*WIRE,limitSlots=a[31]==2?20:39,limitJobs=a[31]==2?1:2;
        // Single mutex/native job call: no outstanding encoded jobs observable between calls.
        if(a[38]!=limitBytes||a[39]!=limitSlots||a[40]!=limitJobs||a[32]!=planned*HOT||a[33]!=planned||a[34]!=0||
                !within(a[35],a[32],limitBytes)||!within(a[36],a[33],limitSlots)||!within(a[37],0,limitJobs))return false;
        if(a[41]!=SECTIONS||a[42]!=a[8]||a[43]!=SECTIONS*HOT||a[44]!=a[42]*HOT||
                !within(a[45],a[43]+a[44],Math.min(36L*HOT,limitBytes))||!within(a[46],planned,limitSlots)||
                !within(a[47],planned*HOT,limitBytes)||!within(a[48],1,METADATA_MAX)||!within(a[49],a[48],METADATA_MAX))return false;
        if(!zero(a,93,96)||!zero(a,109,112))return false;
        for(int i=83;i<=92;i++)if(a[i]<0)return false;
        // Revision increments exactly once for successful control / commit / current teleport; epoch once per commit.
        if(a[89]!=a[5]-1||a[83]>a[6]-1||a[89]>a[6]-1-a[83]||a[91]!=a[6]-1-a[83]-a[89]||
                a[84]>a[83]||a[85]>a[83]-a[84]||a[86]<a[87]||a[88]<a[8]||a[89]>a[87]||
                a[90]>a[87]-a[89]||a[87]-a[89]-a[90]!=a[7]||a[7]==1&&a[10]!=a[87])return false;
        if(a[2]==0)return zero(a,50,83)&&zero(a,96,109);
        if(!within(a[50],1,512)||!within(a[51],1,512)||a[52]!=a[31]||!within(a[53],0,2))return false;
        if(!flag(a[54])||!flag(a[55])||!flag(a[96])||!flag(a[100])||!flag(a[101])||!flag(a[108]))return false;
        long pixels=a[50]*a[51],attach=pixels*16,cacheLimit=a[31]==1?0:CACHE_GPU;
        for(int i=66;i<=82;i++)if(a[i]<0)return false;
        if(a[66]!=satAdd(a[67],a[68])||a[67]!=satAdd(a[70],a[71])||a[69]>a[66]||a[72]>a[66])return false;
        if(a[73]!=attach&&(a[53]!=2||a[73]!=0)||a[74]!=0&&a[74]!=SCRATCH||!within(a[75],a[53]==2?0:1,65536)||
                !within(a[76],0,CACHE_CPU)||!within(a[77],0,a[78])||!within(a[78],0,Math.max(cacheLimit,2L*SCRATCH))||
                !within(a[79],0,CACHE_CPU)||!within(a[80],0,cacheLimit)||!within(a[81],0,SCRATCH)||!within(a[82],0,2L*SCRATCH))return false;
        if(a[54]==0){if(!zero(a,55,66))return false;}
        else{
            if(a[56]<=0||a[56]!=a[67]||a[57]!=a[4]||!within(a[58],1,a[5])||!within(a[59],a[58],a[6])||
                    a[55]!=(a[58]==a[5]&&a[59]==a[6]?1:0)||!within(a[60],1,2)||a[31]==1&&a[60]==1||
                    a[61]!=SECTIONS||!within(a[62],0,SECTIONS)||!within(a[63],0,SECTIONS)||a[64]!=SECTIONS-a[63]||
                    a[60]==2&&a[63]!=0||!within(a[65],0,(long)SECTIONS*SCRATCH)||a[65]%24!=0)return false;
        }
        if(a[108]==1&&(a[54]!=1||a[55]!=1||a[53]!=0))return false;
        if(a[96]==0){if(!zero(a,97,108))return false;}
        else{
            if(a[97]<=0||a[98]!=pixels*8||a[99]!=pixels*16)return false;
            if(a[100]==0){if(!zero(a,101,108))return false;}
            else if(a[102]<=0||a[102]>a[67]||!within(a[103],1,a[5])||!within(a[104],a[103],a[6])||a[105]<=0||a[106]<=0||a[107]!=a[4]||
                    a[101]!=(a[108]==1&&a[102]==a[56]&&a[103]==a[58]&&a[104]==a[59]&&a[107]==a[57]?1:0))return false;
        }
        return true;
    }
    static Scene3DInfo checked(long[] input,long expectedLease){
        if(input==null||input.length!=LENGTH)return null;
        long[] copy=input.clone();
        return structural(copy,expectedLease)?new Scene3DInfo(copy):null;
    }
}
