package io.opencore.voxelpreview;

import java.util.Arrays;

/** Original fixed NWP2 sample schema3/F256, immutable typed CPU/native
 * report decoder. Common viewport/owner/renderer invariants derived from
 * pinned D224 decoder (SHA71282587…). Pair generation is NEVER SWD2
 * delta revision. Strict authored pack/stock/actual action history checks.
 * Report alone is NOT current EGL, fresh action, consent, authenticity
 * of another producer, or durable filesystem proof. */
final class FiniteScene3DInfo {
    static final int LENGTH=256, MAX_CENTER=1_874_999, MAX_SECTION=1_875_000, HOT=8192, WIRE=8252,
        SECTIONS=18, MAX_ENTRIES=16384, PAIR_BASE=416, MAX_SAVE=PAIR_BASE+16*MAX_ENTRIES, MAX_PROOF=1313691, SCRATCH=16384*24;
    // Exact immutable authored NMOD sample and registry fingerprints,
    // signed little-endian lanes as emitted by reviewed F256 native.
    private static final long[] IDENTITY={
        3333763748110129417L,-2884372983593872249L,2491887924980124820L,2836276088088820900L,
        1390644466392972710L,6251850848082818369L,4694890826888691072L,-149287456290967165L};
    private final long[] v;
    private FiniteScene3DInfo(long[] owned){v=owned;}
    long at(int i){return v[i];}
    long lease(){return v[1];} long generation(){return v[2];} long lastGeneration(){return v[3];}
    long owner(){return v[4];} long epoch(){return v[5];} long scene(){return v[6];}
    boolean pending(){return v[7]==1;} int staged(){return (int)v[8];} int total(){return (int)v[9];} long ticket(){return v[10];}
    int x(){return (int)v[11];} int y(){return (int)v[12];} int z(){return (int)v[13];} int profile(){return (int)v[31];} int seed(){return (int)v[205];}
    int width(){return (int)v[50];} int height(){return (int)v[51];} int fault(){return (int)v[53];}
    float local(int i){if(i<0||i>=6)throw new IllegalArgumentException("pose");return Float.intBitsToFloat((int)v[22+i]);}
    long front(){return v[56];} long completedDraws(){return v[67];}
    boolean frontEligible(){return v[108]==1;} boolean route(){return v[113]==1;} long routeId(){return v[114];}
    boolean swapCurrent(){return v[119]==1;} long swap(){return v[120];} long completedSwaps(){return v[130];}
    long live(){return v[133];} long saved(){return v[134];} long operation(){return v[135];}
    boolean dirty(){return v[138]==1;} int blocked(){return (int)v[139];}
    int material(){return (int)v[150];} long selection(){return v[151];}
    boolean editMetadataEligible(){return v[152]==1;} long attempts(){return v[153];}
    long deltaRevision(){return v[225];} long savedDelta(){return v[226];} long inventoryRevision(){return v[227];}
    int slots(){return (int)v[228];} int amber(){return (int)v[229];} int slate(){return (int)v[230];} int recipe(){return (int)v[231];}
    boolean historicalCraft(){return v[249]==1;}
    int historicalCraftOutput(){return (int)v[250];} int historicalCraftConsumed(){return (int)v[251];}
    byte[] packFingerprint(){return digest(233);} byte[] packRegistryFingerprint(){return digest(237);}
    long discardToken(){return v[183];} long closeRejection(){return v[210];} long recoveryToken(){return v[222];}
    byte[] priorDigest(){return digest(142);}
    byte[] candidateDigest(){return v[140]==1?digest(146):null;}
    private byte[] digest(int at){byte[] out=new byte[32];for(int i=0;i<32;i++)out[i]=(byte)(v[at+i/8]>>>(8*(i%8)));return out;}
    boolean exact(FiniteScene3DInfo b){return b!=null&&Arrays.equals(v,b.v);}
    boolean sameIdentity(FiniteScene3DInfo b){return b!=null&&lease()==b.lease()&&owner()==b.owner()&&seed()==b.seed()&&profile()==b.profile();}
    boolean samePose(FiniteScene3DInfo b){return b!=null&&eq(v,b.v,19,28);}
    boolean sameWindow(FiniteScene3DInfo b){return b!=null&&eq(v,b.v,11,19);}
    boolean samePending(FiniteScene3DInfo b){return b!=null&&eq(v,b.v,7,11)&&eq(v,b.v,28,31);}
    boolean sameGeneration(FiniteScene3DInfo b){return sameIdentity(b)&&eq(v,b.v,2,4)&&eq(v,b.v,50,53);}
    boolean sameDurable(FiniteScene3DInfo b){return b!=null&&eq(v,b.v,133,150)&&eq(v,b.v,224,241);}
    boolean sameSelection(FiniteScene3DInfo b){return b!=null&&eq(v,b.v,150,152);}
    boolean sameAttempts(FiniteScene3DInfo b){return b!=null&&eq(v,b.v,153,182)&&eq(v,b.v,241,256);}
    boolean sameDisk(FiniteScene3DInfo b){return b!=null&&eq(v,b.v,192,205);}
    boolean exactCpu(FiniteScene3DInfo b){return sameIdentity(b)&&eq(v,b.v,4,50)&&eq(v,b.v,83,93)&&sameDurable(b)&&sameSelection(b)&&sameAttempts(b)&&sameDisk(b);}
    boolean freshRenderer(){return zero(v,54,73)&&v[74]==0&&zero(v,76,83)&&zero(v,108,109)&&zero(v,113,132)&&v[152]==0;}
    boolean sameFront(FiniteScene3DInfo b){return b!=null&&v[54]==b.v[54]&&eq(v,b.v,56,66);}
    boolean sameSwap(FiniteScene3DInfo b){return b!=null&&v[118]==b.v[118]&&eq(v,b.v,120,127);}
    boolean sameRoute(FiniteScene3DInfo b){return b!=null&&eq(v,b.v,113,118);}
    boolean sameSwapCounters(FiniteScene3DInfo b){return b!=null&&eq(v,b.v,127,132);}
    boolean localFeet(float x,float y,float z){return v[22]==bits(x)&&v[23]==bits(y)&&v[24]==bits(z);}
    boolean initialPose(float x,float y,float z){return localFeet(x,y,z)&&v[25]==bits(0f)&&v[26]==bits(-0.24f)&&v[27]==bits(0f);}
    boolean rangeEquals(FiniteScene3DInfo b,int from,int to){return b!=null&&eq(v,b.v,from,to);}
    static long bits(float f){return Integer.toUnsignedLong(Float.floatToRawIntBits(f));}
    static boolean center(long x,long y,long z){return between(x,-MAX_CENTER,MAX_CENTER)&&between(y,-64,62)&&between(z,-MAX_CENTER,MAX_CENTER);}
    static boolean feet(float x,float y,float z){return Float.isFinite(x)&&Float.isFinite(y)&&Float.isFinite(z)&&x>=.29f&&z>=.29f&&x<=48f-.29f&&z<=48f-.29f&&y>=0f&&y<=32f-1.78f;}
    static boolean size(int w,int h){return between(w,1,512)&&between(h,1,512);}
    static boolean status(long s){return between(s,-28,1);}
    static long next(long n){return n>=0&&n<Long.MAX_VALUE?n+1:-1;}
    static int incoming(int x,int y,int z,int tx,int ty,int tz){return SECTIONS-Math.max(0,3-Math.abs(x-tx))*Math.max(0,2-Math.abs(y-ty))*Math.max(0,3-Math.abs(z-tz));}
    private static boolean between(long a,long lo,long hi){return a>=lo&&a<=hi;}
    private static boolean flag(long a){return a==0||a==1;}
    private static boolean zero(long[] a,int l,int h){for(int i=l;i<h;i++)if(a[i]!=0)return false;return true;}
    private static boolean eq(long[] a,long[] b,int l,int h){for(int i=l;i<h;i++)if(a[i]!=b[i])return false;return true;}
    private static long satAdd(long a,long b){return a>Long.MAX_VALUE-b?Long.MAX_VALUE:a+b;}
    private static boolean acceptedEditStatus(long v){
        // Actual accepted ray attempt reaches only shared CPU/controller/
        // delta/owner effects, not GL/lease/close/confirmation statuses.
        return v==0||v==1||v==-1||v==-3||v==-5||v==-6||v==-7||v==-8||v==-9||v==-10||v==-14||v==-18||v==-19||v==-20||v==-26||v==-27||v==-28;
    }
    private static boolean closeStoreStatus(long v){return v==-5||v==-19||v==-20||v==-21||v==-23||v==-24;}
    private static boolean allFlags(long[] a,int... fields){for(int i:fields)if(!flag(a[i]))return false;return true;}

