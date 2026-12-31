package io.opencore.voxelpreview;
import java.util.Arrays;
import java.util.Random;
import static io.opencore.voxelpreview.EditableScene3DInfo.*;

final class EditableScene3DInfoTest {
    static int checks;
    static void check(boolean ok){checks++;if(!ok)throw new AssertionError("D224 "+checks);}
    static long[] base(int profile){
        long[] a=new long[LENGTH];a[0]=2;a[1]=11;a[4]=41;a[5]=a[6]=1;
        a[11]=-101;a[12]=-2;a[13]=99;a[14]=1;a[15]=2;a[16]=-1632;a[17]=-32;a[18]=1568;
        a[22]=bits(8.2f);a[23]=bits(16.001f);a[24]=bits(12.2f);a[26]=bits(-.24f);
        for(int i=0;i<3;i++)a[19+i]=Double.doubleToRawLongBits((double)a[16+i]+Float.intBitsToFloat((int)a[22+i]));
        a[31]=profile;a[32]=a[35]=a[43]=a[45]=a[47]=18L*HOT;a[33]=a[36]=a[41]=a[46]=18;
        a[38]=profile==2?18L*HOT+2L*WIRE:36L*HOT+3L*WIRE;a[39]=profile==2?20:39;a[40]=profile==2?1:2;
        a[48]=a[49]=1440;a[112]=a[132]=a[208]=1;a[133]=a[134]=a[135]=a[136]=1;a[142]=0x8f00abccdd887766L;a[143]=-33;a[144]=913;a[145]=Long.MIN_VALUE;
        a[150]=a[151]=1;a[205]=-193721;return a;
    }
    static long[] renderer(int profile){long[] a=base(profile);a[2]=a[3]=1;a[50]=160;a[51]=120;a[52]=profile;a[73]=307200;a[75]=8104;return a;}
    static long[] acquired(int profile){
        long[] a=renderer(profile);a[113]=1;a[114]=1;a[115]=160;a[116]=120;a[117]=17;return a;
    }
    static long[] drawn(int profile){
        long[] a=acquired(profile);a[54]=a[55]=a[56]=a[58]=a[59]=1;a[57]=41;a[60]=profile==1?2:1;
        a[61]=a[62]=a[64]=18;a[65]=432;a[66]=a[67]=a[69]=1;a[profile==1?71:70]=1;a[74]=SCRATCH;a[108]=1;return a;
    }
    static long[] swapped(int profile){
        long[] a=drawn(profile);a[118]=a[119]=a[120]=a[121]=a[122]=a[124]=a[125]=1;a[123]=41;a[126]=153600;
        a[127]=a[128]=a[129]=a[130]=1;a[152]=1;return a;
    }
    static long[] edited(int profile){
        long[] a=swapped(profile);a[5]=a[6]=a[133]=2;a[137]=a[138]=1;a[55]=a[108]=a[119]=a[152]=0;
        a[153]=a[154]=a[155]=a[156]=a[158]=a[159]=a[160]=a[161]=a[162]=a[163]=a[164]=a[165]=a[166]=a[169]=a[181]=1;
        a[167]=a[168]=a[176]=a[179]=a[180]=2;a[170]=-102;a[171]=-1;a[172]=98;a[173]=1024;a[174]=1;a[177]=41;a[178]=1;
        return a;
    }
    static long[] saved(int profile){
        long[] a=edited(profile);a[5]=3;a[134]=a[135]=a[136]=2;a[138]=0;a[142]=7;a[143]=-8;
        a[192]=a[193]=a[196]=a[200]=1;a[194]=a[195]=a[198]=a[199]=2;a[201]=124;a[202]=356;a[203]=16;a[204]=147456;
        return a;
    }
    static long[] blocked(int profile){
        long[] a=edited(profile);a[135]=2;a[139]=a[140]=1;a[141]=2;a[146]=9;a[147]=18;
        a[192]=a[193]=a[196]=a[199]=1;a[194]=a[195]=a[198]=2;a[197]=-19;return a;
    }
    static long[] retired(long[] a){
        a=a.clone();a[2]=0;Arrays.fill(a,50,83,0);a[108]=0;Arrays.fill(a,113,132,0);a[152]=0;return a;
    }
    static long[] discard(){
        long[] a=retired(blocked(0));a[182]=a[183]=1;a[184]=a[185]=a[186]=2;a[187]=a[188]=1;a[189]=2;a[190]=41;return a;
    }
    static long[] recovery(){
        long[] a=retired(saved(0));a[209]=a[210]=1;a[211]=-21;a[212]=a[213]=a[214]=2;a[215]=3;a[216]=41;
        System.arraycopy(a,142,a,217,4);a[221]=1;a[222]=2;a[223]=1;return a;
    }
    static void reject(long[] a,int i,long value){long[] b=a.clone();b[i]=value;if(checked(b,11)!=null)throw new AssertionError("mutation "+i+" valid? "+value);check(true);}
    public static void main(String[] args){
        for(int p=0;p<3;p++)for(long[] a:new long[][]{base(p),renderer(p),acquired(p),drawn(p),swapped(p),edited(p),saved(p),blocked(p),retired(saved(p)),retired(blocked(p))}){
            EditableScene3DInfo x=checked(a,11);check(x!=null);check(x.seed()==-193721&&x.profile()==p&&x.lease()==11);
            check(x.priorDigest().length==32&&x.priorDigest()[0]==(byte)a[142]);long old=x.at(142);a[142]^=3;check(x.at(142)==old);
            byte[] digest=x.priorDigest();digest[0]^=5;check(x.priorDigest()[0]==(byte)old);
            check(checked(a,12)==null&&checked(a,0)==null&&checked(Arrays.copyOf(a,LENGTH-1),11)==null&&checked(Arrays.copyOf(a,LENGTH+1),11)==null);
        }
        check(checked(discard(),11)!=null&&checked(recovery(),11)!=null);
        long[] a=swapped(0);
        for(int i:new int[]{0,1,4,5,6,14,15,31,32,33,34,38,39,40,41,42,43,44,48,49,50,51,52,53,54,55,56,57,58,59,60,61,62,63,64,65,66,67,68,70,71,73,74,75,76,77,79,80,81,82,108,112,113,114,115,116,117,118,119,120,121,122,123,124,125,126,127,128,129,130,131,132,133,134,135,136,137,138,139,140,141,150,151,152,153,154,169,182,191,192,200,205,208,209,221})reject(a,i,Long.MIN_VALUE);
        for(int i=93;i<108;i++)reject(a,i,1);for(int i=109;i<112;i++)reject(a,i,1);for(int i=206;i<208;i++)reject(a,i,1);
        for(int i=19;i<22;i++)reject(a,i,0x7ff8000000000000L);for(int i=22;i<28;i++)reject(a,i,bits(Float.NaN));
        reject(a,16,-1);reject(a,11,MAX_CENTER+1);reject(a,12,63);reject(a,205,1L<<32);reject(a,127,Long.MAX_VALUE);
        long[] b=edited(0);
        for(int i:new int[]{155,156,157,158,159,160,161,162,163,167,168,169,170,171,172,173,174,175,176,177,181})reject(b,i,Long.MAX_VALUE);
        for(int i:new int[]{164,165,166,178,179,180})reject(b,i,-1);
        reject(b,164,2);reject(b,165,2);reject(b,166,2);reject(b,157,-25);reject(b,167,1);reject(b,168,1);reject(b,175,1);reject(b,174,0);reject(b,176,1);reject(b,177,40);
        reject(edited(0),5,1);reject(edited(0),152,1);reject(blocked(0),141,1);reject(blocked(0),139,0);reject(blocked(0),140,0);
        reject(saved(0),197,-21);reject(saved(0),203,8);reject(saved(0),203,32L*MAX_ENTRIES+4);reject(saved(0),201,MAX_SAVE+1);reject(saved(0),201,117);reject(saved(0),198,3);reject(saved(0),135,3);
        reject(discard(),184,1);reject(discard(),190,43);reject(recovery(),223,4);reject(recovery(),217,99);reject(recovery(),138,1);reject(recovery(),209,0);
        Random random=new Random(20270102L);
        for(int k=0;k<30000;k++){
            long[] x=(k%2==0?swapped(k%3):recovery());int idx=random.nextInt(LENGTH);
            // Digest chunks are arbitrary raw bit patterns and signed seed
            // accepts any i32; mutate fixed reserved field too for known-invalid.
            x[idx]=random.nextLong();x[191]=1;check(checked(x,11)==null);
        }
        System.out.println("PASS "+checks+" pure immutable D224 structural/hostile assertions; synthetic only");
    }
}
