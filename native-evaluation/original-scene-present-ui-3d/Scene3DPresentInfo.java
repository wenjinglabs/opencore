package io.opencore.voxelpreview;

import java.util.Arrays;

/** Atomic exact Info132 extension; the pinned strict Info112 prefix remains its independent decoder.
 * No slot alone is actual EGL liveness, completed new command, physical display or timing.
 */
final class Scene3DPresentInfo {
    static final int LENGTH=132;
    private final long[] all;
    private final Scene3DInfo base;
    private Scene3DPresentInfo(long[] all,Scene3DInfo base){this.all=all;this.base=base;}
    long at(int i){return all[i];}
    long lease(){return base.lease();}long generation(){return base.generation();}long lastGeneration(){return base.lastGeneration();}
    long owner(){return base.owner();}long epoch(){return base.epoch();}long revision(){return base.revision();}
    boolean pending(){return base.pending();}int staged(){return base.staged();}int total(){return base.total();}long ticket(){return base.ticket();}
    int x(){return base.x();}int layer(){return base.layer();}int z(){return base.z();}
    int pendingX(){return base.pendingX();}int pendingLayer(){return base.pendingLayer();}int pendingZ(){return base.pendingZ();}
    int profile(){return base.profile();}int width(){return base.width();}int height(){return base.height();}int fault(){return base.fault();}
    boolean frontPresent(){return base.frontPresent();}boolean frontCpuCurrent(){return base.frontCpuCurrent();}boolean frontEligible(){return base.frontEligible();}
    long frontSequence(){return base.frontSequence();}long completed(){return base.completed();}
    boolean targetPresent(){return base.targetPresent();}long targetSerial(){return base.targetSerial();}
    boolean copyPresent(){return base.copyPresent();}boolean copyCurrent(){return base.copyCurrent();}long copySequence(){return base.copySequence();}
    float local(int i){return base.local(i);}double global(int i){return base.global(i);}
    boolean routePresent(){return all[113]==1;}long routeSerial(){return all[114];}
    int configId(){return (int)all[117];}boolean swapReceiptPresent(){return all[118]==1;}
    boolean swapCpuCurrent(){return all[119]==1;}long swapSequence(){return all[120];}
    long surfaceId(){return all[121];}long sourceSequence(){return all[122];}
    long requests(){return all[127];}long blits(){return all[128];}long swapsAttempted(){return all[129];}
    long swapsAccepted(){return all[130];}long refused(){return all[131];}
    boolean exact(Scene3DPresentInfo b){return b!=null&&Arrays.equals(all,b.all);}
    boolean baseExact(Scene3DPresentInfo b){return b!=null&&base.exact(b.base);}
    boolean exactCpu(Scene3DPresentInfo b){return b!=null&&base.exactCpu(b.base);}
    boolean sameIdentity(Scene3DPresentInfo b){return b!=null&&base.sameIdentity(b.base);}
    boolean sameCommitted(Scene3DPresentInfo b){return b!=null&&base.sameCommitted(b.base);}
    boolean sameWindow(Scene3DPresentInfo b){return b!=null&&base.sameWindow(b.base);}
    boolean samePose(Scene3DPresentInfo b){return b!=null&&base.samePose(b.base);}
    boolean sameGlobal(Scene3DPresentInfo b){return b!=null&&base.sameGlobal(b.base);}
    boolean sameAngles(Scene3DPresentInfo b){return b!=null&&base.sameAngles(b.base);}
    boolean sameVelocity(Scene3DPresentInfo b){return b!=null&&base.sameVelocity(b.base);}
    boolean samePending(Scene3DPresentInfo b){return b!=null&&base.samePending(b.base);}
    boolean sameGeneration(Scene3DPresentInfo b){return b!=null&&base.sameGeneration(b.base);}
    boolean sameFrontReceipt(Scene3DPresentInfo b){return b!=null&&base.sameFrontReceipt(b.base);}
    boolean sameTarget(Scene3DPresentInfo b){return b!=null&&base.sameTarget(b.base);}
    boolean sameCopyReceipt(Scene3DPresentInfo b){return b!=null&&base.sameCopyReceipt(b.base);}
    boolean localFeet(float x,float y,float z){return base.localFeet(x,y,z);}
    boolean initialPose(float x,float y,float z){return base.initialPose(x,y,z);}
    boolean zeroCpuCounters(){return base.zeroCpuCounters();}
    boolean freshRenderer(){return base.freshRenderer()&&!routePresent();}
    boolean sameDefaultRoute(Scene3DPresentInfo b){return b!=null&&eq(all,b.all,113,118);}
    boolean sameSwapReceipt(Scene3DPresentInfo b){return b!=null&&all[118]==b.all[118]&&eq(all,b.all,120,127);}
    boolean sameSwapCounters(Scene3DPresentInfo b){return b!=null&&eq(all,b.all,127,132);}
    /** 119 derives from current base source, not immutable historical receipt. */
    boolean sameDefaultHistory(Scene3DPresentInfo b){return sameDefaultRoute(b)&&sameSwapReceipt(b)&&sameSwapCounters(b);}
    boolean newEmptyDefault(){return routePresent()&&!swapReceiptPresent()&&zero(all,118,132);}
    static boolean center(long x,long y,long z){return Scene3DInfo.center(x,y,z);}
    static boolean feet(float x,float y,float z){return Scene3DInfo.feet(x,y,z);}
    static boolean size(int w,int h){return Scene3DInfo.size(w,h);}
    static long next(long x){return Scene3DInfo.next(x);}
    private static boolean eq(long[] a,long[] b,int l,int h){for(int i=l;i<h;i++)if(a[i]!=b[i])return false;return true;}
    private static boolean zero(long[] a,int l,int h){for(int i=l;i<h;i++)if(a[i]!=0)return false;return true;}
    private static boolean flag(long x){return x==0||x==1;}
    private static boolean between(long x,long l,long h){return x>=l&&x<=h;}
    private static long satAdd(long a,long b){return a>Long.MAX_VALUE-b?Long.MAX_VALUE:a+b;}
    static Scene3DPresentInfo checked(long[] raw,long expected){
        if(raw==null||raw.length!=LENGTH)return null;
        long[] a=raw.clone();Scene3DInfo b=Scene3DInfo.checked(Arrays.copyOf(a,Scene3DInfo.LENGTH),expected);
        if(b==null||a[112]!=1||!flag(a[113]))return null;
        if(a[113]==0)return zero(a,114,132)?new Scene3DPresentInfo(a,b):null;
        if(b.generation()<=0||a[114]<=0||a[115]!=b.width()||a[116]!=b.height()||!between(a[117],1,Integer.MAX_VALUE)||
                !flag(a[118])||!flag(a[119]))return null;
        for(int i=127;i<=131;i++)if(a[i]<0)return null;
        if(a[127]<a[128]||a[128]<a[129]||a[129]<a[130]||a[127]!=satAdd(a[130],a[131]))return null;
        if(a[118]==0)return zero(a,119,127)?new Scene3DPresentInfo(a,b):null;
        if(a[120]<=0||a[120]!=a[130]||a[121]<=0||!between(a[122],1,b.completed())||a[123]!=b.owner()||
                !between(a[124],1,b.epoch())||!between(a[125],a[124],b.revision())||a[126]!=(long)b.width()*b.height()*8)return null;
        boolean current=b.frontEligible()&&b.fault()==0&&a[122]==b.frontSequence()&&a[123]==b.owner()&&a[124]==b.epoch()&&a[125]==b.revision();
        if((a[119]==1)!=current||b.fault()==2&&a[119]!=0)return null;
        return new Scene3DPresentInfo(a,b);
    }
}
