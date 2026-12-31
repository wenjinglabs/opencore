package io.opencore.voxelpreview;

/** Dedicated readonly signed-preview native ABI. No VXL/VXS/NWP or imported-state route. */
final class StreamingNativeContract {
    static final int SEED=2027,INITIAL_X=-1,INITIAL_Z=-1,RADIUS=1,LAYER=0,SECTIONS=9,MAX_CENTER=1_874_999;
    static final int OK=0,BAD_INPUT=-1,STALE_SESSION=-2,BUSY=-3,STALE_CONTEXT=-4,MOVE_REFUSED=-5,GL_FAILURE=-6,INTERNAL=-7,NO_CHANGE=-8;
    static final int KEEP_POSE=0,TELEPORT=1,SKIPPED=1;
    static final long MAX_OWNER_PAYLOAD=18L*8192+8252,MAX_ENCODED_INPUT=9L*8252,MAX_SECTION_GPU=12288L*24,MAX_CACHED_GPU=2L*1024*1024;
    private StreamingNativeContract(){}
    interface Api {
        long open(int seed,int centerX,int centerZ);
        int rendererCreate(long session,long generation);
        int frame(long session,long generation,float dt,float strafe,float forward,float yaw,float pitch,int width,int height);
        int move(long session,long generation,int centerX,int centerZ,int mode);
        long[] info(long session);
        int release(long session,long generation);
        int abandon(long session,long generation);
        int close(long session);
    }
    static boolean center(int x,int z){return x>=-MAX_CENTER&&x<=MAX_CENTER&&z>=-MAX_CENTER&&z<=MAX_CENTER;}
    static boolean size(int w,int h){return w>0&&h>0&&w<=8192&&h<=8192;}
    static boolean controls(float dt,float strafe,float forward,float yaw,float pitch){return Float.isFinite(dt)&&dt>=0&&dt<=0.1f&&Float.isFinite(strafe)&&Math.abs(strafe)<=1&&Float.isFinite(forward)&&Math.abs(forward)<=1&&Float.isFinite(yaw)&&Math.abs(yaw)<=(float)Math.PI&&Float.isFinite(pitch)&&Math.abs(pitch)<=(float)Math.PI;}
    static boolean mode(int m){return m==KEEP_POSE||m==TELEPORT;}
    static String status(int code){switch(code){
        case OK:return "已确认";case BAD_INPUT:return "参数或尺寸无效";case STALE_SESSION:return "漫游会话已失效";case BUSY:return "另一个漫游会话仍在使用";
        case STALE_CONTEXT:return "原生渲染上下文已失效";case MOVE_REFUSED:return "窗口/站位未通过验证，原窗口保持";case GL_FAILURE:return "原生 GLES 绘制失败";
        case NO_CHANGE:return "当前窗口未改变";default:return "原生操作未确认";
    }}
    static final class Info {
        final long session,generation,revision,residentBytes,peakOwnerBytes,peakEncodedBytes,frames,knownFaces,deferredFaces,unsupportedCells;
        final long draws,rebuilt,hits,uploadBytes,cachedBytes,transientBytes,scratchBytes,cacheMetaBytes,cacheEntries,ownerMetaBytes,peakRetainedBytes,preflightBytes;
        final int x,z,sections;final boolean frameValid;final double positionX,positionY,positionZ;final float yaw,pitch;
        private Info(long[] v,double px,double py,double pz,float yaw,float pitch){
            session=v[1];generation=v[2];revision=v[3];x=(int)v[6];z=(int)v[7];sections=(int)v[8];residentBytes=v[10];peakOwnerBytes=v[11];peakEncodedBytes=v[12];
            frameValid=v[13]==1;frames=v[14];knownFaces=v[15];deferredFaces=v[16];unsupportedCells=v[17];draws=v[18];rebuilt=v[19];hits=v[20];uploadBytes=v[21];cachedBytes=v[22];transientBytes=v[23];scratchBytes=v[24];cacheMetaBytes=v[25];cacheEntries=v[26];
            positionX=px;positionY=py;positionZ=pz;this.yaw=yaw;this.pitch=pitch;ownerMetaBytes=v[32];peakRetainedBytes=v[33];preflightBytes=v[34];
        }
        boolean sameWindow(Info other){return other!=null&&session==other.session&&revision==other.revision&&x==other.x&&z==other.z&&sections==other.sections;}
        boolean nextWindow(Info old,int targetX,int targetZ){return old!=null&&session==old.session&&old.revision!=Long.MAX_VALUE&&revision==old.revision+1&&x==targetX&&z==targetZ;}
    }
    static Info checked(long[] input,long expectedSession){
        if(input==null||input.length!=35||expectedSession<=0)return null;long[] v=input.clone();
        if(v[0]!=1||v[1]!=expectedSession||v[2]<0||v[3]<1||v[4]!=RADIUS||v[5]!=LAYER||v[6]<-MAX_CENTER||v[6]>MAX_CENTER||v[7]<-MAX_CENTER||v[7]>MAX_CENTER||v[8]!=SECTIONS||v[9]!=0||v[10]!=SECTIONS*8192L||
            v[11]<v[10]||v[11]>MAX_OWNER_PAYLOAD||v[12]<0||v[12]>MAX_ENCODED_INPUT||(v[13]!=0&&v[13]!=1)||v[14]<0||v[32]<0||v[32]>1024*1024||v[33]<v[10]||v[33]>18L*8192||v[34]<0||v[34]>MAX_OWNER_PAYLOAD)return null;
        if(v[13]==0){for(int i=15;i<=26;i++)if(v[i]!=0)return null;}
        else{
            final long cells=SECTIONS*4096L;
            if(v[2]==0||v[14]==0||v[15]<0||v[15]>cells*6||v[16]<0||v[16]>cells*6||v[17]<0||v[17]>cells||v[15]+v[16]>(cells-v[17])*6||
                v[18]<0||v[18]>SECTIONS||v[18]>v[15]||(v[15]==0?v[18]!=0||v[21]!=0:v[18]==0)||v[19]<0||v[19]>SECTIONS||v[20]<0||v[20]>SECTIONS||v[19]+v[20]!=SECTIONS||
                v[21]<0||v[21]>MAX_SECTION_GPU*v[19]||v[21]>v[15]*144||(v[20]==0&&v[21]!=v[15]*144)||v[22]<0||v[22]>MAX_CACHED_GPU||v[22]>v[15]*144||
                v[23]<0||v[23]>MAX_SECTION_GPU||v[24]<0||v[24]>MAX_SECTION_GPU||v[25]<0||v[25]>1024*1024||v[26]<0||v[26]>SECTIONS||
                v[21]%144!=0||v[22]%144!=0||v[23]%144!=0||v[24]%24!=0)return null;
        }
        double x=Double.longBitsToDouble(v[27]),y=Double.longBitsToDouble(v[28]),z=Double.longBitsToDouble(v[29]);
        if(!Double.isFinite(x)||!Double.isFinite(y)||!Double.isFinite(z)||x<v[6]*16.0-16||x>=v[6]*16.0+32||z<v[7]*16.0-16||z>=v[7]*16.0+32||y<0||y>=16||v[30]<0||v[30]>0xffffffffL||v[31]<0||v[31]>0xffffffffL)return null;
        float yaw=Float.intBitsToFloat((int)v[30]),pitch=Float.intBitsToFloat((int)v[31]);
        if(!Float.isFinite(yaw)||!Float.isFinite(pitch)||Math.abs(yaw)>2*Math.PI+1e-5||Math.abs(pitch)>1.55f)return null;
        return new Info(v,x,y,z,yaw,pitch);
    }
}
