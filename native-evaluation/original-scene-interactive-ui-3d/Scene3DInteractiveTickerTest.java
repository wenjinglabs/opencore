// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import static io.opencore.voxelpreview.Scene3DInteractive.*;

final class Scene3DInteractiveTickerTest {
    static int checks;
    static void ok(boolean b,String why){checks++;if(!b)throw new AssertionError(why);}
    static final class Schedule implements Scene3DInteractiveTicker.Clock,Scene3DInteractiveTicker.Scheduler {
        long now,deadline;Runnable posted,last;int postCount,removeCount;boolean refuse,inline;
        public long now(){return now;}
        public boolean post(Runnable r,long ms){ok(posted==null&&ms>=0,"one queued callback");if(refuse)return false;posted=r;last=r;deadline=now+ms*1_000_000L;postCount++;if(inline){posted=null;r.run();}return true;}
        public void remove(Runnable r){removeCount++;if(posted==r)posted=null;}
        void runAt(long t){ok(posted!=null&&t>=deadline,"due one scheduled callback");now=t;Runnable r=posted;posted=null;r.run();}
    }
    static void ticker(){
        Schedule s=new Schedule();Scene3DInteractiveTest.Fake f=new Scene3DInteractiveTest.Fake();int[] factory={0},reports={0};
        Scene3DInteractiveTicker t=new Scene3DInteractiveTicker(s,s,target->{factory[0]++;return f;},()->reports[0]++);
        ok(!t.running()&&s.postCount==0&&f.actions.isEmpty(),"no automatic start");
        ok(t.start(Target.HZ60)&&t.running()&&factory[0]==1&&s.posted!=null&&f.actions.isEmpty(),"explicit selected target deferred async");
        ok(!t.start(Target.HZ30),"no duplicate start");s.runAt(0);ok(f.queued!=null&&s.posted!=null&&s.deadline>=16_666_666L,"first one chain, scheduled next deadline rounded up");
        s.runAt(500_000_000L);ok(f.actions.size()==1&&t.stats().missedPaceSlots>=29,"busy ticker never piles actions");f.drain();
        ok(t.move(0,1)&&t.look(.1f,.1f)&&t.jump(),"latest input before next frame");
        s.runAt(550_000_000L);ok(f.queued!=null,"next bounded chain");int before=f.actions.size();Runnable stale=s.posted;t.stop(Stop.LIFECYCLE);ok(!t.running()&&s.posted==null&&s.removeCount==1,"explicit stop removes exact callback");
        stale.run();f.drain();ok(f.actions.size()==before&&s.posted==null&&t.stats().stopped==Stop.LIFECYCLE,"stale runnable+late owner no next draw/swap");
        ok(!t.move(1,0)&&!t.look(0,0)&&!t.jump(),"no input while stopped");ok(reports[0]<=5,"bounded status reports no per-command spam");
        // A new factory/driver starts only explicitly after old busy cleared.
        Schedule w=new Schedule();Scene3DInteractiveTest.Fake f2=new Scene3DInteractiveTest.Fake();Scene3DInteractiveTicker t2=new Scene3DInteractiveTicker(w,w,target->f2,()->{});
        w.refuse=true;ok(!t2.start(Target.HZ30)&&!t2.running()&&f2.actions.isEmpty()&&f2.stops==1,"scheduler refused clean stop");
        w=new Schedule();Scene3DInteractiveTest.Fake f3=new Scene3DInteractiveTest.Fake();final Schedule inline=w;w.inline=true;t2=new Scene3DInteractiveTicker(inline,inline,target->f3,()->{});ok(!t2.start(Target.HZ30)&&!t2.running()&&f3.actions.isEmpty(),"inline scheduler fails closed");
        w=new Schedule();Scene3DInteractiveTest.Fake f4=new Scene3DInteractiveTest.Fake();t2=new Scene3DInteractiveTicker(w,w,target->f4,()->{});ok(t2.start(Target.HZ30),"explicit start clock test");w.now=-1;Runnable r=w.posted;w.posted=null;r.run();ok(!t2.running()&&f4.actions.isEmpty()&&t2.stats().stopped==Stop.CLOCK,"backwards clock no owner work");
        w=new Schedule();t2=new Scene3DInteractiveTicker(w,w,target->null,()->{});ok(!t2.start(Target.HZ30)&&w.posted==null,"factory refused exact owner no callback");
    }
    static final class Sink implements Scene3DTouchInput.Sink{
        float s,f,x,y;int moves,looks,jumps;public void move(float s,float f){this.s=s;this.f=f;moves++;}public void look(float x,float y){this.x=x;this.y=y;looks++;}public void jump(){jumps++;}
    }
    static void touch(){
        Sink sink=new Sink();Scene3DTouchInput t=new Scene3DTouchInput(sink);
        ok(!t.down(Scene3DTouchInput.FORWARD,1)&&!t.jump(),"inactive no input");
        t.active(true);ok(sink.s==0&&sink.f==0,"activation neutral");
        ok(t.down(Scene3DTouchInput.FORWARD,7)&&t.down(Scene3DTouchInput.RIGHT,8)&&sink.f==1&&sink.s==1,"diagonal simultaneous distinct pointer");
        ok(!t.down(Scene3DTouchInput.LEFT,7)&&!t.up(Scene3DTouchInput.RIGHT,7)&&sink.s==1,"wrong pointer no effect");
        ok(t.up(Scene3DTouchInput.RIGHT,8)&&sink.f==1&&sink.s==0,"release one preserves other");
        ok(t.down(Scene3DTouchInput.BACK,9)&&sink.f==0,"opposing direction neutral");t.cancel(Scene3DTouchInput.BACK);ok(sink.f==1,"cancel one preserves forward");
        ok(!t.beginLook(7,1,1)&&t.beginLook(11,1,1),"look pointer separate movement");
        ok(!t.drag(10,200,200,100,100)&&t.drag(11,1000,-500,100,100)&&sink.x==.5f&&sink.y==.5f,"look clipped finite bounded");
        ok(!t.drag(11,Float.NaN,0,100,100)&&!t.drag(11,1,1,0,100),"invalid measurement ignored");
        ok(!t.endLook(12)&&t.endLook(11)&&t.engaged(),"look release doesn't clear movement");
        ok(t.jump()&&sink.jumps==1,"one jump pulse to core");
        t.active(false);ok(!t.engaged()&&sink.s==0&&sink.f==0&&!t.jump(),"focus loss clears held input");
        t.active(true);ok(sink.s==0&&sink.f==0&&!t.up(Scene3DTouchInput.FORWARD,7),"new visit no residual old pointer");t.clear();ok(!t.engaged(),"clear all input");
    }
    public static void main(String[]args){ticker();touch();System.out.println("PASS interactive ticker/touch checks="+checks+"; one posted runnable, monotonic timing, cancellation, no backlog or stopped render, multi-pointer input; no Android window");}
}
