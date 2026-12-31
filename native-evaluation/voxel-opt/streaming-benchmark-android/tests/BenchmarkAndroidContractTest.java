package io.opencore.voxelpreview;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.concurrent.CountDownLatch;
import static io.opencore.voxelpreview.StreamingNativeContract.*;

final class BenchmarkAndroidContractTest {
    static int checks;
    static final BenchmarkPlan.RuntimeTarget TARGET=new BenchmarkPlan.RuntimeTarget("0.17.0",BenchmarkPlan.NATIVE_VARIANT,1);
    static BenchmarkPlan plan(String steps){return BenchmarkPlan.parse(("{\"schema_version\":1,\"app_version\":\"0.17.0\",\"native_variant\":\"streaming_section_cache_gles3\",\"native_contract\":1,\"steps\":["+steps+"]}").getBytes(StandardCharsets.US_ASCII),TARGET);}
    static final BenchmarkPlan PLAN=plan("{\"action\":\"idle\",\"ticks\":2},{\"action\":\"teleport\",\"ticks\":2,\"center_x\":0,\"center_z\":0,\"expect\":\"moved\"}");
    static void check(boolean b){if(!b)throw new AssertionError("contract "+checks);checks++;}
    static void badRead(InputStream in){try{BenchmarkPlanBytes.read(in);throw new AssertionError("oversize");}catch(IOException expected){checks++;}}
    static void importGate()throws Exception{
        byte[] max=new byte[BenchmarkPlan.MAX_BYTES];Arrays.fill(max,(byte)7);check(Arrays.equals(max,BenchmarkPlanBytes.read(new ByteArrayInputStream(max))));
        badRead(new ByteArrayInputStream(new byte[0]));badRead(new ByteArrayInputStream(new byte[BenchmarkPlan.MAX_BYTES+1]));badRead(null);
        InputStream zero=new InputStream(){int n;public int read(byte[] b,int at,int len){return n<10?0:-1;}public int read(){return n++<10?42:-1;}};
        check(BenchmarkPlanBytes.read(zero).length==10);
        BenchmarkImportGate g=new BenchmarkImportGate(),other=new BenchmarkImportGate();
        BenchmarkImportGate.Ticket t=g.choose();check(t!=null&&g.busy()&&g.choose()==null&&g.ready()==null);
        g.pause();check(g.busy()&&g.beginRead(t)&&!g.beginRead(t)&&!other.finishRead(t,PLAN));
        check(g.finishRead(t,PLAN)&&g.ready()==PLAN&&!g.busy());check(!g.consume(plan("{\"action\":\"idle\",\"ticks\":1}"))&&g.consume(PLAN)&&g.ready()==null);
        t=g.choose();check(g.cancelPicker(t)&&!g.beginRead(t));
        t=g.choose();check(g.beginRead(t));g.pause();check(!g.finishRead(t,PLAN)&&!g.busy()&&g.ready()==null);
        BenchmarkImportGate.Ticket old=t;t=g.choose();check(g.beginRead(t)&&!g.finishRead(old,PLAN)&&g.finishRead(t,PLAN));g.destroy();check(g.ready()==null);
        StreamingEntryGate e=new StreamingEntryGate(),x=new StreamingEntryGate();StreamingEntryGate.Entry lease=e.offer(StreamingEntryGate.Mode.BENCHMARK);
        check(lease!=null&&e.busy()&&e.claim()==null&&e.offer()==null&&e.claim(StreamingEntryGate.Mode.BENCHMARK)==lease);
        check(!x.finish(lease)&&e.offer()==null&&e.finish(lease)&&!e.busy());
        lease=e.offer();check(e.claim(StreamingEntryGate.Mode.BENCHMARK)==null&&e.claim()==lease&&e.finish(lease));
        lease=e.offer(StreamingEntryGate.Mode.BENCHMARK);e.cancel(lease);check(!e.busy()&&e.claim(StreamingEntryGate.Mode.BENCHMARK)==null);
    }
    static class Fake implements Api {
        long sid,gen,rev,frames;int x,z,opens,creates,draws,moves,releases,abandons,closes,queries;boolean valid,failCreate;
        double px,py,pz;float yaw,pitch;float firstDt=-1,postMoveDt=-1;boolean moved,blockFrame;
        CountDownLatch openEntered,openGo,frameEntered,frameGo;Runnable afterOpen,afterCreate,afterFrame;
        public long open(int seed,int cx,int cz){opens++;check(seed==2027&&cx==-1&&cz==-1);
            if(openEntered!=null){openEntered.countDown();waitFor(openGo);}sid=1;gen=0;rev=1;frames=0;x=cx;z=cz;px=x*16+8.5;py=(double)1.01f;pz=z*16+8.5;yaw=0;pitch=-.24f;valid=false;if(afterOpen!=null)afterOpen.run();return sid;}
        public int rendererCreate(long s,long g){creates++;if(s!=sid||gen!=0)return STALE_CONTEXT;gen=g;if(afterCreate!=null)afterCreate.run();return failCreate?GL_FAILURE:OK;}
        public int frame(long s,long g,float dt,float a,float b,float dy,float dp,int w,int h){
            if(s!=sid||g!=gen)return STALE_CONTEXT;draws++;if(draws==1)firstDt=dt;else check(dt==.02f);
            if(moved&&postMoveDt<0)postMoveDt=dt;
            if(blockFrame){frameEntered.countDown();waitFor(frameGo);}frames++;valid=true;if(afterFrame!=null)afterFrame.run();return OK;
        }
        public int move(long s,long g,int a,int b,int mode){moves++;if(s!=sid||g!=gen)return STALE_CONTEXT;x=a;z=b;px=x*16+8.5;pz=z*16+8.5;py=(double)1.01f;rev++;valid=false;moved=true;return OK;}
        public long[] info(long s){queries++;if(s!=sid||sid==0)return null;long[] v=new long[35];v[0]=1;v[1]=sid;v[2]=gen;v[3]=rev;v[4]=1;v[6]=x;v[7]=z;v[8]=9;v[10]=73728;v[11]=81980;v[12]=5000;v[13]=valid?1:0;v[14]=frames;
            if(valid){v[15]=200;v[16]=80;v[18]=9;v[19]=9;v[21]=200*144;v[22]=200*144;v[24]=24576;v[25]=500;v[26]=9;}
            v[27]=Double.doubleToRawLongBits(px);v[28]=Double.doubleToRawLongBits(py);v[29]=Double.doubleToRawLongBits(pz);v[30]=Integer.toUnsignedLong(Float.floatToRawIntBits(yaw));v[31]=Integer.toUnsignedLong(Float.floatToRawIntBits(pitch));v[32]=584;v[33]=73728;v[34]=90172;return v;
        }
        public int release(long s,long g){releases++;if(s!=sid||g!=gen)return STALE_CONTEXT;gen=0;valid=false;return OK;}
        public int abandon(long s,long g){abandons++;if(s!=sid||g!=gen)return STALE_CONTEXT;gen=0;valid=false;return OK;}
        public int close(long s){closes++;if(s!=sid)return STALE_SESSION;if(gen!=0)return STALE_CONTEXT;sid=0;return OK;}
        static void waitFor(CountDownLatch l){try{l.await();}catch(InterruptedException e){throw new RuntimeException(e);}}
    }
    static final class TClock implements BenchmarkSession.Clock{long t=1000;public synchronized long now(){return ++t;}synchronized void advance(long n){t+=n;}synchronized void set(long n){t=n;}}
    static BenchmarkSession session(Fake api){return new BenchmarkSession(api,PLAN,TARGET,new TClock());}
    static BenchmarkSession setup(Fake api,boolean warm){
        BenchmarkSession s=session(api);check(s.openWorker()==OK&&s.session()>0&&s.createGl()&&s.resize(160,120,30));s.foreground(true);if(warm)check(s.drawGl()&&s.runner.state()==BenchmarkRunner.Terminal.RUNNING);return s;
    }
    static void valid(){
        Fake a=new Fake();BenchmarkSession s=setup(a,false);check(s.resize(159,120,30)&&s.resize(160,120,30));
        int n=0;while(!s.closing()&&n++<20)s.drawGl();
        check(s.runner.report()!=null&&s.runner.report().valid&&a.draws==1+PLAN.totalTicks&&a.moves==1&&a.firstDt==0&&a.postMoveDt==.02f);
        check(!s.closeWorker()&&a.abandons==0&&a.gen==1);check(s.releaseGl()&&a.gen==0&&s.closeWorker()&&a.sid==0);
    }
    static void cancellation()throws Exception{
        Fake a=new Fake();BenchmarkSession s=setup(a,true);s.foreground(false);int count=a.draws;check(!s.drawGl()&&a.draws==count&&s.runner.report()!=null&&!s.runner.report().valid);
        check(s.releaseGl()&&s.closeWorker());
        a=new Fake();s=setup(a,true);check(s.resize(160,120,30)&&!s.resize(161,120,30)&&s.closing()&&!s.runner.report().valid);check(s.releaseGl()&&s.closeWorker());
        a=new Fake();s=setup(a,true);check(!s.createGl()&&a.creates==1&&s.closing());check(!s.releaseGl()&&s.closeWorker()&&a.abandons==1); // actual new onSurfaceCreated evidence
        a=new Fake();a.failCreate=true;s=session(a);check(s.openWorker()==OK&&!s.createGl()&&s.closing()&&a.gen==1);check(!s.closeWorker()&&a.abandons==0);s.knownStopped();check(s.closeWorker()&&a.abandons==1);
        a=new Fake();s=session(a);s.cancel(BenchmarkRunner.Failure.INTERRUPTED);check(s.openWorker()==STALE_SESSION&&a.opens==0&&s.closeWorker()&&!s.runner.report().valid);
        Fake late=new Fake();late.openEntered=new CountDownLatch(1);late.openGo=new CountDownLatch(1);BenchmarkSession q=session(late);
        Thread opener=new Thread(q::openWorker);opener.start();late.openEntered.await();q.cancel(BenchmarkRunner.Failure.INTERRUPTED);check(!q.closeWorker());late.openGo.countDown();opener.join();
        check(q.closeWorker()&&late.sid==0&&late.creates==0&&!q.runner.report().valid);
        Fake inflight=new Fake();BenchmarkSession f=setup(inflight,true);inflight.blockFrame=true;inflight.frameEntered=new CountDownLatch(1);inflight.frameGo=new CountDownLatch(1);
        Thread draw=new Thread(f::drawGl);draw.start();inflight.frameEntered.await();f.cancel(BenchmarkRunner.Failure.INTERRUPTED);check(!f.closeWorker()&&!f.releaseGl());inflight.frameGo.countDown();draw.join();
        check(inflight.frames==2&&!f.runner.report().valid&&f.releaseGl()&&f.closeWorker());
    }
    static void setupDeadlines(){
        // Handler deliberately never runs; pre/post guards detect actual setup elapsed.
        TClock c=new TClock();Fake a=new Fake();BenchmarkSession s=new BenchmarkSession(a,PLAN,TARGET,c);
        c.advance(BenchmarkSession.SETUP_MAX_NS);check(s.openWorker()==STALE_SESSION&&a.opens==0&&s.runner.report().reason==BenchmarkRunner.Failure.DEADLINE&&s.closeWorker());
        c=new TClock();a=new Fake();s=new BenchmarkSession(a,PLAN,TARGET,c);TClock afterOpen=c;
        a.afterOpen=()->afterOpen.advance(BenchmarkSession.SETUP_MAX_NS);
        check(s.openWorker()==STALE_SESSION&&a.opens==1&&a.sid>0&&s.runner.report().reason==BenchmarkRunner.Failure.DEADLINE&&s.closeWorker()&&a.sid==0);
        c=new TClock();a=new Fake();s=new BenchmarkSession(a,PLAN,TARGET,c);check(s.openWorker()==OK);
        c.advance(BenchmarkSession.SETUP_MAX_NS);check(!s.createGl()&&a.creates==0&&s.runner.report().reason==BenchmarkRunner.Failure.DEADLINE&&s.closeWorker());
        c=new TClock();a=new Fake();s=new BenchmarkSession(a,PLAN,TARGET,c);check(s.openWorker()==OK);TClock delayedCreate=c;
        a.afterCreate=()->delayedCreate.advance(BenchmarkSession.SETUP_MAX_NS);
        check(!s.createGl()&&a.creates==1&&a.gen==1&&s.runner.report().reason==BenchmarkRunner.Failure.DEADLINE&&!s.closeWorker());
        check(s.releaseGl()&&s.closeWorker()&&a.sid==0);
        c=new TClock();a=new Fake();s=new BenchmarkSession(a,PLAN,TARGET,c);check(s.openWorker()==OK&&s.createGl()&&s.resize(160,120,30));s.foreground(true);
        c.advance(BenchmarkSession.SETUP_MAX_NS);check(!s.drawGl()&&a.draws==0&&s.runner.report().reason==BenchmarkRunner.Failure.DEADLINE&&s.releaseGl()&&s.closeWorker());
        c=new TClock();a=new Fake();s=new BenchmarkSession(a,PLAN,TARGET,c);check(s.openWorker()==OK&&s.createGl()&&s.resize(160,120,30));s.foreground(true);TClock delayedWarm=c;
        a.afterFrame=()->delayedWarm.advance(BenchmarkSession.SETUP_MAX_NS);
        check(!s.drawGl()&&a.draws==1&&s.runner.report().reason==BenchmarkRunner.Failure.DEADLINE&&s.runner.report().callbackTarget==-1&&s.runner.report().completedTicks==0&&!s.runner.report().valid);
        check(s.releaseGl()&&s.closeWorker()&&a.sid==0);
        c=new TClock();a=new Fake();s=new BenchmarkSession(a,PLAN,TARGET,c);c.set(1);check(s.openWorker()==STALE_SESSION&&a.opens==0&&s.runner.report().reason==BenchmarkRunner.Failure.CLOCK&&s.closeWorker());
        c=new TClock();c.set(-2);a=new Fake();s=new BenchmarkSession(a,PLAN,TARGET,c);check(s.closing()&&s.runner.report().reason==BenchmarkRunner.Failure.CLOCK&&s.closeWorker());
        // Setup native status failure has distinct truthful reason and no callback target.
        c=new TClock();a=new Fake();a.failCreate=true;s=new BenchmarkSession(a,PLAN,TARGET,c);check(s.openWorker()==OK&&!s.createGl()&&s.runner.report().reason==BenchmarkRunner.Failure.NATIVE_STATUS&&s.runner.report().callbackTarget==-1);check(s.releaseGl()&&s.closeWorker());
    }
    public static void main(String[] args)throws Exception{importGate();valid();cancellation();setupDeadlines();System.out.println("PASS "+checks+" bounded SAF bytes/one-use import/typed entry/exact benchmark session/dt/cancel/close assertions");}
}