    private static boolean cpu(long[] a,long expected){
        if(expected<=0||a[0]!=3||a[1]!=expected||a[2]<0||a[3]<0||a[2]!=0&&a[2]!=a[3]||
                a[4]<=0||a[5]<=0||a[6]<=0||!flag(a[7])||a[14]!=1||a[15]!=2||
                !center(a[11],a[12],a[13])||!between(a[31],0,2)||!between(a[205],Integer.MIN_VALUE,Integer.MAX_VALUE))return false;
        if(a[16]!=(a[11]-1)*16||a[17]!=a[12]*16||a[18]!=(a[13]-1)*16)return false;
        for(int i=22;i<28;i++)if(!between(a[i],0,0xffff_ffffL)||!Float.isFinite(Float.intBitsToFloat((int)a[i])))return false;
        float x=Float.intBitsToFloat((int)a[22]),y=Float.intBitsToFloat((int)a[23]),z=Float.intBitsToFloat((int)a[24]);
        float yaw=Float.intBitsToFloat((int)a[25]),pitch=Float.intBitsToFloat((int)a[26]);
        if(!feet(x,y,z)||yaw<0f||yaw>(float)(2*Math.PI)||pitch< -1.54f||pitch>1.54f)return false;
        for(int i=0;i<3;i++)if(a[19+i]!=Double.doubleToRawLongBits((double)a[16+i]+(double)Float.intBitsToFloat((int)a[22+i])))return false;
        if(a[7]==0){if(!zero(a,8,11)||!zero(a,28,31))return false;}
        else if(a[10]<=0||a[9]<=0||!center(a[28],a[29],a[30])||a[9]!=incoming((int)a[11],(int)a[12],(int)a[13],(int)a[28],(int)a[29],(int)a[30])||
                !between(a[8],0,a[9])||a[138]!=0||a[139]!=0)return false;
        long planned=SECTIONS+a[9],limitBytes=a[31]==2?18L*HOT+2L*WIRE:36L*HOT+3L*WIRE,limitSlots=a[31]==2?20:39,limitJobs=a[31]==2?1:2;
        if(a[38]!=limitBytes||a[39]!=limitSlots||a[40]!=limitJobs||a[32]!=planned*HOT||a[33]!=planned||a[34]!=0||
                !between(a[35],a[32],limitBytes)||!between(a[36],a[33],limitSlots)||!between(a[37],0,limitJobs))return false;
        if(a[41]!=SECTIONS||a[42]!=a[8]||a[43]!=SECTIONS*HOT||a[44]!=a[42]*HOT||
                !between(a[45],a[43]+a[44],Math.min(36L*HOT,limitBytes))||!between(a[46],planned,limitSlots)||
                !between(a[47],planned*HOT,limitBytes)||!between(a[48],1,1024*1024)||!between(a[49],a[48],1024*1024))return false;
        for(int i=83;i<=92;i++)if(a[i]<0)return false;
        // Unlike readonly 3D, owner epoch may also advance on edit and save
        // acknowledgements, so never compare historical epoch <= scene rev.
        long remaining=a[6]-1;
        if(a[83]>remaining)return false;remaining-=a[83];
        if(a[89]>remaining)return false;remaining-=a[89];
        if(a[91]>remaining)return false;long edits=remaining-a[91];
        if(edits>a[153]||edits>=a[225]||a[89]>a[5]-1||edits>a[5]-1-a[89])return false;
        long ack=a[5]-1-a[89]-edits;if(ack>edits)return false;
        return a[84]<=a[83]&&a[85]<=a[83]-a[84]&&a[86]>=a[87]&&a[88]>=a[8]&&a[89]<=a[87]&&
                a[90]<=a[87]-a[89]&&a[87]-a[89]-a[90]==a[7]&&(a[7]==0||a[10]==a[87]);
    }

