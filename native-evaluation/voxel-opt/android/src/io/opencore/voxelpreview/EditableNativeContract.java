package io.opencore.voxelpreview;

import java.util.Arrays;

/** Exact reviewed original editable JNI ABI; not a Minecraft/imported world. */
final class EditableNativeContract {
    static final int MAX_CENTER=1_874_999,MAX_ENTRIES=16384,MAX_WIRE=196716,KEEP_POSE=0,TELEPORT=1,REMOVE=1,PLACE=2;
    static final int OK=0,BAD_INPUT=-1,STALE_SESSION=-2,BUSY=-3,STALE_CONTEXT=-4,MOVE_REFUSED=-5,GL_FAILURE=-6,INTERNAL=-7,NO_CHANGE=-8,DIRTY=-9,BLOCKED=-10,STALE=-11,EMPTY=-12,RECOVERY=-13,UNAVAILABLE=-14,INCOMPATIBLE=-15,CORRUPT=-16,CONFIRM=-17,BUDGET=-18,EDIT_REFUSED=-19,EXISTS=-20,RECOVERY_RESOLVED=-21,SKIP=1;
    static final long MAX_GPU=147456L*24,MAX_CACHED_GPU=2L*1024*1024;
    interface Api {
        long open(boolean create,int x,int z);
        int create(long s,long g);
        int frame(long s,long g,float dt,float x,float z,float yaw,float pitch,boolean jump,int w,int h);
        int select(long s,long g,int m);
        int edit(long s,long g,long rev,long op,long window,int action);
        int move(long s,long g,long rev,long op,long window,int x,int z,int mode);
        int save(long s,long g,long rev,long op,byte[] digest);
        int reconcile(long s,long g,long rev,long op);
        int discard(long s,long g,long rev,long op,boolean confirm,int x,int z);
        int release(long s,long g);
        int contextLost(long s,long g);
        int close(long s,long rev,long op);
        long prepareAbandon(long s,long rev,long op);
        int abandon(long s,long token,boolean confirm);
        long[] info(long s);
    }
    static boolean center(int x,int z){return x>=-MAX_CENTER&&x<=MAX_CENTER&&z>=-MAX_CENTER&&z<=MAX_CENTER;}
    static boolean size(int w,int h){return w>0&&h>0&&w<=8192&&h<=8192;}
    static boolean controls(float dt,float x,float z,float yaw,float pitch){return Float.isFinite(dt)&&dt>=0&&dt<=.1f&&Float.isFinite(x)&&Math.abs(x)<=1&&Float.isFinite(z)&&Math.abs(z)<=1&&Float.isFinite(yaw)&&Math.abs(yaw)<=(float)Math.PI&&Float.isFinite(pitch)&&Math.abs(pitch)<=(float)Math.PI;}
    static String status(int s){switch(s){
        case OK:return "已确认";case BAD_INPUT:return "参数无效";case STALE_SESSION:return "会话失效";case BUSY:return "世界已被占用";
        case STALE_CONTEXT:return "渲染上下文未确认";case MOVE_REFUSED:return "站位/窗口不安全，请明确选择其他中心";case GL_FAILURE:return "原生绘制/清理未确认";
        case NO_CHANGE:return "未改变（射线未命中或同一窗口）";case DIRTY:return "有未保存修改，先保存或明确放弃并重开";
        case BLOCKED:return "保存状态未确认，请手动核对磁盘";case STALE:return "版本/操作已变化，请重新核对";
        case EMPTY:return "尚未创建，请明确新建";case RECOVERY:return "存档需要恢复检查，不会自动回退或覆盖";
        case UNAVAILABLE:return "本地存储不可用";case INCOMPATIBLE:return "存档不兼容";case CORRUPT:return "存档校验失败";
        case CONFIRM:return "必须明确确认";case BUDGET:return "已达有界容量，本次未确认修改";case EDIT_REFUSED:return "该方块操作未通过验证";
        case EXISTS:return "世界已存在，需明确打开";case RECOVERY_RESOLVED:return "可核对原/候选主档，必须先核对";
        default:return "原生操作未确认";
    }}
    static final class Info {
        final long session,gen,lastGen,op,live,saved,verified,pending,window,frames;
        final int entries,blocked,x,z,selected;final boolean dirty,draw,receipt;
        final long knownFaces,deferred,unsupported,draws,rebuilt,hits,upload,cached,transientGpu,scratch,cacheMeta,cacheEntries,resident,peakReserved,ownerMeta,peakRetained,preflight,deltaBacking;
        final double px,py,pz;final float yaw,pitch,vertical;final int editX,editZ,cell,before,after;final long editRev;
        private final byte[] priorDigest,pendingDigest;
        private Info(long[]v){
            session=v[1];gen=v[2];lastGen=v[3];op=v[4];live=v[5];saved=v[6];verified=v[7];entries=(int)v[8];blocked=(int)v[9];pending=v[10];
            priorDigest=digest(v,11);pendingDigest=digest(v,15);
            x=(int)v[19];z=(int)v[20];window=v[23];selected=(int)v[24];dirty=v[25]==1;frames=v[26];draw=v[27]==1;
            knownFaces=v[28];deferred=v[29];unsupported=v[30];draws=v[31];rebuilt=v[32];hits=v[33];upload=v[34];cached=v[35];transientGpu=v[36];scratch=v[37];cacheMeta=v[38];cacheEntries=v[39];
            resident=v[42];peakReserved=v[43];ownerMeta=v[44];peakRetained=v[45];preflight=v[46];deltaBacking=v[47];
            px=Double.longBitsToDouble(v[48]);py=Double.longBitsToDouble(v[49]);pz=Double.longBitsToDouble(v[50]);yaw=Float.intBitsToFloat((int)v[51]);pitch=Float.intBitsToFloat((int)v[52]);vertical=Float.intBitsToFloat((int)v[53]);
            receipt=v[54]==1;editX=(int)v[55];editZ=(int)v[56];cell=(int)v[57];before=(int)v[58];after=(int)v[59];editRev=v[60];
        }
        byte[] oldDigest(){return priorDigest.clone();}
        boolean samePrior(Info i){return i!=null&&saved==i.saved&&verified==i.verified&&Arrays.equals(priorDigest,i.priorDigest);}
        boolean candidateBecamePrimary(Info i){return i!=null&&i.pending>0&&saved==i.pending&&verified==i.pending&&Arrays.equals(priorDigest,i.pendingDigest);}
        boolean samePending(Info i){return i!=null&&pending==i.pending&&blocked==i.blocked&&Arrays.equals(pendingDigest,i.pendingDigest);}
        boolean sameWindow(Info i){return i!=null&&session==i.session&&window==i.window&&x==i.x&&z==i.z;}
        boolean sameLogical(Info i){return sameWindow(i)&&op==i.op&&live==i.live&&samePrior(i)&&samePending(i)&&entries==i.entries&&selected==i.selected;}
        boolean samePose(Info i){return i!=null&&Double.doubleToRawLongBits(px)==Double.doubleToRawLongBits(i.px)&&Double.doubleToRawLongBits(py)==Double.doubleToRawLongBits(i.py)&&Double.doubleToRawLongBits(pz)==Double.doubleToRawLongBits(i.pz)&&sameAngles(i)&&Float.floatToRawIntBits(vertical)==Float.floatToRawIntBits(i.vertical);}
        boolean sameAngles(Info i){return i!=null&&Float.floatToRawIntBits(yaw)==Float.floatToRawIntBits(i.yaw)&&Float.floatToRawIntBits(pitch)==Float.floatToRawIntBits(i.pitch);}
        boolean spawn(int a,int b){return Double.doubleToRawLongBits(px)==Double.doubleToRawLongBits(a*16.0+8.5)&&Double.doubleToRawLongBits(py)==Double.doubleToRawLongBits((double)1.01f)&&Double.doubleToRawLongBits(pz)==Double.doubleToRawLongBits(b*16.0+8.5);}
        boolean initialAngles(){return Float.floatToRawIntBits(yaw)==0&&Float.floatToRawIntBits(pitch)==Float.floatToRawIntBits(-.24f)&&Float.floatToRawIntBits(vertical)==0;}
    }
    private static byte[] digest(long[]v,int offset){byte[] d=new byte[32];for(int i=0;i<4;i++)for(int j=0;j<8;j++)d[8*i+j]=(byte)(v[offset+i]>>>(8*j));return d;}
    private static boolean zero(long[]v,int a,int b){for(int i=a;i<b;i++)if(v[i]!=0)return false;return true;}
    private static boolean range(long v,long lo,long hi){return v>=lo&&v<=hi;}
    static Info checked(long[] raw,long expected){
        if(raw==null||raw.length!=64||expected<=0)return null;long[]v=raw.clone();
        if(v[0]!=1||v[1]!=expected||v[2]<0||v[3]<v[2]||(v[2]>0&&v[2]!=v[3])||v[4]<=0||v[5]<v[6]||v[6]<1||v[7]!=v[6]||!range(v[8],0,MAX_ENTRIES)||!range(v[9],0,3)||v[10]<0||
            (v[10]==0&&!zero(v,15,19))||(v[10]!=0&&(v[10]!=v[5]||v[9]==0))||!range(v[19],-MAX_CENTER,MAX_CENTER)||!range(v[20],-MAX_CENTER,MAX_CENTER)||v[21]!=1||v[22]!=0||v[23]<1||!range(v[24],1,7)||v[25]!=(v[5]==v[6]?0:1)||v[26]<0||!range(v[27],0,1)||
            v[40]!=9||v[41]!=0||v[42]!=73728||!range(v[43],73728,155708)||!range(v[44],0,1048576)||!range(v[45],73728,147456)||!range(v[46],0,155708)||!range(v[47],v[8]*12,1048576))return null;
        if(v[27]==0){if(!zero(v,28,40))return null;}
        else{
            long cells=9L*4096L;
            if(v[2]==0||v[26]==0||!range(v[28],0,cells*6)||!range(v[29],0,cells*6)||!range(v[30],0,cells)||v[28]+v[29]>(cells-v[30])*6||
               !range(v[31],0,9)||v[31]>v[28]||(v[28]==0?v[31]!=0||v[34]!=0:v[31]==0)||!range(v[32],0,9)||!range(v[33],0,9)||v[32]+v[33]!=9||
               !range(v[34],0,MAX_GPU*v[32])||v[34]>v[28]*144||(v[33]==0&&v[34]!=v[28]*144)||!range(v[35],0,MAX_CACHED_GPU)||v[35]>v[28]*144||
               !range(v[36],0,MAX_GPU)||!range(v[37],0,MAX_GPU)||!range(v[38],0,1048576)||!range(v[39],0,9)||v[34]%144!=0||v[35]%144!=0||v[36]%144!=0||v[37]%24!=0)return null;
        }
        double x=Double.longBitsToDouble(v[48]),y=Double.longBitsToDouble(v[49]),z=Double.longBitsToDouble(v[50]);
        if(!Double.isFinite(x)||!Double.isFinite(y)||!Double.isFinite(z)||x<v[19]*16.0-16||x>=v[19]*16.0+32||z<v[20]*16.0-16||z>=v[20]*16.0+32||y<0||y>=16)return null;
        for(int i=51;i<54;i++)if(!range(v[i],0,0xffffffffL)||!Float.isFinite(Float.intBitsToFloat((int)v[i])))return null;
        if(Math.abs(Float.intBitsToFloat((int)v[51]))>2*Math.PI+1e-5||Math.abs(Float.intBitsToFloat((int)v[52]))>1.55f)return null;
        if(v[54]==0){if(!zero(v,55,61))return null;}
        else if(v[54]!=1||!range(v[55],v[19]-1,v[19]+1)||!range(v[56],v[20]-1,v[20]+1)||!range(v[57],0,4095)||!range(v[58],0,7)||!range(v[59],0,7)||v[58]==v[59]||v[60]!=v[5])return null;
        if(!zero(v,61,64))return null;
        return new Info(v);
    }
}
