// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.Arrays;
import java.util.Random;

/** Authored synthetic F256 structural and exact transaction comparison
 * fixtures. Common geometry base from pinned D224 test only. */
final class FiniteScene3DInfoTest {
    static int checks;
    static void yes(boolean b,String why){checks++;if(!b)throw new AssertionError(why+" @"+checks);}
    static final long[] FP={3333763748110129417L,-2884372983593872249L,2491887924980124820L,2836276088088820900L,1390644466392972710L,6251850848082818369L,4694890826888691072L,-149287456290967165L};
    static long[] finite(long[] old){
        long[] a=Arrays.copyOf(old,256);a[0]=3;a[132]=2;a[150]=7;a[151]=1;a[224]=1;
        a[225]=a[226]=a[227]=1;a[228]=8;a[229]=0;a[230]=8;a[231]=1;a[232]=7;
        System.arraycopy(FP,0,a,233,8);return a;
    }
    static FiniteScene3DInfo parse(long[] a){FiniteScene3DInfo s=FiniteScene3DInfo.checked(a,a[1]);yes(s!=null,"valid fixture");return s;}
    static long[] frame(long[] b){
        long[] a=b.clone();a[54]=a[55]=a[108]=a[118]=a[119]=a[152]=1;
        a[66]++;a[67]++;a[69]++;a[a[31]==1?71:70]++;a[56]=a[67];a[57]=a[4];a[58]=a[5];a[59]=a[6];
        a[127]++;a[128]++;a[129]++;a[130]++;a[120]=a[130];a[122]=a[56];a[123]=a[4];a[124]=a[5];a[125]=a[6];return a;
    }
    static long[] action(long[] b,int kind,long status){
        long[] a=b.clone();a[108]=a[119]=a[152]=0;
        Arrays.fill(a,154,182,0);Arrays.fill(a,241,253,0);
        a[153]++;a[154]=1;a[155]=a[153];a[156]=kind;a[157]=status;
        a[158]=b[6];a[159]=b[133];a[160]=b[135];a[161]=1;a[162]=7;
        a[163]=b[2];a[164]=b[56];a[165]=b[114];a[166]=b[120];
        a[241]=1;a[242]=b[229];a[243]=b[230];a[244]=b[227];a[252]=b[225];
        if(status==0){
            a[133]++;a[138]=1;
            if(kind==3){a[229]++;a[230]-=2;a[227]++;a[249]=1;a[250]=1;a[251]=2;}
            else{
                a[225]++;a[5]++;a[6]++;a[55]=0;
                a[137]=kind==2?b[137]+1:Math.max(0,b[137]-1);
                if(kind==2){a[229]--;a[227]++;}
                a[169]=1;a[170]=b[11]-1;a[171]=b[12];a[172]=b[13]-1;a[173]=1024;
                a[174]=kind==1?7:0;a[175]=kind==1?0:7;a[176]=a[225];a[177]=a[4];a[178]=1;a[179]=a[180]=2;a[181]=1;
            }
        }
        a[167]=a[6];a[168]=a[133];a[245]=a[229];a[246]=a[230];a[247]=a[227];a[248]=a[225];return a;
    }
    static long[] disk(long[] b,boolean reconcile,long status){
        long[] a=b.clone();a[108]=a[119]=a[152]=0;a[135]++;
        Arrays.fill(a,192,205,0);a[192]=1;a[193]=reconcile?2:1;a[194]=b[6];a[195]=b[133];a[196]=b[135];a[197]=status;a[198]=a[135];
        if(status==0){
            a[134]=a[136]=a[133];a[226]=a[225];a[138]=0;
            if(reconcile)System.arraycopy(b,146,a,142,4);
            else{
                a[142]^=16;a[200]=b[133]==b[134]?0:1;if(a[200]==0)a[142]=b[142];
                a[201]=416+16*a[137];a[202]=4*a[201]+184;a[203]=40*a[137];a[204]=147456;
            }
            a[139]=a[140]=a[141]=0;Arrays.fill(a,146,150,0);
        }else if(status==-19){a[139]=a[140]=1;a[141]=a[133];if(!reconcile)a[146]=193;}
        else if(status==1){a[139]=a[140]=a[141]=0;Arrays.fill(a,146,150,0);}
        a[199]=a[134];return a;
    }
    static void reject(long[] a,int field,long bad){
        long[] x=a.clone();x[field]=bad;
        yes(FiniteScene3DInfo.checked(x,a[1])==null,"strict reject field "+field);
    }
    public static void main(String[] args){
        long[] base=finite(EditableScene3DInfoTest.base(0)),before=finite(EditableScene3DInfoTest.swapped(0));
        long[] crafted=action(before,3,0),placeBefore=frame(crafted),placed=action(placeBefore,2,0),removeBefore=frame(placed),removed=action(removeBefore,1,0);
        long[] lack=action(before,2,-26),miss=action(before,1,1),saved=disk(crafted,false,0),blocked=disk(crafted,false,-19),resync=disk(blocked,true,0),old=disk(blocked,true,1);
        long[] retired=EditableScene3DInfoTest.retired(blocked);
        long[] discard=retired.clone();discard[182]=discard[183]=1;discard[184]=discard[6];discard[185]=discard[133];discard[186]=discard[135];
        discard[187]=discard[134];discard[188]=discard[139];discard[189]=discard[5];discard[190]=discard[4];
        for(long[] a:new long[][]{base,before,crafted,placeBefore,placed,removeBefore,removed,lack,miss,saved,blocked,resync,old,retired,discard}){
            FiniteScene3DInfo s=parse(a);yes(s.lease()==11&&s.material()==7&&s.selection()==1&&s.slots()==8&&s.recipe()==1,"fixed typed metadata");
            yes(s.live()>=s.deltaRevision()&&s.saved()>=s.savedDelta(),"pair distinct delta");
            long original=s.at(142);long[] copy=a.clone();FiniteScene3DInfo owned=parse(copy);copy[142]^=0xff;yes(owned.at(142)==original,"defensive copy");
            byte[] hash=owned.packFingerprint();hash[0]^=1;yes(hash[0]!=owned.packFingerprint()[0],"fingerprint copy");
            byte[] digest=owned.priorDigest();digest[0]^=1;yes(digest[0]!=owned.priorDigest()[0],"digest copy");
            yes(FiniteScene3DInfo.checked(a,12)==null&&FiniteScene3DInfo.checked(Arrays.copyOf(a,224),11)==null&&FiniteScene3DInfo.checked(Arrays.copyOf(a,257),11)==null,"wrong lease/schema/size");
            for(int i:new int[]{0,1,2,3,4,5,6,7,14,15,31,32,33,34,38,39,40,41,42,43,44,48,49,50,51,52,53,54,55,56,57,58,59,60,61,62,63,64,65,66,67,68,70,71,73,74,75,76,77,79,80,81,82,108,112,113,114,115,116,117,118,119,120,121,122,123,124,125,126,127,128,129,130,131,132,133,134,135,136,137,138,139,140,141,150,151,152,153,154,169,182,191,192,200,205,208,209,221,224,225,226,227,228,229,230,231,232,233,234,235,236,237,238,239,240,241,242,243,244,245,246,247,248,249,250,251,252,253,254,255})
                reject(a,i,Long.MIN_VALUE);
            reject(a,229,5);reject(a,230,9);reject(a,225,a[133]+1);reject(a,226,a[134]+1);reject(a,227,a[153]+2);
            reject(a,253,1);reject(a,254,1);reject(a,255,1);
        }
        yes(FiniteScene3DActionProof.attempt(parse(before),parse(crafted),3,0)&&FiniteScene3DActionProof.attempt(parse(placeBefore),parse(placed),2,0)&&FiniteScene3DActionProof.attempt(parse(removeBefore),parse(removed),1,0),"exact craft/place/remove");
        yes(FiniteScene3DActionProof.attempt(parse(before),parse(lack),2,-26)&&FiniteScene3DActionProof.attempt(parse(before),parse(miss),1,1),"exact failed accepted attempts consume");
        yes(FiniteScene3DActionProof.disk(parse(crafted),parse(saved),false,0)&&FiniteScene3DActionProof.disk(parse(crafted),parse(blocked),false,-19)&&FiniteScene3DActionProof.disk(parse(blocked),parse(resync),true,0)&&FiniteScene3DActionProof.disk(parse(blocked),parse(old),true,1),"exact distinct paired disk outcomes");
        yes(!FiniteScene3DActionProof.attempt(parse(before),parse(before),3,-5)&&!FiniteScene3DActionProof.attempt(parse(before),parse(crafted),2,0)&&!FiniteScene3DActionProof.attempt(parse(base),parse(crafted),3,0),"stale/no actual accepted frame/result");
        yes(!FiniteScene3DActionProof.disk(parse(before),parse(saved),false,0)&&!FiniteScene3DActionProof.disk(parse(crafted),parse(resync),true,0)&&!FiniteScene3DActionProof.disk(parse(blocked),parse(old),false,1),"different pair and operation cannot be a match");
        long[] alternative=before.clone();alternative[230]=6;
        yes(!FiniteScene3DActionProof.attempt(parse(alternative),parse(crafted),3,0),"coherent different before stock refusal");
        long[] coherent=before.clone();coherent[6]=2;coherent[83]=1;coherent[59]=2;coherent[125]=2;
        yes(!FiniteScene3DActionProof.attempt(parse(coherent),parse(crafted),3,0),"coherent different current scene receipt refuses");
        reject(crafted,249,0);reject(crafted,250,2);reject(crafted,251,1);reject(crafted,252,2);reject(crafted,242,1);reject(crafted,246,7);
        reject(crafted,245,0);reject(placed,176,placed[133]);reject(placed,175,6);reject(placed,249,1);reject(removed,247,removed[247]+1);
        reject(lack,249,1);reject(lack,245,1);reject(saved,201,108);reject(saved,202,1);reject(saved,225,2);
        long[] overweight=before.clone();overweight[229]=4;overweight[230]=1;yes(FiniteScene3DInfo.checked(overweight,11)==null,"weighted stock bound");
        Random random=new Random(117256L);
        for(int j=0;j<30000;j++){long[] x=(j%2==0?crafted:blocked).clone();x[random.nextInt(256)]=random.nextLong();x[253+random.nextInt(3)]=1;yes(FiniteScene3DInfo.checked(x,11)==null,"hostile reserved mutation");}
        yes(FiniteScene3DInfo.checked(null,11)==null,"null report");
        System.out.println("PASS "+checks+" synthetic F256 structure, immutable fields, strict fresh-attempt/paired disk comparison and hostile refusals");
    }
}
