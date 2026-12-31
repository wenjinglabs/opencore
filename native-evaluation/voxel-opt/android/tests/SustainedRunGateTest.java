package io.opencore.voxelpreview;

import java.util.concurrent.CountDownLatch;
import io.opencore.voxelpreview.SustainedTiming.*;

/** Actual process gate: deterministic stale-token cases and terminal vs interruption races. */
final class SustainedRunGateTest {
    static int checks;
    static void check(boolean b){if(!b)throw new AssertionError("gate "+checks);checks++;}
    static final long START=3_000_000_000L,END=START+30*SustainedTiming.SECOND;
    static final Scope SCOPE=new Scope(Storage.LEGACY_VXL1,Renderer.ORIGINAL_BASELINE,960,720,30);
    static final class Active {
        final SustainedRunGate gate;final Object owner=new Object();final SustainedRunGate.Token token;
        final Result result;
        Active(SustainedRunGate gate){
            this.gate=gate;token=gate.arm(owner,30,false,0,30,false,1);check(token!=null&&gate.dispatch(token));
            SustainedTiming timing=new SustainedTiming();check(timing.start(START,17,SCOPE,30));
            check(gate.activate(token,START,17,SCOPE,timing.runIdentity()));
            for(int i=0;i<100;i++)timing.successfulCallback(START+i*100_000_000L,17,i%4==3,1_000,-1);
            timing.stop(END,17);result=timing.result();check(result.valid);
        }
    }
    public static void main(String[] args)throws Exception{
        SustainedRunGate gate=new SustainedRunGate();Object owner=new Object();
        check(gate.arm(owner,30,false,5,30,false,1)==null&&gate.arm(owner,30,false,1,30,true,1)==null);
        SustainedRunGate.Token finite=gate.arm(owner,30,false,4,30,false,1);check(finite!=null&&gate.dispatch(finite));
        check(!gate.activate(finite,START,17,SCOPE,new Object()));
        Scope finiteScope=new Scope(Storage.FINITE_NWP1,Renderer.FINITE_BASELINE,960,720,30);
        check(gate.activate(finite,START,17,finiteScope,new Object()));Result abandonedFinite=gate.reserveAbandon(finite,START+1);check(gate.publish(finite,abandonedFinite,null));
        SustainedRunGate.Token old=gate.arm(owner,60,true,1,60,false,1);check(old!=null);
        check(gate.interrupt(owner,START,Reason.FOCUS_LOST,false)==null&&gate.current()==old); // modal focus recovery
        check(gate.dispatch(old));gate.interrupt(owner,START,Reason.FOCUS_LOST,false);check(gate.current()==null&&old.phase==SustainedRunGate.Phase.CANCELLED);
        Active a=new Active(gate);check(!gate.cancelStart(old)&&gate.reserveAbandon(old,END)==null&&gate.interrupt(old,END,Reason.FOCUS_LOST,true)==null&&gate.current()==a.token);
        Result invalid=gate.reserveTerminal(a.token,null,17,END);check(invalid!=null&&!invalid.valid&&invalid.reason==Reason.INVALID_SAMPLE&&gate.publish(a.token,invalid,null));
        Active b=new Active(gate);Result aborted=gate.reserveAbandon(b.token,START+1);check(aborted!=null&&!aborted.valid&&gate.publish(b.token,aborted,null));
        Active c=new Active(gate);check(gate.reserveAbandon(b.token,END)==null&&gate.current()==c.token);
        invalid=gate.reserveTerminal(c.token,c.result,18,END);check(!invalid.valid&&invalid.reason==Reason.SCOPE_CHANGED&&gate.publish(c.token,invalid,null));
        int valid=0,interrupted=0;
        for(int i=0;i<1000;i++){
            Active x=new Active(new SustainedRunGate());CountDownLatch latch=new CountDownLatch(1);Result[] result=new Result[1];
            Thread finish=new Thread(()->{try{latch.await();}catch(Exception e){throw new RuntimeException(e);}result[0]=x.gate.reserveTerminal(x.token,x.result,17,END);});
            Thread interrupt=new Thread(()->{try{latch.await();}catch(Exception e){throw new RuntimeException(e);}x.gate.interrupt(x.owner,END-1,Reason.FOCUS_LOST,true);});
            finish.start();interrupt.start();latch.countDown();finish.join();interrupt.join();
            check(result[0]!=null);if(result[0].valid){valid++;check(result[0].reason==Reason.TARGET_REACHED);}else{interrupted++;check(result[0].reason==Reason.FOCUS_LOST&&result[0].wall==null);}
            check(x.gate.publish(x.token,result[0],null)&&x.gate.current()==null&&x.gate.latest().timing==result[0]&&!x.gate.publish(x.token,result[0],null));
        }
        System.out.println("PASS "+checks+" production gate assertions; terminal first="+valid+", interrupt first="+interrupted);
    }
}
