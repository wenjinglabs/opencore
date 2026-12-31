// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.*;
import java.util.function.Consumer;
import static io.opencore.voxelpreview.Scene3DInteractive.*;
import static io.opencore.voxelpreview.Scene3DRoute.*;
import static io.opencore.voxelpreview.Scene3DRoute.Kind.*;

final class Scene3DInteractiveTest {
    static int checks;
    static void ok(boolean cond,String m){checks++;if(!cond)throw new AssertionError(m);}
    static final class Fake implements Driver{
        State s;Action queued;Consumer<Receipt> callback,lastCallback;Receipt lastReceipt;int max,stops,presentAttempts;
        boolean refuse,failPresent,stale,inline;final List<Action> actions=new ArrayList<>();long[] pose=new long[9];
        Fake(){s=state(1,0,0,0,0,0,false,false);}
        private State state(long rev,long route,long front,long completed,long accepted,long source,boolean eligible,boolean swapCurrent){
            return new State(1,1,1,1,rev,route,front,completed,accepted,source,0,0,0,160,120,0,0,false,eligible,swapCurrent,pose);
        }
        public State current(){return stale?null:s;}
        public boolean submit(Action a,Consumer<Receipt> done){ok(queued==null,"single actual submitted fake action");if(refuse)return false;queued=a;callback=done;max=Math.max(max,1);actions.add(a);if(inline)complete();return true;}
        public void stop(){stops++;}
        void complete(){Action a=queued;Consumer<Receipt> done=callback;ok(a!=null&&done!=null,"one fake completion");queued=null;callback=null;long status=0;
            switch(a.kind){case DEFAULT_ACQUIRE:status=1;s=state(s.revision,1,s.front,s.completed,0,0,s.eligible,false);break;
              case LOOK:pose[3]+=Float.floatToIntBits(a.a);pose[4]+=Float.floatToIntBits(a.b);s=state(s.revision+1,s.route,s.front,s.completed,s.accepted,s.source,false,false);break;
              case STEP:case JUMP:ok(Float.floatToIntBits(a.a)==Float.floatToIntBits(STEP_SECONDS),"fixed dt bit exact");if(a.b!=0||a.c!=0||a.kind==JUMP){pose[0]+=Float.floatToIntBits(a.b);pose[1]+=Float.floatToIntBits(a.c);if(a.kind==JUMP)pose[2]++;}s=state(s.revision+1,s.route,s.front,s.completed,s.accepted,s.source,false,false);break;
              case DRAW:s=state(s.revision,s.route,s.completed+1,s.completed+1,s.accepted,s.source,true,false);break;
              case PRESENT_DEFAULT:presentAttempts++;if(failPresent)status=-13;else s=state(s.revision,s.route,s.front,s.completed,s.accepted+1,s.front,true,true);break;
              default:throw new AssertionError();}
            lastCallback=done;lastReceipt=new Receipt(a.kind,status,s);done.accept(lastReceipt);
        }
        void drain(){int n=0;while(queued!=null){complete();if(++n>8)throw new AssertionError("unbounded chain");}}
    }
    static Stats regular(Target target,boolean moving){
        Fake f=new Fake();Scene3DInteractive c=new Scene3DInteractive(f,target);ok(c.start(0),"explicit start");if(moving)ok(c.move(0,1),"movement");
        int hz=target.hz;
        for(int i=0;i<=hz;i++){c.tick(i*1_000_000_000L/hz);f.drain();}
        Stats s=c.stats();ok(c.running()&&s.simulationSteps==30&&s.maxInFlight==1&&f.max==1,"fixed sim 30 ticks in 1s");ok(s.acquires==1&&s.droppedSteps==0,"one acquire no backlog");
        if(moving)ok(s.accepted==31&&s.draws==31,"real visual change causes 30 new frames plus initial");
        else ok(s.accepted==1&&s.draws==1&&s.idleSameVisual==30&&!f.s.swapCurrent,"unchanged visual old accepted historical, physics still ticks");
        c.stop(Stop.USER);ok(!c.running()&&f.stops==1,"explicit stop");System.out.println("fake "+target+" motion="+moving+" fixedSteps="+s.simulationSteps+" accepted="+s.accepted+" sameVisualSkip="+s.idleSameVisual+" noWorkPace="+s.idleNoWork+" missed="+s.missedPaceSlots+" dropped="+s.droppedSteps);return s;
    }
    static void overload(){
        Fake f=new Fake();Scene3DInteractive c=new Scene3DInteractive(f,Target.HZ60);ok(c.start(0),"start overload");
        c.tick(0);ok(f.queued.kind==DEFAULT_ACQUIRE,"first exact typed route acquire");c.tick(500_000_000L);ok(c.stats().missedPaceSlots>=29&&f.actions.size()==1,"missed pace, no queue while in flight");f.drain();
        ok(c.move(.5f,1)&&c.look(.4f,.3f)&&c.look(.4f,.4f)&&c.jump()&&c.jump(),"bounded inputs");
        ok(!c.move(Float.NaN,0)&&!c.look(.6f,0),"invalid input rejected");
        c.tick(550_000_000L);f.drain();Stats s=c.stats();ok(s.simulationSteps==2&&s.droppedSteps>=14&&s.clampedLook==1&&s.coalescedJump==1&&s.rejectedInput==2,"bounded catchup/coalesce");
        int jumps=0,looks=0;for(Action a:f.actions){if(a.kind==JUMP)jumps++;if(a.kind==LOOK){looks++;ok(a.a==.5f&&a.b==.5f,"look saturation");}}
        ok(jumps==1&&looks==1&&s.maxInFlight==1,"one jump pulse, one look, one chain");System.out.println("fake overload missedPace="+s.missedPaceSlots+" late="+s.latePaceSlots+" maxLateNs="+s.maxLateNs+" droppedSteps="+s.droppedSteps+" completedSteps="+s.simulationSteps+" clampedLook="+s.clampedLook+" coalescedJump="+s.coalescedJump);
        c.tick(600_000_000L);ok(f.queued!=null,"pending typed control");int before=f.actions.size();c.stop(Stop.LIFECYCLE);f.drain();ok(f.actions.size()==before&&!c.running()&&c.stats().stopped==Stop.LIFECYCLE,"pause no next draw/present");
    }
    static void failures(){
        Fake f=new Fake();Scene3DInteractive c=new Scene3DInteractive(f,Target.HZ30);ok(c.start(1),"start");f.refuse=true;c.tick(1);ok(!c.running()&&c.stats().stopped==Stop.REFUSED&&f.actions.isEmpty(),"dispatch refused no retry");
        f=new Fake();c=new Scene3DInteractive(f,Target.HZ30);ok(c.start(0),"start failed presentation");f.failPresent=true;c.tick(0);f.drain();ok(!c.running()&&c.stats().accepted==0&&f.presentAttempts==1&&c.stats().stopped==Stop.REFUSED,"one negative actual status no accepted/no retry");
        f=new Fake();c=new Scene3DInteractive(f,Target.HZ30);ok(c.start(10),"start backward clock");c.tick(9);ok(c.stats().stopped==Stop.CLOCK&&f.actions.isEmpty(),"backward clock no work");
        f=new Fake();c=new Scene3DInteractive(f,Target.HZ30);ok(c.start(0),"start stale");c.tick(0);f.stale=true;f.complete();ok(c.stats().stopped==Stop.REFUSED&&f.actions.size()==1,"stale after actual execution no draw");
        f=new Fake();c=new Scene3DInteractive(f,Target.HZ30);ok(c.start(0),"start inline");f.inline=true;c.tick(0);ok(!c.running()&&c.stats().stopped==Stop.FAULT&&f.actions.size()==1,"inline callback contract fails closed");
        f=new Fake();c=new Scene3DInteractive(f,Target.HZ30);ok(c.start(0),"start duplicate");c.tick(0);f.complete();Consumer<Receipt> stale=f.lastCallback;Receipt old=f.lastReceipt;ok(f.queued.kind==DRAW,"next exact action");stale.accept(old);ok(!c.running()&&c.stats().stopped==Stop.FAULT,"duplicate receipt never advances new operation");f.drain();ok(f.presentAttempts==0,"no present after duplicate fault");
    }
    public static void main(String[]args){Stats a=regular(Target.HZ30,false),b=regular(Target.HZ60,false),d=regular(Target.HZ30,true),e=regular(Target.HZ60,true);ok(a.accepted==b.accepted&&d.accepted==e.accepted,"same sim/pose independent pacing");overload();failures();System.out.println("PASS controlled-clock interactive checks="+checks+"; fixed30Hz simulation both pacing caps, unchanged-pose skip, bounded catchup/input, single chain, fault/stale/timeout no retry; not FPS");}
}