    private static boolean rendering(long[] a){
        if(!zero(a,93,108)||!zero(a,109,112)||a[112]!=1||!allFlags(a,54,55,108,113,118,119))return false;
        if(a[2]==0)return zero(a,50,83)&&a[108]==0&&zero(a,113,132);
        if(!between(a[50],1,512)||!between(a[51],1,512)||a[52]!=a[31]||!between(a[53],0,2))return false;
        long pixels=a[50]*a[51],attach=pixels*16,cacheLimit=a[31]==1?0:2L*1024*1024;
        for(int i=66;i<=82;i++)if(a[i]<0)return false;
        if(a[66]!=satAdd(a[67],a[68])||a[67]!=satAdd(a[70],a[71])||a[69]>a[66]||a[72]>a[66])return false;
        if(a[73]!=attach&&(a[53]!=2||a[73]!=0)||a[74]!=0&&a[74]!=SCRATCH||!between(a[75],a[53]==2?0:1,65536)||
                !between(a[76],0,512*1024)||!between(a[77],0,a[78])||!between(a[78],0,Math.max(cacheLimit,2L*SCRATCH))||
                !between(a[79],0,512*1024)||!between(a[80],0,cacheLimit)||!between(a[81],0,SCRATCH)||!between(a[82],0,2L*SCRATCH))return false;
        if(a[54]==0){if(!zero(a,55,66))return false;}
        else if(a[56]<=0||a[56]!=a[67]||a[57]!=a[4]||!between(a[58],1,a[5])||!between(a[59],1,a[6])||
                a[55]!=(a[58]==a[5]&&a[59]==a[6]?1:0)||!between(a[60],1,2)||a[31]==1&&a[60]==1||
                a[61]!=SECTIONS||!between(a[62],0,SECTIONS)||!between(a[63],0,SECTIONS)||a[64]!=SECTIONS-a[63]||
                a[60]==2&&a[63]!=0||!between(a[65],0,(long)SECTIONS*SCRATCH)||a[65]%24!=0)return false;
        if(a[108]==1&&(a[54]!=1||a[55]!=1||a[53]!=0))return false;
        if(a[113]==0)return zero(a,114,132);
        if(a[114]<=0||a[115]!=a[50]||a[116]!=a[51]||!between(a[117],1,Integer.MAX_VALUE))return false;
        for(int i=127;i<132;i++)if(a[i]<0)return false;
        if(a[127]<a[128]||a[128]<a[129]||a[129]<a[130]||a[127]!=satAdd(a[130],a[131]))return false;
        if(a[118]==0)return zero(a,119,127);
        if(a[53]==2)return false;
        boolean current=a[108]==1&&a[122]==a[56]&&a[123]==a[4]&&a[124]==a[5]&&a[125]==a[6];
        return a[120]>0&&a[120]==a[130]&&a[121]>0&&between(a[122],1,a[67])&&a[123]==a[4]&&between(a[124],1,a[5])&&
                between(a[125],1,a[6])&&a[126]==pixels*8&&(a[119]==1)==current;
    }

