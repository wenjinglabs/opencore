package io.opencore.voxelpreview;
import static io.opencore.voxelpreview.StreamingNativeContract.*;
import java.util.concurrent.CountDownLatch;

/** Deterministic route/lifecycle faults with fake native boundary; actual JNI tests separate. */
final class StreamingRouteContractTest {
    static int checks;
    static void check(boolean ok){if(!ok)throw new AssertionError("route contract "+checks);checks++;}
    static final class Fake implements Api {
        long sid,seq,gen,lastGen,rev,frames;int x,z,queries,moves,abandons,releases,closes;
        double px,py,pz;float yaw,pitch;boolean validFrame,failDraw,failRelease,wrongRevision,wrongKeepPose;
        CountDownLatch opening,allowOpen;
        public long open(int seed,int cx,int cz){
            if(opening!=null){opening.countDown();try{allowOpen.await();}catch(InterruptedException e){throw new RuntimeException(e);}}
            if(sid!=0)return BUSY;sid=++seq;gen=lastGen=0;rev=1;frames=0;x=cx;z=cz;px=x*16+8.5;py=1.01;pz=z*16+8.5;yaw=0;pitch=-.24f;validFrame=false;return sid;
        }
        public int rendererCreate(long s,long g){if(sid!=s)return STALE_SESSION;if(gen!=0||g<=lastGen)return STALE_CONTEXT;gen=lastGen=g;validFrame=false;return OK;}
        public int frame(long s,long g,float dt,float strafe,float forward,float dy,float dp,int w,int h){
            if(s!=sid)return STALE_SESSION;if(g!=gen)return STALE_CONTEXT;
            px+=strafe*dt;pz+=forward*dt;yaw+=dy;pitch+=dp;
            if(failDraw){validFrame=false;return GL_FAILURE;}validFrame=true;frames++;return OK;
        }
        public int move(long s,long g,int cx,int cz,int mode){moves++;if(s!=sid)return STALE_SESSION;if(g!=gen)return STALE_CONTEXT;
            if(cx==x&&cz==z&&mode==KEEP_POSE)return NO_CHANGE;
            if(mode==KEEP_POSE&&(Math.abs(cx-x)>1||Math.abs(cz-z)>1))return MOVE_REFUSED;
            x=cx;z=cz;if(mode==TELEPORT){px=x*16+8.5;pz=z*16+8.5;py=1.01;}else if(wrongKeepPose)px+=.125;
            rev+=wrongRevision?2:1;validFrame=false;return OK;
        }
        public long[] info(long s){queries++;if(sid==0||s!=sid)return null;
            long[] v=new long[35];v[0]=1;v[1]=sid;v[2]=gen;v[3]=rev;v[4]=1;v[6]=x;v[7]=z;v[8]=9;v[10]=73728;v[11]=81980;v[12]=5000;v[13]=validFrame?1:0;v[14]=frames;
            if(validFrame){v[15]=200;v[16]=80;v[18]=9;v[19]=9;v[21]=200*144;v[22]=200*144;v[24]=24576;v[25]=500;v[26]=9;}
            v[27]=Double.doubleToRawLongBits(px);v[28]=Double.doubleToRawLongBits(py);v[29]=Double.doubleToRawLongBits(pz);v[30]=Integer.toUnsignedLong(Float.floatToRawIntBits(yaw));v[31]=Integer.toUnsignedLong(Float.floatToRawIntBits(pitch));v[32]=584;v[33]=73728;v[34]=90172;return v;
        }
        public int release(long s,long g){releases++;if(s!=sid)return STALE_SESSION;if(g!=gen||failRelease)return STALE_CONTEXT;gen=0;validFrame=false;return OK;}
        public int abandon(long s,long g){abandons++;if(s!=sid)return STALE_SESSION;if(g!=gen)return STALE_CONTEXT;gen=0;validFrame=false;return OK;}
        public int close(long s){closes++;if(s!=sid)return STALE_SESSION;if(gen!=0)return STALE_CONTEXT;sid=0;return OK;}
    }
    static StreamingRoute.Context first(StreamingRoute route){StreamingRoute.Context c=route.attachContext();check(c!=null&&c.ready&&route.resize(c,160,120));route.foreground(true);check(!route.canWalk(c));check(route.frame(c,0,0,0,0,0,true)==OK&&route.canWalk(c));return c;}
    static void parse(){
        Fake f=new Fake();long sid=f.open(SEED,-1,-1);long[] init=f.info(sid);check(checked(init,sid)!=null);
        check(checked(null,sid)==null&&checked(new long[34],sid)==null&&checked(init,sid+1)==null);
        for(int index:new int[]{0,1,3,4,5,6,7,8,9,10,11,12,13,14,32,33,34}){
            long[] bad=init.clone();bad[index]=Long.MAX_VALUE;if(index==3||index==1)bad[index]=0;if(index==14)bad[index]=-1;check(checked(bad,sid)==null);
        }
        for(int i=15;i<=26;i++){long[] bad=init.clone();bad[i]=1;check(checked(bad,sid)==null);}
        for(int i=27;i<=29;i++){long[] bad=init.clone();bad[i]=Double.doubleToRawLongBits(Double.NaN);check(checked(bad,sid)==null);}
        for(int i=30;i<=31;i++){long[] bad=init.clone();bad[i]=0x100000000L;check(checked(bad,sid)==null);}
        check(f.rendererCreate(sid,1)==OK&&f.frame(sid,1,0,0,0,0,0,160,120)==OK);long[] good=f.info(sid);check(checked(good,sid)!=null);
        for(int i=15;i<=26;i++){long[] bad=good.clone();bad[i]=Long.MAX_VALUE;check(checked(bad,sid)==null);}
        long[] noGeometry=good.clone();noGeometry[15]=0;noGeometry[18]=0;noGeometry[21]=0;noGeometry[22]=0;check(checked(noGeometry,sid)!=null);
        noGeometry[18]=1;check(checked(noGeometry,sid)==null);
        check(!center(Integer.MIN_VALUE,0)&&center(MAX_CENTER,-MAX_CENTER)&&!center(MAX_CENTER+1,0));
        check(!controls(Float.NaN,0,0,0,0)&&!controls(0,2,0,0,0)&&!controls(0,0,0,Float.POSITIVE_INFINITY,0)&&controls(.05f,.7f,.7f,0,1));
    }
    static void lifecycle(){
        Fake f=new Fake();StreamingRoute r=new StreamingRoute(f);check(r.openWorker()==OK);StreamingRoute.Context c=first(r);
        int queries=f.queries;for(int i=0;i<50;i++)check(r.frame(c,.05f,.5f,0,0,0,false)==OK);check(f.queries==queries);
        Info fresh=r.diagnosticSnapshot(c);check(fresh!=null&&fresh.frames==f.frames&&fresh.positionX==f.px&&f.queries==queries+1);
        String snapshot=StreamingSnapshot.json(fresh,"0.17.0",60);check(snapshot!=null&&snapshot.contains("\"kind\": \"streaming_preview_snapshot\"")&&snapshot.contains("\"callback_target_hz\": 60")&&snapshot.contains("\"resident_section_payload\": 73728")&&!snapshot.contains("position")&&!snapshot.contains("generation")&&!snapshot.contains("device"));
        check(StreamingSnapshot.json(fresh,"bad\"injection",0).contains("\"app_version\": \"unknown\"")&&StreamingSnapshot.json(fresh,"0.17.0",1)==null);
        r.foreground(false);check(r.diagnosticSnapshot(c)==null&&f.queries==queries+1);r.foreground(true);
        StreamingRoute.Move m=r.prepareMove(c,0,-1,KEEP_POSE);check(m!=null&&!r.canWalk(c));StreamingRoute.MoveResult done=r.executeMove(m);
        check(done.confirmed&&done.status==OK&&r.info().revision==2);check(!r.canWalk(c)&&r.frame(c,0,0,0,0,0,true)==OK&&r.canWalk(c));
        m=r.prepareMove(c,1,-1,KEEP_POSE);check(m!=null);r.foreground(false);int count=f.moves;check(r.executeMove(m).status==SKIPPED&&f.moves==count);r.foreground(true);
        f.failDraw=true;check(r.frame(c,.05f,1,0,0,0,false)==GL_FAILURE&&r.info()==null&&!r.canWalk(c)&&r.diagnosticSnapshot(c)==null);double afterFailedPose=f.px;f.failDraw=false;
        StreamingRoute.Context old=r.pause();f.failRelease=true;r.releaseGl(old);check(f.gen==1&&f.abandons==0);
        // Failed pause must not silently abandon/close a still-live context.
        r.requestClose();check(!r.closeWorker()&&f.abandons==0&&f.sid>0);
        r.glThreadStopped(old);check(r.closeWorker()&&f.abandons==1&&f.sid==0);
        check(afterFailedPose!=0); // failure may move CPU; no rollback assumption
        // Distinct reattach re-reads actual position after sampled frame failure, preserves it.
        Fake f2=new Fake();StreamingRoute p=new StreamingRoute(f2);check(p.openWorker()==OK);StreamingRoute.Context p1=first(p);
        f2.failDraw=true;check(p.frame(p1,.05f,1,0,0,0,false)==GL_FAILURE&&p.info()==null);double px=f2.px;f2.failDraw=false;
        p.pause();p.glThreadStopped(p1);StreamingRoute.Context p2=p.attachContext();check(p2.ready&&p2.generation>p1.generation&&p.info().positionX==px);
        check(p.resize(p2,160,120));p.foreground(true);check(p.frame(p2,0,0,0,0,0,true)==OK);
        // Native wrong KEEP_POSE actual mutation cannot become valid through reattach.
        f2.wrongKeepPose=true;m=p.prepareMove(p2,0,-1,KEEP_POSE);check(m!=null);done=p.executeMove(m);check(!done.confirmed&&p.uncertain()&&p.info()==null);
        p.pause();p.glThreadStopped(p2);StreamingRoute.Context p3=p.attachContext();check(p3!=null&&!p3.ready&&p.uncertain());
        p.requestClose();p.pause();p.glThreadStopped(p3); // p2 may be retired old active, p3 never created; exact native close gate must remain fail closed if unknown owner
    }
    static void race() throws Exception{
        Fake f=new Fake();f.opening=new CountDownLatch(1);f.allowOpen=new CountDownLatch(1);StreamingRoute r=new StreamingRoute(f);int[] result={999};
        Thread opener=new Thread(()->result[0]=r.openWorker());opener.start();f.opening.await();r.requestClose();check(!r.closeWorker());f.allowOpen.countDown();opener.join(3000);check(!opener.isAlive()&&result[0]==STALE_SESSION&&r.session()==0&&f.sid==0&&r.closeWorker());
    }
    static void inputEntry(){
        StreamingEntryGate g=new StreamingEntryGate(),other=new StreamingEntryGate();StreamingEntryGate.Entry a=g.offer();check(a!=null&&g.offer()==null&&other.finish(a)==false);g.cancelUnclaimed();check(g.claim()==null);
        a=g.offer();check(g.claim()==a&&g.active(a)&&g.offer()==null&&g.claim()==null);check(g.finish(a)&&!g.finish(a));
        StreamingInput input=new StreamingInput();float[] v=new float[4];input.hold(StreamingInput.RIGHT,true);input.hold(StreamingInput.FORWARD,true);input.look(5,-5);input.consume(v);check(Math.abs(v[0]-.70710677f)<1e-6&&Math.abs(v[1]-.70710677f)<1e-6&&v[2]==1.5f&&v[3]==-1.5f);input.consume(v);check(v[2]==0&&v[3]==0);input.clear();input.consume(v);check(v[0]==0&&v[1]==0);
    }
    public static void main(String[] args)throws Exception{
        if(args.length==1&&args[0].equals("snapshot")){
            Fake f=new Fake();StreamingRoute r=new StreamingRoute(f);if(r.openWorker()!=OK)throw new AssertionError();
            StreamingRoute.Context c=first(r);System.out.print(StreamingSnapshot.json(r.diagnosticSnapshot(c),"0.17.0",30));return;
        }
        parse();inputEntry();lifecycle();race();System.out.println("PASS "+checks+" native info/input/entry/route lifecycle failure and close assertions");
    }
}
