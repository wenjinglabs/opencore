// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.FiniteScene3DRoute.*;
import static io.opencore.voxelpreview.FiniteScene3DManualSession.Action;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.FiniteScene3DInfoTest.*;

final class FiniteScene3DManualSessionTest{
 static int checks;
 static void ok(boolean x,String why){checks++;if(!x)throw new AssertionError(why+" @"+checks);}
 static final class FakeBackend implements Backend<Object>{
  static final class H implements EglHandle{}
  H active;public Creation create(Object surface,Size size){return Creation.ready(active=new H());}
  public boolean current(EglHandle h,Object s,Size z){return active!=null&&h==active;}
  public Teardown destroy(EglHandle h){if(h!=active)return Teardown.failed("wrong fake");active=null;return Teardown.proved();}
 }
 static final class Fake implements FiniteScene3DExecution.NativeCalls{
  long[] state;volatile int opens,crafts;boolean bad;
  public long invoke(Command c){
   switch(c.kind){
    case OPEN:opens++;state=finite(EditableScene3DInfoTest.base(0));return 11;
    case ATTACH:state=finite(EditableScene3DInfoTest.renderer(0));state[2]=state[3]=c.generation();return 0;
    case ACQUIRE:state[113]=state[114]=1;state[115]=160;state[116]=120;state[117]=17;return 1;
    case DRAW:state=state.clone();state[54]=state[55]=state[108]=1;state[56]=++state[67];state[57]=state[4];state[58]=state[5];state[59]=state[6];state[60]=1;
      state[61]=state[62]=state[64]=18;state[65]=432;state[66]++;state[69]++;state[70]++;state[74]=FiniteScene3DInfo.SCRATCH;state[119]=state[152]=0;return 0;
    case PRESENT:state=state.clone();state[118]=state[119]=state[152]=1;state[120]=++state[130];state[121]=1;state[122]=state[56];state[123]=state[4];state[124]=state[5];state[125]=state[6];state[126]=153600;state[127]++;state[128]++;state[129]++;return 0;
    case CRAFT:crafts++;state=action(state,3,0);if(bad)state[249]=0;return 0;
    case RETIRE:state[108]=state[152]=0;Arrays.fill(state,113,132,0);return 0;
    case RELEASE:case CONTEXT_LOST:state=EditableScene3DInfoTest.retired(state);return 0;
    case CLOSE:state=null;return 0;
    default:throw new AssertionError("unexpected "+c.kind);
   }
  }
  public long[] info(long s){return state==null?null:state.clone();}
 }
 static void pump(FiniteScene3DManualSession<Object> s,FiniteScene3DManualSession.Visit v,BlockingQueue<Runnable> q)throws Exception{
  long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(10);
  while(s.pending(v)&&System.nanoTime()<end){Runnable r=q.poll(25,TimeUnit.MILLISECONDS);if(r!=null)r.run();}
  ok(!s.pending(v),"exact pending completion");
 }
 static void act(FiniteScene3DManualSession<Object> s,FiniteScene3DManualSession.Visit v,BlockingQueue<Runnable> q,Action action)throws Exception{
  ok(s.command(v,action),"explicit "+action.kind);pump(s,v,q);
 }
 public static void main(String[] args)throws Exception{
  StreamingEntryGate gate=new StreamingEntryGate();FiniteScene3DEntryHandoff handoff=new FiniteScene3DEntryHandoff(gate);
  for(StreamingEntryGate.Mode mode:StreamingEntryGate.Mode.values())if(mode!=StreamingEntryGate.Mode.FINITE3D){
    var other=gate.offer(mode);ok(other!=null&&gate.claim(mode)==other&&handoff.offer(false)==null,"shared mode busy");ok(gate.finish(other),"old mode exact release");
  }
  ok(handoff.offer(false)!=null,"finite explicit offer");var unbound=handoff.claim();ok(unbound!=null&&handoff.abandonUnbound(unbound)&&!gate.busy(),"never bound offer can be abandoned");
  ok(handoff.offer(false)!=null,"new exact offer");var entry=handoff.claim();ok(entry!=null&&entry!=unbound,"fresh exact entry");
  ExecutorService cpu=Executors.newSingleThreadExecutor();BlockingQueue<Runnable> q=new LinkedBlockingQueue<>();
  EglOwnerLoop<Object> loop=new EglOwnerLoop<>(new FakeBackend(),1);Fake api=new Fake();
  try{
    Thread worker=cpu.submit(Thread::currentThread).get(10,TimeUnit.SECONDS);
    var s=new FiniteScene3DManualSession<>(handoff,entry,worker,api,loop,q::add,cpu,()->{});
    ok(!handoff.abandonUnbound(entry)&&!handoff.releaseParked(entry,s),"bound cannot be abandoned by entry flag");
    try{new FiniteScene3DManualSession<>(handoff,entry,worker,api,loop,q::add,cpu,()->{});throw new AssertionError("duplicate");}catch(IllegalStateException expected){ok(true,"one bound process");}
    var v=s.claim(()->{});s.foreground(v,true);
    ok(!handoff.detach(entry,s)&&!s.command(v,Action.craft()),"active visit cannot release or craft");
    ok(s.open(v,new Open(true,-193721,-101,-2,99,8.2f,16.001f,12.2f,0)),"explicit finite open");pump(s,v,q);
    ok(api.opens==1&&s.snapshot(v).slate()==8,"actual fake initial one grant");
    var lease=loop.availableSurface(new Object(),new Size(160,120));
    ok(s.attach(v,lease),"explicit same GL");pump(s,v,q);act(s,v,q,Action.simple(Kind.ACQUIRE));
    act(s,v,q,Action.simple(Kind.DRAW));ok(!s.command(v,Action.craft()),"draw alone no craft");
    act(s,v,q,Action.simple(Kind.PRESENT));act(s,v,q,Action.craft());ok(api.crafts==1&&s.snapshot(v).amber()==1&&s.snapshot(v).live()==2&&s.snapshot(v).deltaRevision()==1&&!s.canEdit(v)&&!s.command(v,Action.craft()),"one successful exact fake craft");
    act(s,v,q,Action.simple(Kind.DRAW));act(s,v,q,Action.simple(Kind.PRESENT));api.bad=true;
    act(s,v,q,Action.craft());
    ok(api.crafts==2&&s.blocked(v)&&!s.canEdit(v)&&!s.command(v,Action.simple(Kind.SAVE))&&!s.command(v,Action.simple(Kind.CLOSE)),"malformed actual returned stock receipt quarantines; no fake success/retry");
    s.foreground(v,false);Retirement proof=loop.revokeAndDrain(lease);s.onRetired(lease,proof);
    ok(s.detach(v)&&handoff.detach(entry,s)&&!s.cleanNoLease()&&gate.busy()&&!handoff.releaseParked(entry,s)&&gate.offer(StreamingEntryGate.Mode.EDITABLE3D)==null,"unknown authority remains same process lease");
  }finally{cpu.shutdownNow();if(loop.canDispose())loop.shutdownClean(3000);}
  System.out.println("PASS "+checks+" F256 synthetic exact gate/bound process, actions and hostile malformed known-result quarantine");
 }
}
