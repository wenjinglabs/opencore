package io.opencore.voxelpreview;
final class AdvisorTest {
    static long s=CallbackAdvisor.SECOND;
    static int count;
    static void eq(Object a,Object b){count++;if(!a.equals(b))throw new AssertionError(a+" != "+b);}
    static CallbackAdvisor.Sample w(Object o,long t,long wall,long interval,int callbacks,int thermal,boolean valid){
        return new CallbackAdvisor.Sample(o,t*s,(t+10)*s,wall*1_000_000,interval*1_000_000,callbacks,callbacks/4,thermal,valid);
    }
    public static void main(String[] args){
        Object a=new Object(),b=new Object();CallbackAdvisor p=new CallbackAdvisor();p.configure(a,60,60,s);
        eq(p.sample(w(a,1,6,17,600,0,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(a,11,6,17,600,3,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(b,12,6,17,600,6,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(a,21,6,17,600,3,true)),CallbackAdvisor.Advice.SUGGEST_30);
        eq(p.sample(w(a,21,6,17,600,0,true)),CallbackAdvisor.Advice.HOLD);
        p.configure(b,30,60,31*s);
        eq(p.sample(w(b,31,6,34,300,0,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(b,41,6,34,300,-1,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(b,51,6,34,300,0,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(b,61,6,34,300,0,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(b,71,6,34,300,0,true)),CallbackAdvisor.Advice.SUGGEST_60);
        p.configure(a,30,30,81*s);
        for(int i=0;i<60;i++)eq(p.sample(w(a,81+10*i,6,34,300,0,true)),CallbackAdvisor.Advice.HOLD);
        p.configure(a,60,60,s);
        eq(p.sample(w(a,1,16,25,400,-1,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(a,11,16,25,400,-1,false)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(a,21,16,25,400,-1,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(a,31,16,25,400,-1,true)),CallbackAdvisor.Advice.SUGGEST_30);
        p.configure(a,60,60,s);
        eq(p.sample(w(a,1,16,25,400,4,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(a,51,16,25,400,4,true)),CallbackAdvisor.Advice.HOLD);
        eq(p.sample(w(a,61,16,25,400,4,true)),CallbackAdvisor.Advice.SUGGEST_30);
        p.reset();eq(p.sample(w(a,71,16,25,400,4,true)),CallbackAdvisor.Advice.HOLD);
        System.out.println("PASS "+count+" synthetic advisory guards; no actual pacing or physical performance claim");
    }
}
