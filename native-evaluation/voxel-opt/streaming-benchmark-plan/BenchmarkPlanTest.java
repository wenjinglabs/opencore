package io.opencore.voxelpreview;

import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.CountDownLatch;
import static io.opencore.voxelpreview.StreamingNativeContract.*;

final class BenchmarkPlanTest {
    static int checks;
    static final BenchmarkPlan.RuntimeTarget TARGET=new BenchmarkPlan.RuntimeTarget("0.17.0",BenchmarkPlan.NATIVE_VARIANT,1);
    static final String IDLE="{\"action\":\"idle\",\"ticks\":3}";
    static final String WALK="{\"action\":\"walk\",\"ticks\":4,\"strafe_percent\":60,\"forward_percent\":80}";
    static final String LOOK="{\"action\":\"look\",\"ticks\":2,\"yaw_millirad\":25,\"pitch_millirad\":-15}";
    static final String EAST="{\"action\":\"shift\",\"ticks\":2,\"dx\":1,\"dz\":0,\"expect\":\"moved\"}";
    static final String WEST_REFUSED="{\"action\":\"shift\",\"ticks\":1,\"dx\":-1,\"dz\":0,\"expect\":\"refused\"}";
    static String teleport(int x,int z){return "{\"action\":\"teleport\",\"ticks\":2,\"center_x\":"+x+",\"center_z\":"+z+",\"expect\":\"moved\"}";}
    static String doc(String steps){return "{\"schema_version\":1,\"app_version\":\"0.17.0\",\"native_variant\":\"streaming_section_cache_gles3\",\"native_contract\":1,\"steps\":["+steps+"]}";}
    static byte[] ascii(String s){return s.getBytes(StandardCharsets.UTF_8);}
    static BenchmarkPlan plan(String steps){return BenchmarkPlan.parse(ascii(doc(steps)),TARGET);}
    static void check(boolean b){if(!b)throw new AssertionError("assertion "+checks);checks++;}
    static void invalid(String doc){invalid(ascii(doc));}
    static void invalid(byte[] bytes){try{BenchmarkPlan.parse(bytes,TARGET);throw new AssertionError("invalid parsed "+checks);}catch(BenchmarkPlan.Invalid expected){checks++;}}
    static void parser(){
        BenchmarkPlan good=plan(IDLE+","+WALK+","+LOOK+","+EAST+","+teleport(MAX_CENTER,-MAX_CENTER));
        check(good.size()==5&&good.totalTicks==13&&good.moveCount==2&&good.sha256.length()==64);
        check(good.step(1).strafe()==.6f&&good.step(1).forward()==.8f&&good.step(2).yaw()==.025f&&good.step(2).pitch()==-.015f);
        check(good.step(3).strafe()==0&&good.step(3).forward()==0&&good.step(3).yaw()==0&&good.step(3).pitch()==0);
        byte[] mutable=ascii(doc(IDLE));BenchmarkPlan retained=BenchmarkPlan.parse(mutable,TARGET);String hash=retained.sha256;Arrays.fill(mutable,(byte)0);
        check(retained.size()==1&&retained.step(0).ticks==3&&retained.sha256.equals(hash));
        check(BenchmarkPlan.parse(ascii(" \n"+doc(IDLE)+" "),TARGET).totalTicks==3);
        String reordered="{\"steps\":[{\"ticks\":3,\"action\":\"idle\"}],\"native_contract\":1,\"native_variant\":\"streaming_section_cache_gles3\",\"app_version\":\"0.17.0\",\"schema_version\":1}";
        BenchmarkPlan order=BenchmarkPlan.parse(ascii(reordered),TARGET);check(order.totalTicks==3&&!order.sha256.equals(hash));
        byte[] bounded=Arrays.copyOf(ascii(doc(IDLE)),BenchmarkPlan.MAX_BYTES);Arrays.fill(bounded,doc(IDLE).length(),bounded.length,(byte)' ');
        check(BenchmarkPlan.parse(bounded,TARGET).size()==1);invalid(Arrays.copyOf(bounded,bounded.length+1));
        invalid((byte[])null);invalid(new byte[0]);invalid(new byte[]{(byte)0xff});invalid(new byte[]{0});
        for(String x:new String[]{
            doc(IDLE).replace("\"schema_version\":1","\"schema_version\":2"),
            doc(IDLE).replace("0.17.0","0.18.0"),
            doc(IDLE).replace("streaming_section_cache_gles3","other"),
            doc(IDLE).replace("\"native_contract\":1","\"native_contract\":2"),
            doc(IDLE).replace("\"schema_version\":1","\"schema_version\":1,\"schema_version\":1"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":3,\"ticks\":3"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":3,\"url\":\"https://example.invalid\""),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":3,\"id\":\"A\""),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":3,\"file\":\"/data/world\""),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":3,\"code\":\"noop\""),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":true"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":\"3\""),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":0"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":-1"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":501"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":0003"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":-0"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":3.0"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":3e0"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":2147483648"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":-2147483649"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":9999999999999999999"),
            doc(IDLE).replace("\"ticks\":3","\"ticks\":[[3]]"),
            doc(IDLE).replace("idle","jump"),doc(IDLE).replace("idle","place"),doc(IDLE).replace("idle","i\\u0064le"),doc(IDLE).replace("idle","中文"),
            doc(IDLE)+doc(IDLE),doc(IDLE)+",",doc(IDLE).replace(":",":/*x*/"),
            doc(""),doc("null"),doc("[]"),doc("{}"),doc(IDLE+","),
            doc(WALK.replace("60","100")),doc(WALK.replace("60","0").replace("80","0")),
            doc(WALK.replace("60","-2147483648")),doc(LOOK.replace("25","51")),doc(LOOK.replace("-15","-51")),
            doc(EAST.replace("\"dz\":0","\"dz\":1")),doc(EAST.replace("\"dx\":1","\"dx\":0")),doc(EAST.replace("moved","anything")),
            doc(teleport(MAX_CENTER+1,0)),doc(teleport(0,Integer.MIN_VALUE))
        })invalid(x);
        String tick500=IDLE.replace("3","500");String max=String.join(",",Collections.nCopies(12,tick500));
        check(plan(max).totalTicks==6000);invalid(doc(max+","+IDLE));
        check(plan(String.join(",",Collections.nCopies(128,IDLE))).size()==128);invalid(doc(String.join(",",Collections.nCopies(129,IDLE))));
        check(plan(String.join(",",Collections.nCopies(32,EAST))).moveCount==32);invalid(doc(String.join(",",Collections.nCopies(33,EAST))));
        try{new BenchmarkPlan.RuntimeTarget("0.17.0","unknown",1);throw new AssertionError();}catch(BenchmarkPlan.Invalid expected){checks++;}
        Random rng=new Random(0x13AD);
        for(int i=0;i<20_000;i++){
            byte[] bytes=new byte[1+rng.nextInt(200)];rng.nextBytes(bytes);invalid(bytes);
        }
    }

    /** Fake actual native contract; validates real status vector parser, not engine behavior. */
    static final class Fake {
        long session=7,gen=0,rev=1,frames=0;int x=-1,z=-1,calls=0,moves=0,queries=0;
        double px=-7.5,py=(double)1.01f,pz=-7.5;float yaw=0,pitch=-.24f;boolean frameValid=false,refuse=false;
        long[] vector(){
            long[] v=new long[35];v[0]=1;v[1]=session;v[2]=gen;v[3]=rev;v[4]=1;v[6]=x;v[7]=z;v[8]=9;v[10]=73728;v[11]=81980;v[12]=5000;v[13]=frameValid?1:0;v[14]=frames;
            if(frameValid){v[15]=200;v[16]=80;v[18]=9;v[19]=9;v[21]=200*144;v[22]=200*144;v[24]=24576;v[25]=500;v[26]=9;}
            v[27]=Double.doubleToRawLongBits(px);v[28]=Double.doubleToRawLongBits(py);v[29]=Double.doubleToRawLongBits(pz);v[30]=Integer.toUnsignedLong(Float.floatToRawIntBits(yaw));v[31]=Integer.toUnsignedLong(Float.floatToRawIntBits(pitch));v[32]=584;v[33]=73728;v[34]=90172;return v;
        }
        Info info(){queries++;Info d=checked(vector(),session);if(d==null)throw new AssertionError("fake info malformed");return d;}
        int frame(float dt,float strafe,float forward,float dy,float dp){
            calls++;px=Math.max(x*16.0-15.5,Math.min(x*16.0+31.5,px+strafe*dt));pz=Math.max(z*16.0-15.5,Math.min(z*16.0+31.5,pz+forward*dt));yaw=(float)Math.IEEEremainder(yaw+dy,2*Math.PI);pitch=Math.max(-1.5f,Math.min(1.5f,pitch+dp));
            frames++;frameValid=true;return OK;
        }
        int move(int a,int b,int mode){
            moves++;if(refuse){refuse=false;return MOVE_REFUSED;}
            if(mode==KEEP_POSE&&(px<a*16.0-16||px>=a*16.0+32||pz<b*16.0-16||pz>=b*16.0+32))return MOVE_REFUSED;
            x=a;z=b;if(mode==TELEPORT){px=x*16+8.5;pz=z*16+8.5;py=(double)1.01f;}rev++;frameValid=false;return OK;
        }
    }
    static final class Fixture {
        final BenchmarkPlan plan;final Fake fake=new Fake();final BenchmarkRunner runner;final BenchmarkRunner.Scope scope;final Info opened,warmed;
        long now=1_000_000,stepDelay=173;int nativeInvocations;
        Fixture(BenchmarkPlan plan){
            this.plan=plan;runner=new BenchmarkRunner(plan);opened=fake.info();fake.gen=1;fake.frame(0,0,0,0,0);warmed=fake.info();scope=new BenchmarkRunner.Scope(fake.session,fake.gen,160,120,30);
            check(runner.start(scope,TARGET,opened,warmed,now)&&runner.report()==null);
        }
        long prepare(){long token=runner.prepare(scope,now+=stepDelay);check(token>0);return token;}
        void next(){
            long token=prepare();BenchmarkRunner.Phase phase=runner.phase(token);BenchmarkPlan.Step s=runner.instruction(token);check(s!=null&&phase!=null);
            Info fresh=phase==BenchmarkRunner.Phase.MOVE?fake.info():null;check(runner.authorize(scope,token,fresh,now+=stepDelay));nativeInvocations++;
            if(phase==BenchmarkRunner.Phase.MOVE){
                if(s.expected==BenchmarkPlan.Expected.REFUSED)fake.refuse=true;
                int code=fake.move(runner.moveX(token),runner.moveZ(token),runner.moveMode(token));
                check(runner.completeMove(scope,token,code,fake.info(),now+=stepDelay));
            }else if(phase==BenchmarkRunner.Phase.FRAME){
                int code=fake.frame(BenchmarkRunner.FIXED_DT,s.strafe(),s.forward(),s.yaw(),s.pitch());check(runner.completeFrame(scope,token,code,now+=stepDelay));
            }else check(runner.completeVerify(scope,token,fake.info(),now+=stepDelay));
        }
        BenchmarkRunner.Report finish(){
            while(runner.state()==BenchmarkRunner.Terminal.RUNNING)next();
            BenchmarkRunner.Report result=runner.report();
            check(result!=null&&result.valid&&runner.state()==BenchmarkRunner.Terminal.PASS&&result.completedTicks==plan.totalTicks&&result.verifiedSteps==plan.size()&&result.resultCount()==plan.size());
            check(fake.calls==1+plan.totalTicks&&fake.moves==plan.moveCount&&fake.queries==2+plan.size()+2*plan.moveCount);
            long total=0;int ticks=0,moves=0;
            for(int i=0;i<result.resultCount();i++){BenchmarkRunner.StepResult s=result.result(i);check(s.index==i&&s.ticks==plan.step(i).ticks&&s.nativeFrameCalls==s.ticks&&s.nativeMoveCalls==(plan.step(i).windowAction()?1:0));check(s.stepWallNs>=s.frameDispatchWallNs+s.moveDispatchWallNs+s.verifyDispatchWallNs&&s.frameDispatchWallNs>0&&s.verifyDispatchWallNs>0);total+=s.stepWallNs;ticks+=s.ticks;moves+=s.nativeMoveCalls;}
            check(total==result.elapsedWallNs&&ticks==plan.totalTicks&&moves==plan.moveCount&&result.elapsedWallNs<=BenchmarkRunner.MAX_WALL_NS);
            return result;
        }
        void invalid(BenchmarkRunner.Failure reason){
            BenchmarkRunner.Report r=runner.report();check(runner.state()==BenchmarkRunner.Terminal.INVALID&&r!=null&&!r.valid&&r.reason==reason&&r.resultCount()==0&&r.elapsedWallNs==0);
            String json=BenchmarkReport.json(r);check(!json.contains("elapsed_wall_ns")&&!json.contains("\"steps\"")&&!json.contains("dispatch_wall_ns")&&json.contains("\"report_valid\": false"));
            check(runner.prepare(scope,now+100)==0);
        }
    }
    static void validReplay(){
        BenchmarkPlan p=plan(IDLE+","+WALK+","+LOOK+","+EAST+","+WEST_REFUSED+","+teleport(MAX_CENTER,-MAX_CENTER));
        Fixture a=new Fixture(p),b=new Fixture(p);b.stepDelay=12345;
        BenchmarkRunner.Report ra=a.finish(),rb=b.finish();check(rb.elapsedWallNs>ra.elapsedWallNs&&a.fake.frames==b.fake.frames&&a.fake.rev==b.fake.rev&&a.fake.x==b.fake.x&&a.fake.z==b.fake.z);
        check(Double.doubleToRawLongBits(a.fake.px)==Double.doubleToRawLongBits(b.fake.px)&&Double.doubleToRawLongBits(a.fake.pz)==Double.doubleToRawLongBits(b.fake.pz)&&Float.floatToRawIntBits(a.fake.yaw)==Float.floatToRawIntBits(b.fake.yaw)&&Float.floatToRawIntBits(a.fake.pitch)==Float.floatToRawIntBits(b.fake.pitch));
        check(ra.result(3).moveStatus==OK&&ra.result(4).moveStatus==MOVE_REFUSED&&ra.result(5).moveStatus==OK);
        check(BenchmarkReport.json(ra).contains("\"status\": \"pass\"")&&!BenchmarkReport.json(ra).contains("position"));
        check(!a.runner.start(a.scope,TARGET,a.opened,a.warmed,a.now)&&a.runner.prepare(a.scope,a.now)==0);
        String tick500=IDLE.replace("3","500");Fixture max=new Fixture(plan(String.join(",",Collections.nCopies(12,tick500))));max.finish();
    }
    static void startFaults(){
        BenchmarkPlan p=plan(IDLE);Fixture f=new Fixture(p);
        BenchmarkRunner r=new BenchmarkRunner(p);check(!r.start(f.scope,new BenchmarkPlan.RuntimeTarget("0.18.0",BenchmarkPlan.NATIVE_VARIANT,1),f.opened,f.warmed,0)&&r.reason()==BenchmarkRunner.Failure.START_PROOF);
        r=new BenchmarkRunner(p);check(!r.start(new BenchmarkRunner.Scope(8,1,160,120,0),TARGET,f.opened,f.warmed,0)&&r.reason()==BenchmarkRunner.Failure.START_PROOF);
        f.fake.frame(0,0,0,0,0);r=new BenchmarkRunner(p);check(!r.start(f.scope,TARGET,f.opened,f.fake.info(),0)&&r.reason()==BenchmarkRunner.Failure.START_PROOF);
        r=new BenchmarkRunner(p);check(!r.start(f.scope,TARGET,f.opened,f.warmed,-1)&&r.reason()==BenchmarkRunner.Failure.CLOCK);
        Fake wrong=new Fake();wrong.px+=.25;Info pre=wrong.info();wrong.gen=1;wrong.frame(0,0,0,0,0);
        r=new BenchmarkRunner(p);check(!r.start(f.scope,TARGET,pre,wrong.info(),0)&&r.reason()==BenchmarkRunner.Failure.START_PROOF);
        wrong=new Fake();wrong.yaw=.1f;pre=wrong.info();wrong.gen=1;wrong.frame(0,0,0,0,0);
        r=new BenchmarkRunner(p);check(!r.start(f.scope,TARGET,pre,wrong.info(),0)&&r.reason()==BenchmarkRunner.Failure.START_PROOF);
    }
    static void lifecycle(){
        Fixture f=new Fixture(plan(IDLE));long token=f.prepare();BenchmarkRunner.Scope other=new BenchmarkRunner.Scope(f.scope.session,f.scope.generation,f.scope.width,f.scope.height,f.scope.callbackTarget);
        f.runner.scopeChanged(other);check(!f.runner.authorize(f.scope,token,null,f.now+1)&&f.nativeInvocations==0);f.invalid(BenchmarkRunner.Failure.INTERRUPTED);
        f=new Fixture(plan(IDLE));token=f.prepare();check(f.runner.authorize(f.scope,token,null,f.now+1));f.runner.cancel(f.scope);
        f.fake.frame(BenchmarkRunner.FIXED_DT,0,0,0,0);check(!f.runner.completeFrame(f.scope,token,OK,f.now+2));f.invalid(BenchmarkRunner.Failure.INTERRUPTED);
        for(int i=0;i<3;i++){
            f=new Fixture(plan(IDLE));token=f.prepare();check(f.runner.authorize(f.scope,token,null,f.now+1));
            // Even same numeric session/generation with changed size/pacing is different Scope.
            other=new BenchmarkRunner.Scope(f.scope.session,f.scope.generation+(i==0?1:0),f.scope.width+(i==1?1:0),f.scope.height,i==2?60:30);
            check(!f.runner.completeFrame(other,token,OK,f.now+2));f.invalid(BenchmarkRunner.Failure.INTERRUPTED);
        }
        f=new Fixture(plan(IDLE));token=f.prepare();check(f.runner.authorize(f.scope,token,null,f.now+1));
        check(!f.runner.completeFrame(f.scope,token+1,OK,f.now+2));f.invalid(BenchmarkRunner.Failure.RECEIPT);
        f=new Fixture(plan(IDLE));token=f.prepare();check(!f.runner.authorize(f.scope,token,null,f.now-1));f.invalid(BenchmarkRunner.Failure.CLOCK);
        f=new Fixture(plan(IDLE));token=f.prepare();check(f.runner.authorize(f.scope,token,null,f.now));
        check(!f.runner.completeFrame(f.scope,token,OK,f.now));f.invalid(BenchmarkRunner.Failure.CLOCK);
        f=new Fixture(plan(IDLE));token=f.prepare();check(f.runner.authorize(f.scope,token,null,f.now+1));
        check(!f.runner.completeFrame(f.scope,token,OK,1_000_000+BenchmarkRunner.MAX_WALL_NS+1));f.invalid(BenchmarkRunner.Failure.DEADLINE);
        f=new Fixture(plan(IDLE));token=f.prepare();f.runner.watchdog(1_000_000+BenchmarkRunner.MAX_WALL_NS);check(!f.runner.authorize(f.scope,token,null,1_000_000+BenchmarkRunner.MAX_WALL_NS));f.invalid(BenchmarkRunner.Failure.DEADLINE);
        f=new Fixture(plan(IDLE));token=f.prepare();f.runner.watchdog(1_000_000); // stale cross-thread tick ignored
        check(f.runner.authorize(f.scope,token,null,f.now+1));check(!f.runner.completeFrame(f.scope,token,GL_FAILURE,f.now+2));f.invalid(BenchmarkRunner.Failure.NATIVE_STATUS);
        f=new Fixture(plan(IDLE));f.next();check(f.runner.report()==null&&f.runner.state()==BenchmarkRunner.Terminal.RUNNING);f.runner.cancel(f.scope);f.invalid(BenchmarkRunner.Failure.INTERRUPTED);
        // Prior completed step does not export its partial timings when later step fails.
        f=new Fixture(plan(IDLE+","+IDLE));for(int i=0;i<4;i++)f.next();token=f.prepare();check(f.runner.authorize(f.scope,token,null,f.now+1));check(!f.runner.completeFrame(f.scope,token,GL_FAILURE,f.now+2));f.invalid(BenchmarkRunner.Failure.NATIVE_STATUS);check(f.runner.report().verifiedSteps==1);
        // False native OK without actual cumulative count is rejected by actual end-of-step proof.
        f=new Fixture(plan(IDLE));for(int i=0;i<3;i++){token=f.prepare();check(f.runner.authorize(f.scope,token,null,f.now+1));check(f.runner.completeFrame(f.scope,token,OK,f.now+=2));}
        token=f.prepare();check(f.runner.authorize(f.scope,token,null,f.now+1));check(!f.runner.completeVerify(f.scope,token,f.fake.info(),f.now+2));f.invalid(BenchmarkRunner.Failure.STATE_PROOF);
    }
    static void moveFaults(){
        Fixture f=new Fixture(plan(EAST));long token=f.prepare();Info before=f.fake.info();check(f.runner.authorize(f.scope,token,before,f.now+1));
        f.fake.refuse=true;check(!f.runner.completeMove(f.scope,token,f.fake.move(0,-1,KEEP_POSE),f.fake.info(),f.now+2));f.invalid(BenchmarkRunner.Failure.NATIVE_STATUS);
        f=new Fixture(plan(WEST_REFUSED));token=f.prepare();before=f.fake.info();check(f.runner.authorize(f.scope,token,before,f.now+1));
        check(!f.runner.completeMove(f.scope,token,f.fake.move(-2,-1,KEEP_POSE),f.fake.info(),f.now+2));f.invalid(BenchmarkRunner.Failure.NATIVE_STATUS);
        f=new Fixture(plan(EAST));token=f.prepare();check(f.runner.authorize(f.scope,token,f.fake.info(),f.now+1));int status=f.fake.move(0,-1,KEEP_POSE);f.fake.px+=1;
        check(!f.runner.completeMove(f.scope,token,status,f.fake.info(),f.now+2));f.invalid(BenchmarkRunner.Failure.STATE_PROOF);
        f=new Fixture(plan(EAST));token=f.prepare();check(f.runner.authorize(f.scope,token,f.fake.info(),f.now+1));status=f.fake.move(0,-1,KEEP_POSE);f.fake.rev++;
        check(!f.runner.completeMove(f.scope,token,status,f.fake.info(),f.now+2));f.invalid(BenchmarkRunner.Failure.STATE_PROOF);
        f=new Fixture(plan(WEST_REFUSED));token=f.prepare();check(f.runner.authorize(f.scope,token,f.fake.info(),f.now+1));f.fake.px+=.25;
        check(!f.runner.completeMove(f.scope,token,MOVE_REFUSED,f.fake.info(),f.now+2));f.invalid(BenchmarkRunner.Failure.STATE_PROOF);
        f=new Fixture(plan(teleport(MAX_CENTER,0)+","+EAST));for(int i=0;i<4;i++)f.next();check(f.runner.prepare(f.scope,f.now+1)==0&&f.fake.moves==1);f.invalid(BenchmarkRunner.Failure.TARGET_BOUND);
        f=new Fixture(plan(teleport(5,5)));token=f.prepare();check(f.runner.authorize(f.scope,token,f.fake.info(),f.now+1));status=f.fake.move(5,5,TELEPORT);f.fake.px+=.25;
        check(!f.runner.completeMove(f.scope,token,status,f.fake.info(),f.now+2));f.invalid(BenchmarkRunner.Failure.STATE_PROOF);
        f=new Fixture(plan(EAST));token=f.prepare();f.fake.px+=.1;check(!f.runner.authorize(f.scope,token,f.fake.info(),f.now+1));f.invalid(BenchmarkRunner.Failure.STATE_PROOF);
        // Move authorization must query unsampled current actual pose and count.
        f=new Fixture(plan(WALK+","+EAST));for(int i=0;i<5;i++)f.next();token=f.prepare();check(!f.runner.authorize(f.scope,token,f.warmed,f.now+1));f.invalid(BenchmarkRunner.Failure.STATE_PROOF);
    }
    static void random(){
        Random rng=new Random(0x5151);
        for(int run=0;run<400;run++){
            StringBuilder b=new StringBuilder();int n=1+rng.nextInt(20);
            for(int i=0;i<n;i++){
                if(i!=0)b.append(',');
                switch(rng.nextInt(5)){case 0:b.append(IDLE);break;case 1:b.append(WALK);break;case 2:b.append(LOOK);break;case 3:b.append(WEST_REFUSED);break;default:b.append(teleport(rng.nextInt(31)-15,rng.nextInt(31)-15));}
            }
            Fixture f=new Fixture(plan(b.toString()));f.stepDelay=1+rng.nextInt(50_000);f.finish();
        }
    }
    static void races()throws InterruptedException{
        for(int i=0;i<200;i++){
            Fixture f=new Fixture(plan(IDLE));long token=f.prepare();CountDownLatch start=new CountDownLatch(1);boolean[] dispatched={false};
            Thread a=new Thread(()->{try{start.await();dispatched[0]=f.runner.authorize(f.scope,token,null,f.now+1);}catch(InterruptedException e){throw new RuntimeException(e);}});
            Thread b=new Thread(()->{try{start.await();f.runner.cancel(f.scope);}catch(InterruptedException e){throw new RuntimeException(e);}});
            a.start();b.start();start.countDown();a.join();b.join();
            check(!f.runner.completeFrame(f.scope,token,OK,f.now+2));f.invalid(BenchmarkRunner.Failure.INTERRUPTED);
        }
    }
    public static void main(String[] args)throws Exception{
        if(args.length==1){
            Fixture f=new Fixture(plan(IDLE+","+EAST));
            if(args[0].equals("valid"))System.out.print(BenchmarkReport.json(f.finish()));
            else {f.next();f.runner.cancel(f.scope);System.out.print(BenchmarkReport.json(f.runner.report()));}
            return;
        }
        parser();validReplay();startFaults();lifecycle();moveFaults();random();races();
        System.out.println("PASS "+checks+" strict manifest/replay/clock/ownership/expected-status/terminal assertions");
    }
}