    private static boolean durable(long[] a){
        if(a[132]!=2||a[208]!=1||!zero(a,206,208)||a[191]!=0||!allFlags(a,138,140,152,154,169,182,192,200,209,221)||
                a[133]<a[134]||a[134]<1||a[135]<1||a[136]!=a[134]||!between(a[137],0,MAX_ENTRIES)||
                a[138]==0&&a[133]!=a[134]||!between(a[139],0,3))return false;
        if(a[140]==0){if(a[141]!=0||!zero(a,146,150)||a[139]!=0)return false;}
        else if(a[139]==0||a[141]!=a[133])return false;
        if(a[150]!=7||a[151]!=1||a[153]<0||!stock(a))return false;
        if(a[152]==1&&(a[2]==0||a[7]!=0||a[139]!=0||a[108]!=1||a[119]!=1))return false;
        if(a[154]==0){if(!zero(a,155,182)||!zero(a,241,253))return false;}
        else{
            if(a[155]<=0||a[155]!=a[153]||!between(a[156],1,3)||!acceptedEditStatus(a[157])||
                    !between(a[158],1,a[6])||!between(a[159],1,a[133])||!between(a[160],1,a[135])||
                    a[161]!=1||a[162]!=7||!between(a[163],1,a[3])||a[164]<=0||a[165]<=0||a[166]<=0||
                    a[241]!=1||!stockCounts(a[242],a[243])||!stockCounts(a[245],a[246])||
                    a[244]<1||a[247]<1||a[248]!=a[225]||a[252]<1||a[252]>a[248]||a[159]<a[252]||
                    a[245]!=a[229]||a[246]!=a[230]||a[247]!=a[227]||a[168]!=a[133]||a[167]>a[6]||
                    !flag(a[249])||a[156]==3&&a[157]==1)return false;
            if(a[2]!=0&&a[163]==a[2]&&a[164]>a[67])return false;
            if(a[113]==1&&(a[165]>a[114]||a[165]==a[114]&&(a[163]!=a[2]||a[166]>a[130])))return false;
            if(a[157]==0){
                if(a[168]!=next(a[159]))return false;
                if(a[156]==3){
                    // named recipe consumes two plain slate, produces one
                    // amber, not an edit receipt or a new scene revision.
                    if(a[167]!=a[158]||a[248]!=a[252]||!zero(a,169,182)||a[249]!=1||a[250]!=1||a[251]!=2||
                            a[243]<2||a[246]!=a[243]-2||a[245]!=a[242]+1||a[247]!=next(a[244]))return false;
                }else{
                    if(a[169]!=1||a[167]!=next(a[158])||a[248]!=next(a[252])||!zero(a,249,252)||
                            !between(a[170],-MAX_SECTION,MAX_SECTION)||!between(a[171],-64,63)||!between(a[172],-MAX_SECTION,MAX_SECTION)||
                            !between(a[173],0,4095)||!between(a[174],0,7)||!between(a[175],0,7)||
                            a[176]!=a[248]||a[177]!=a[4]||a[178]<=0||a[179]<2||a[180]<a[179]||a[181]!=1)return false;
                    if(a[156]==1){
                        if(a[174]==0||a[175]!=0||a[245]!=a[242]||a[246]!=a[243]||a[247]!=a[244])return false;
                    }else if(a[174]!=0||a[175]!=7||a[242]<1||a[245]!=a[242]-1||a[246]!=a[243]||a[247]!=next(a[244]))return false;
                }
            }else if(a[167]!=a[158]||a[168]!=a[159]||a[248]!=a[252]||!zero(a,169,182)||!zero(a,249,252)||
                        a[245]!=a[242]||a[246]!=a[243]||a[247]!=a[244])return false;
        }
        if(a[182]==0){if(!zero(a,183,191))return false;}
        else if(a[2]!=0||a[7]!=0||a[138]==0&&a[139]==0||a[183]<=0||a[184]!=a[6]||a[185]!=a[133]||a[186]!=a[135]||
                a[187]!=a[134]||a[188]!=a[139]||a[189]!=a[5]||a[190]!=a[4])return false;
        if(a[192]==0){if(!zero(a,193,205)||a[135]!=1)return false;}
        else{
            if(!between(a[193],1,2)||!between(a[194],1,a[6])||!between(a[195],1,a[133])||a[196]<=0||
                    (a[197]!=0&&a[197]!=1&&a[197]!=-19)||a[198]!=next(a[196])||a[198]!=a[135]||!between(a[199],1,a[195])||a[199]!=a[134]||
                    a[193]==1&&a[197]==1)return false;
            if(a[193]==1&&a[197]==0){
                if(a[199]!=a[195]||!between(a[201],PAIR_BASE,MAX_SAVE)||(a[201]-PAIR_BASE)%16!=0||
                        !between(a[202],4*a[201]+184,MAX_PROOF)||!between(a[203],a[201]-PAIR_BASE,32L*MAX_ENTRIES)||a[203]%4!=0||
                        a[133]==a[199]&&a[201]!=PAIR_BASE+16*a[137]||
                        !between(a[204],SECTIONS*HOT,a[35]))return false;
            }else if(!zero(a,200,205))return false;
            if(a[193]==2&&a[197]==0&&a[199]!=a[195])return false;
        }
        if(a[209]==0){if(!zero(a,210,221))return false;}
        else if(a[2]!=0||a[7]!=0||a[138]!=0||a[139]!=0||a[210]<=0||!closeStoreStatus(a[211])||
                a[212]!=a[6]||a[213]!=a[133]||a[214]!=a[135]||a[215]!=a[5]||a[216]!=a[4])return false;
        else for(int i=0;i<4;i++)if(a[217+i]!=a[142+i])return false;
        if(a[221]==0)return zero(a,222,224);
        return a[209]==1&&a[182]==0&&a[222]>0&&a[223]==a[210];
    }
    private static boolean stockCounts(long amber,long slate){
        return between(amber,0,4)&&between(slate,0,8)&&2*amber+slate<=8;
    }
    private static boolean stock(long[] a){
        if(a[224]!=1||a[225]<1||a[226]<1||a[225]<a[226]||a[133]<a[225]||a[134]<a[226]||
                a[133]-a[225]<a[134]-a[226]||a[227]<1||a[227]-1>a[153]||a[228]!=8||
                !stockCounts(a[229],a[230])||a[231]!=1||a[232]!=7||!zero(a,253,256))return false;
        for(int i=0;i<IDENTITY.length;i++)if(a[233+i]!=IDENTITY[i])return false;
        return true;
    }
    static FiniteScene3DInfo checked(long[] raw,long expected){
        if(raw==null||raw.length!=LENGTH)return null;
        long[] a=raw.clone();
        return durable(a)&&cpu(a,expected)&&rendering(a)?new FiniteScene3DInfo(a):null;
    }
}
