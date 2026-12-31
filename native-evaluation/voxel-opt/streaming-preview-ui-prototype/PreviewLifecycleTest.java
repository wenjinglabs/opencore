package io.opencore.voxelpreview;
import io.opencore.voxelpreview.WindowPlan.*;
import static io.opencore.voxelpreview.WindowPlan.*;
import io.opencore.voxelpreview.PreviewLifecycle.*;
import java.util.Arrays;
import java.util.Random;
import java.util.TreeSet;
import java.util.concurrent.CountDownLatch;

final class PreviewLifecycleTest {
    static int checks;static void check(boolean b){if(!b)throw new AssertionError("check "+checks);checks++;}
    static final int M=WindowPlan.MAX_COORD;
    static Window w(int x,int z,int y,int r){Window v=Window.checked(x,z,y,r);check(v!=null);return v;}
    static Batch batch(Window from,Window to,Format fmt){
        Key[] keys=WindowPlan.required(from,to);check(keys!=null);
        byte[][] bytes=new byte[keys.length][];
        for(int i=0;i<bytes.length;i++)bytes[i]=new byte[fmt==Format.MCS2?WindowPlan.MCS2_BYTES:WindowPlan.MCC1_MIN+i];
        Batch b=WindowPlan.bounded(from,to,fmt,keys,bytes);check(b!=null&&b.count()==keys.length);return b;
    }
    static WindowState state(ContextToken c,long serial,Window win){return new WindowState(c.session.generation,c.generation,c.session.generation+100,serial,win,win.sections);}
    static FrameFacts facts(Window win,boolean geometry){return new FrameFacts(win.sections,geometry?16:0,24,2,win.sections,0,0,geometry?1:0,geometry?16*6*24:0,geometry?6*24:0,0,geometry?16*6*24:0);}
    static MoveToken initial(PreviewLifecycle g,ContextToken c,Window win){
        MoveToken t=g.prepare(c,win,MoveMode.INITIAL,Format.MCC1);check(t!=null);
        check(g.acceptPrepared(t,batch(null,win,Format.MCC1)));check(g.authorizeCommit(t,c)!=null);return t;
    }
    static final class Ready {
        final PreviewLifecycle g=new PreviewLifecycle();final Object owner=new Object();final Window win=w(-1,-1,0,1);
        final SessionToken s;final ContextToken c;
        Ready(){
            s=g.openOriginal(owner,win);check(s!=null&&g.foreground(s,true));c=g.newContext(s);check(c!=null&&g.canInitialize(c));
            check(g.confirmContext(c,true,null,true));check(g.resize(c,1280,720,true));
            check(!g.canDraw(c)&&!g.canMove(c,0));MoveToken t=initial(g,c,win);
            check(g.complete(t,MoveStatus.SUCCESS,state(c,1,win),false)==Completion.CURRENT_SUCCESS);
            check(g.canDraw(c)&&!g.canMove(c,0));check(g.confirmFrame(c,1,true,facts(win,true))&&g.canMove(c,0)&&g.canMove(c,4));
            for(int action:new int[]{-1,1,2,3,5,6,7,8,255})check(!g.canMove(c,action));
        }
        MoveToken prepare(Window target){MoveToken t=g.prepare(c,target,MoveMode.KEEP_POSE,Format.MCS2);check(t!=null);return t;}
        MoveToken dispatch(Window target){MoveToken t=prepare(target);check(g.acceptPrepared(t,batch(win,target,Format.MCS2))&&g.authorizeCommit(t,c)!=null);return t;}
    }
    static void bounds(){
        for(int r=-1;r<=4;r++)for(int x:new int[]{Integer.MIN_VALUE,-M-1,-M,-M+1,-4,0,4,M-1,M,M+1,Integer.MAX_VALUE})for(int z:new int[]{-M,0,M})for(int y:new int[]{-M-1,-M,0,M,M+1}){
            Window a=Window.checked(x,z,y,r);boolean valid=r>=0&&r<=3&&y>=-M&&y<=M&&x>=-M+r&&x<=M-r&&z>=-M+r&&z<=M-r;
            check((a!=null)==valid);if(valid)check(a.sections==(2*r+1)*(2*r+1)&&a.sections<=49);
        }
        Random random=new Random(78129);
        for(int n=0;n<20_000;n++){
            int radius=random.nextInt(4),layer=random.nextInt(17)-8;
            int cx=random.nextInt(20)-10,cz=random.nextInt(20)-10;
            if(n%5==0){cx=(n%2==0?-M+radius:M-radius);cz=(n%4==0?-M+radius:M-radius);}
            Window a=w(cx,cz,layer,radius),b=w(cx,cz,layer,radius);
            int tx=Math.max(-M+radius,Math.min(M-radius,cx+random.nextInt(17)-8)),tz=Math.max(-M+radius,Math.min(M-radius,cz+random.nextInt(17)-8));
            b=w(tx,tz,layer,radius);
            TreeSet<String> expected=new TreeSet<>();int position=0;Key[] keys=WindowPlan.required(a,b);
            for(int x=b.x-radius;x<=b.x+radius;x++)for(int z=b.z-radius;z<=b.z+radius;z++)if(!a.contains(new Key(x,z))){
                check(position<keys.length&&keys[position].x==x&&keys[position].z==z);expected.add(x+":"+z);position++;
            }
            check(keys.length==expected.size()&&keys.length<=b.sections);
            check(WindowPlan.required(null,b).length==b.sections);
        }
        Window a=w(0,0,0,1),b=w(1,0,0,1);Key[] keys=WindowPlan.required(a,b);
        check(keys.length==3&&keys[0].x==2&&keys[0].z==-1&&keys[2].z==1);
        check(WindowPlan.required(a,w(1,0,1,1))==null&&WindowPlan.required(a,w(1,0,0,2))==null);
        byte[][] payload=new byte[keys.length][];for(int i=0;i<keys.length;i++)payload[i]=new byte[MCC1_MAX];payload[0][0]=17;
        Batch valid=WindowPlan.bounded(a,b,Format.MCC1,keys,payload);check(valid!=null&&valid.bytes==3*MCC1_MAX);
        payload[0][0]=99;keys[0]=new Key(0,0);check(valid.copyPayloadForSynchronousNative()[0][0]==17&&valid.copyPackedKeys()[0]==2);
        byte[][] copy=valid.copyPayloadForSynchronousNative();copy[0][0]=100;check(valid.copyPayloadForSynchronousNative()[0][0]==17);
        check(WindowPlan.bounded(a,b,Format.MCC1,keys,payload)==null);
        keys=WindowPlan.required(a,b);payload[1]=new byte[MCC1_MAX+1];check(WindowPlan.bounded(a,b,Format.MCC1,keys,payload)==null);
        payload[1]=new byte[MCC1_MIN-1];check(WindowPlan.bounded(a,b,Format.MCC1,keys,payload)==null);
        check(WindowPlan.bounded(a,b,Format.MCC1,Arrays.copyOf(keys,2),Arrays.copyOf(payload,2))==null);
        keys=WindowPlan.required(a,b);payload[1]=new byte[MCC1_MIN];keys[1]=keys[0];check(WindowPlan.bounded(a,b,Format.MCC1,keys,payload)==null);
        check(WindowPlan.bounded(a,b,Format.MCS2,WindowPlan.required(a,b),payload)==null);
        Window maximum=w(0,0,0,3);Key[] all=WindowPlan.required(null,maximum);byte[][] maxBytes=new byte[all.length][];for(int i=0;i<all.length;i++)maxBytes[i]=new byte[MCC1_MAX];
        check(WindowPlan.bounded(null,maximum,Format.MCC1,all,maxBytes).bytes==MAX_BATCH_BYTES&&MAX_BATCH_BYTES==404348);
    }
    static void lifecycle(){
        Ready a=new Ready();Window target=w(0,-1,0,1);
        check(a.g.openOriginal(new Object(),a.win)==null);
        MoveToken t=a.prepare(target);check(a.g.canDraw(a.c)&&!a.g.canMove(a.c,0));
        check(!a.g.acceptPrepared(t,batch(null,target,Format.MCS2))&&a.g.canMove(a.c,0)); // malformed handoff settles
        t=a.prepare(target);a.g.foreground(a.s,false);check(!a.g.acceptPrepared(t,batch(a.win,target,Format.MCS2))&&!a.g.canDraw(a.c));
        check(a.g.foreground(a.s,true)&&a.g.canMove(a.c,0));
        t=a.prepare(target);check(a.g.acceptPrepared(t,batch(a.win,target,Format.MCS2)));check(a.g.resize(a.c,100,100,true));
        check(a.g.authorizeCommit(t,a.c)==null&&!a.g.canMove(a.c,0));check(a.g.confirmFrame(a.c,1,true,facts(a.win,false))&&a.g.canMove(a.c,4));
        // Known faces zero is valid, not evidence that all cells are air.
        check(a.g.facts(a.c).knownFaces==0&&a.g.facts(a.c).deferredFaces>0&&a.g.facts(a.c).unsupportedCells>0);
        t=a.dispatch(target);check(!a.g.canDraw(a.c)&&!a.g.canMove(a.c,0)&&a.g.authorizeCommit(t,a.c)==null);
        ReleaseToken oldRelease=a.g.pause(a.s);check(oldRelease!=null&&!a.g.authorizeRelease(oldRelease,a.c.generation));
        ContextToken newContext=a.g.newContext(a.s);check(newContext!=null&&newContext.generation!=a.c.generation&&!a.g.canInitialize(newContext));
        check(!a.g.authorizeRelease(oldRelease,a.c.generation)&&!a.g.confirmFrame(a.c,1,true,facts(a.win,true)));
        check(a.g.complete(t,MoveStatus.SUCCESS,state(a.c,2,target),false)==Completion.STALE_SUCCESS);
        check(a.g.canInitialize(newContext)&&a.g.committed(a.s).window.equals(target));
        check(!a.g.confirmContext(newContext,true,state(newContext,1,a.win),false)&&a.g.uncertain(a.s)&&a.g.committed(a.s)==null);
        check(!a.g.confirmContext(newContext,true,state(newContext,2,target),false)); // failed generation must not be resurrected
        ContextToken recreatedCpu=a.g.newContext(a.s);
        check(!a.g.confirmContext(recreatedCpu,true,new WindowState(a.s.generation,recreatedCpu.generation,999,2,target,target.sections),false));
        ContextToken rebuilt=a.g.newContext(a.s);check(rebuilt.generation!=newContext.generation);newContext=rebuilt;
        check(a.g.confirmContext(newContext,true,state(newContext,2,target),false)&&!a.g.uncertain(a.s));
        check(a.g.resize(newContext,1280,720,true)&&a.g.foreground(a.s,true)&&a.g.canDraw(newContext)&&!a.g.canMove(newContext,0));
        // Wrong generation cannot publish. Actual frame facts needed after recreation.
        check(!a.g.confirmFrame(a.c,2,true,facts(target,true))&&a.g.confirmFrame(newContext,2,true,facts(target,true))&&a.g.canMove(newContext,0));
        check(a.g.complete(t,MoveStatus.SUCCESS,state(a.c,2,target),false)==Completion.IGNORED);
        check(a.g.requestClose(a.s));ReleaseToken release=a.g.pendingRelease(a.s);check(release!=null&&!a.g.authorizeRelease(release,a.c.generation)&&a.g.authorizeRelease(release,newContext.generation));
        check(!a.g.finishClose(a.s,false)&&a.g.finishClose(a.s,true)&&a.g.openOriginal(new Object(),target)!=null);
    }
    static void transaction(){
        Ready a=new Ready();Window to=w(0,-1,0,1);
        MoveToken t=a.dispatch(to);
        check(a.g.complete(t,MoveStatus.REJECTED_RETAINED,state(a.c,1,a.win),false)==Completion.CURRENT_RETAINED_FAILURE&&a.g.canMove(a.c,0));
        t=a.dispatch(to);check(a.g.complete(t,MoveStatus.SUCCESS,state(a.c,1,to),false)==Completion.RECONCILE_REQUIRED);
        check(a.g.uncertain(a.s)&&!a.g.canDraw(a.c)&&a.g.committed(a.s)==null);
        check(!a.g.reconcile(a.c,state(a.c,9,w(7,7,0,1)),false));
        check(!a.g.reconcile(a.c,state(a.c,9,to),false)); // same target but unrelated revision jump
        check(a.g.reconcile(a.c,state(a.c,2,to),false)&&a.g.canDraw(a.c)&&!a.g.canMove(a.c,0));
        check(a.g.confirmFrame(a.c,2,true,facts(to,true)));
        Window back=a.win; t=a.g.prepare(a.c,back,MoveMode.EXPLICIT_TELEPORT,Format.MCC1);check(t!=null);
        check(a.g.acceptPrepared(t,batch(to,back,Format.MCC1))&&a.g.authorizeCommit(t,a.c)!=null);
        check(a.g.abandonDispatched(t)&&a.g.uncertain(a.s)&&!a.g.canDraw(a.c));
        check(a.g.complete(t,MoveStatus.SUCCESS,state(a.c,3,back),false)==Completion.IGNORED);
        // Only exact old revision/target can reconcile, even if a late success callback was lost.
        check(a.g.reconcile(a.c,state(a.c,3,back),false)&&a.g.confirmFrame(a.c,3,true,facts(back,true)));
        check(a.g.prepare(a.c,w(0,0,1,1),MoveMode.KEEP_POSE,Format.MCC1)==null);
        // Same-center explicit teleport still requires a new transaction revision (pose may change).
        MoveToken same=a.g.prepare(a.c,back,MoveMode.EXPLICIT_TELEPORT,Format.MCC1);check(same!=null&&a.g.acceptPrepared(same,batch(back,back,Format.MCC1))&&a.g.authorizeCommit(same,a.c)!=null);
        check(a.g.complete(same,MoveStatus.SUCCESS,state(a.c,4,back),false)==Completion.CURRENT_SUCCESS&&a.g.confirmFrame(a.c,4,true,facts(back,true)));
        // Current draw failure must not claim partial frame or permit input.
        check(!a.g.confirmFrame(a.c,4,false,null)&&!a.g.canDraw(a.c)&&!a.g.canMove(a.c,4)&&a.g.facts(a.c)==null);
        ContextToken c2=a.g.newContext(a.s);check(a.g.confirmContext(c2,true,state(c2,4,back),false)&&a.g.resize(c2,100,100,true)&&a.g.confirmFrame(c2,4,true,facts(back,false)));
        check(!a.g.confirmFrame(c2,5,true,facts(back,true))&&!a.g.canDraw(c2));
        check(!a.g.confirmContext(c2,true,state(c2,4,back),false)); // do not claim recovery without a new context generation
        // Initial native failure explicitly confirms absence, no auto fallback or window.
        PreviewLifecycle g=new PreviewLifecycle();SessionToken s=g.openOriginal(new Object(),back);g.foreground(s,true);ContextToken c=g.newContext(s);check(g.confirmContext(c,true,null,true)&&g.resize(c,100,100,true));
        MoveToken init=initial(g,c,back);check(g.complete(init,MoveStatus.REJECTED_RETAINED,null,true)==Completion.CURRENT_RETAINED_FAILURE&&!g.canDraw(c));
        init=initial(g,c,back);check(g.complete(init,MoveStatus.UNKNOWN,null,false)==Completion.RECONCILE_REQUIRED&&!g.canDraw(c));
        check(!g.reconcile(c,null,false)&&!g.reconcile(c,state(c,2,back),false)&&g.reconcile(c,null,true)&&!g.canDraw(c));
        init=initial(g,c,back);check(g.requestClose(s)&&!g.finishClose(s,true)&&g.abandonDispatched(init)&&g.finishClose(s,true));
    }
    static void races()throws Exception {
        for(int i=0;i<200;i++){
            Ready a=new Ready();MoveToken t=a.prepare(w(0,-1,0,1));check(a.g.acceptPrepared(t,batch(a.win,t.target,Format.MCS2)));
            CountDownLatch start=new CountDownLatch(1);Batch[] dispatched=new Batch[1];
            Thread commit=new Thread(()->{try{start.await();}catch(Exception e){throw new RuntimeException(e);}dispatched[0]=a.g.authorizeCommit(t,a.c);});
            Thread pause=new Thread(()->{try{start.await();}catch(Exception e){throw new RuntimeException(e);}a.g.pause(a.s);});
            commit.start();pause.start();start.countDown();commit.join();pause.join();
            check(!a.g.canDraw(a.c));
            if(dispatched[0]!=null){check(a.g.complete(t,MoveStatus.SUCCESS,state(a.c,2,t.target),false)==Completion.STALE_SUCCESS);}
            else check(a.g.complete(t,MoveStatus.SUCCESS,state(a.c,2,t.target),false)==Completion.IGNORED);
            ContextToken next=a.g.newContext(a.s);WindowState authoritative=a.g.committed(a.s);check(authoritative!=null);
            check(a.g.confirmContext(next,true,state(next,authoritative.revision,authoritative.window),false));
        }
    }
    static void generationExhaustion()throws Exception{
        PreviewLifecycle g=new PreviewLifecycle();java.lang.reflect.Field a=PreviewLifecycle.class.getDeclaredField("nextSession");a.setAccessible(true);a.setLong(g,Long.MAX_VALUE-1);
        SessionToken s=g.openOriginal(new Object(),w(0,0,0,1));check(s!=null&&s.generation==Long.MAX_VALUE);
        java.lang.reflect.Field b=PreviewLifecycle.class.getDeclaredField("nextContext");b.setAccessible(true);b.setLong(g,Long.MAX_VALUE-1);
        ContextToken c=g.newContext(s);check(c!=null&&c.generation==Long.MAX_VALUE&&g.newContext(s)==null);
        check(g.requestClose(s)&&g.finishClose(s,true)&&g.openOriginal(new Object(),w(0,0,0,1))==null);
    }
    static void stats(){
        Window a=w(0,0,0,3);int n=a.sections,cells=n*4096;
        check(facts(a,true).valid(n)&&facts(a,false).valid(n));
        check(!new FrameFacts(n,cells*6,1,1,n,0,0,1,0,0,0,0).valid(n));
        check(!new FrameFacts(n,0,0,0,n,0,0,1,0,0,0,0).valid(n));
        check(!new FrameFacts(n,1,0,0,n,0,0,0,0,0,0,0).valid(n));
        check(!new FrameFacts(n,1,0,0,n+1,0,0,1,0,0,0,0).valid(n));
        check(!new FrameFacts(n,1,0,0,0,n,1,1,0,0,0,0).valid(n));
        check(!new FrameFacts(n,1,0,0,n,0,0,1,Long.MAX_VALUE,0,0,0).valid(n));
        check(!new FrameFacts(n,1,0,0,n,0,0,1,25,0,0,0).valid(n));
        check(!new FrameFacts(n,1,0,0,0,n,0,1,0,0,0,24).valid(n));
    }
    public static void main(String[] args)throws Exception{bounds();stats();lifecycle();transaction();races();generationExhaustion();System.out.println("PASS "+checks+" signed window bounds/order/payload/frame/lifecycle/dispatch and 200 authorize-vs-pause races");}
}
