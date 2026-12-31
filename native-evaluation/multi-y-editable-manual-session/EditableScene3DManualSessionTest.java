// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;
import static io.opencore.voxelpreview.EditableScene3DManualSession.Action;
import static io.opencore.voxelpreview.EditableScene3DInfoTest.*;
import static io.opencore.voxelpreview.EglOwnerLoop.*;

/** UI coordinator, exact existing typed route and fake native/owner only. */
final class EditableScene3DManualSessionTest{
 static int checks;
 static void ok(boolean x,String why){checks++;if(!x)throw new AssertionError(why+" @"+checks);}
 static final Size SIZE=new Size(160,120);
 static final Open SPEC=new Open(true,-193721,-101,-2,99,8.2f,16.001f,12.2f,0);
 static void entry()throws Exception{
  StreamingEntryGate gate=new StreamingEntryGate();EditableScene3DEntryHandoff h=new EditableScene3DEntryHandoff(gate),foreign=new EditableScene3DEntryHandoff(gate);
  for(StreamingEntryGate.Mode mode:new StreamingEntryGate.Mode[]{StreamingEntryGate.Mode.ROAM,StreamingEntryGate.Mode.BENCHMARK,StreamingEntryGate.Mode.EDITABLE,StreamingEntryGate.Mode.SCENE3D}){
   StreamingEntryGate.Entry e=gate.offer(mode);ok(e!=null&&h.offer(false)==null&&h.claim()==null&&gate.claim(mode)==e&&h.offer(false)==null,"existing modes block distinct editable");ok(gate.finish(e),"old cleanup");
  }
  ok(h.offer(true)==null&&h.claim()==null,"no phantom resume");
  EditableScene3DEntryHandoff.Offer o=h.offer(false);ok(o!=null&&h.offer(false)==null&&foreign.offer(false)==null&&gate.claim(StreamingEntryGate.Mode.EDITABLE)==null,"distinct pending mode");
  foreign.cancel(o);ok(gate.busy(),"foreign cancel no effect");
  FutureTask<Boolean> wrong=new FutureTask<>(()->{h.cancel(o);return h.claim()==null;});new Thread(wrong).start();ok(wrong.get()&&gate.busy(),"off-main handoff denied");
  StreamingEntryGate.Entry e=h.claim();ok(e!=null&&h.claim()==null&&h.offer(true)==null&&gate.active(e),"one exact attach");
  ok(!h.detach(null,true)&&h.detach(e,false)&&h.canResume()&&!h.releaseParked(e,false),"park actual held world");
  ok(gate.offer(StreamingEntryGate.Mode.SCENE3D)==null&&h.offer(false)==null,"no old scene takeover");
  EditableScene3DEntryHandoff.Offer resume=h.offer(true);ok(resume!=null&&!h.releaseParked(e,true),"pending resume preserves lease");h.cancel(resume);ok(h.canResume(),"cancel resume no release");
  ok(h.offer(true)!=null&&h.claim()==e&&h.detach(e,true)&&!gate.busy(),"exact clean proof releases gate");
  ok(h.offer(false)!=null,"new explicit entry only after clean");h.cancelUnclaimed();ok(!gate.busy()&&!h.hasLease(),"unclaimed offer canceled");
 }
 static final class Native implements EditableScene3DExecution.NativeCalls {
  final EditableScene3DOwnerGlueFakeTest.NativeFake n=new EditableScene3DOwnerGlueFakeTest.NativeFake();
  boolean obstruct;long token;int discardYes,recoveryYes,prepareDiscard,prepareRecovery,canceled,closeAttempts;
  @Override public long invoke(Command c){
   switch(c.kind){
    case CLOSE:
     closeAttempts++;
     if(obstruct){long[] a=n.state.clone();a[209]=1;a[210]=1;a[211]=-21;a[212]=a[6];a[213]=a[133];a[214]=a[135];a[215]=a[5];a[216]=a[4];System.arraycopy(a,142,a,217,4);n.state=a;return -21;}
     return n.invoke(c);
    case PREPARE_DISCARD:{
     prepareDiscard++;long[] a=n.state.clone();a[182]=1;a[183]=++token;a[184]=a[6];a[185]=a[133];a[186]=a[135];a[187]=a[134];a[188]=a[139];a[189]=a[5];a[190]=a[4];n.state=a;return token;}
    case CONFIRM_DISCARD:
     if(c.confirmed){discardYes++;n.state=null;return 0;}
     canceled++;long[] d=n.state.clone();Arrays.fill(d,182,191,0);n.state=d;return -22;
    case PREPARE_RECOVERY:{
     prepareRecovery++;long[] r=n.state.clone();r[221]=1;r[222]=++token;r[223]=r[210];n.state=r;return token;}
    case CONFIRM_RECOVERY:
     if(c.confirmed){recoveryYes++;obstruct=false;n.state=base(0);return -25;}
     canceled++;long[] r=n.state.clone();Arrays.fill(r,221,224,0);n.state=r;return -22;
    default:return n.invoke(c);
   }
  }
  @Override public long[] info(long exact){return n.info(exact);}
 }
 static final class Fixture implements AutoCloseable {
  final ExecutorService cpu=Executors.newSingleThreadExecutor();final BlockingQueue<Runnable> main=new LinkedBlockingQueue<>();
  final Thread worker;
  final Native api=new Native();final EditableScene3DOwnerGlueFakeTest.BackendFake backend=new EditableScene3DOwnerGlueFakeTest.BackendFake();
  final EglOwnerLoop<Object> loop=new EglOwnerLoop<>(backend,2);final EditableScene3DManualSession<Object> session;
  EditableScene3DManualSession.Visit v;SurfaceLease<Object> lease;int refresh;
  Fixture()throws Exception{worker=cpu.submit(Thread::currentThread).get(10,TimeUnit.SECONDS);session=new EditableScene3DManualSession<>(worker,api,loop,main::add,cpu,()->{});claim();}
  void claim(){v=session.claim(()->refresh++);ok(v!=null&&session.claim(()->{})==null,"one visit");session.foreground(v,true);}
  void pump()throws Exception{
   long until=System.nanoTime()+TimeUnit.SECONDS.toNanos(10);
   while(session.pending(v)&&System.nanoTime()<until){Runnable r=main.poll(20,TimeUnit.MILLISECONDS);if(r!=null)r.run();}
   ok(!session.pending(v),"main delivery settled");
  }
  Runnable held()throws Exception{Runnable r=main.poll(10,TimeUnit.SECONDS);ok(r!=null,"actual worker posted asynchronous main callback");return r;}
  void open()throws Exception{
   ok(!session.hasCpu(v)&&session.canOpen(v)&&api.n.opens==0,"no auto open");ok(session.open(v,SPEC)&&!session.open(v,SPEC),"one explicit open");pump();ok(session.hasCpu(v)&&api.n.opens==1&&!session.blocked(v),"exact open");
  }
  void doAction(Action a)throws Exception{ok(session.command(v,a),"queue "+a.kind);pump();}
  void attach()throws Exception{
   lease=loop.availableSurface(new Object(),SIZE);ok(lease!=null&&session.canAttach(v,lease)&&session.attach(v,lease),"explicit attach");pump();ok(session.currentGl(v),"exact current owner");doAction(Action.simple(Kind.ACQUIRE));
  }
  void dirty()throws Exception{
   ok(!session.command(v,Action.edit(1))&&!session.command(v,Action.simple(Kind.PRESENT)),"no edit/present before draw");
   doAction(Action.simple(Kind.DRAW));ok(session.drawReady(v)&&!session.canEdit(v),"fresh offscreen only");doAction(Action.simple(Kind.PRESENT));ok(session.canEdit(v),"explicit fresh accepted edit");
   doAction(Action.edit(1));ok(session.snapshot(v).dirty()&&!session.canEdit(v)&&!session.command(v,Action.edit(1)),"one attempt consumes edit eligibility");
   ok(!session.command(v,Action.shift(1,0,0))&&!session.command(v,Action.simple(Kind.SAVE)),"dirty shift and active disk refusal");
  }
  Retirement drain(){session.onRevoking(lease);Retirement p=loop.revokeAndDrain(lease);session.onRetired(lease,p);return p;}
  void closeClean()throws Exception{doAction(Action.simple(Kind.CLOSE));ok(!session.hasCpu(v),"exact clean close");session.foreground(v,false);ok(session.detach(v)&&session.cleanNoLease(),"exact release proof");}
  @Override public void close(){cpu.shutdownNow();if(loop.canDispose())ok(loop.shutdownClean(3000),"fake owner only shutdown after proof");}
 }
 static void discard()throws Exception{
  try(Fixture f=new Fixture()){
   f.open();f.attach();f.dirty();ok(f.drain().clean()&&f.session.snapshot(f.v).dirty()&&!f.session.hasPort(f.v),"dirty preserved after actual protocol drain");ok(!f.session.can(f.v,Kind.CLOSE),"dirty close forbidden");
   doPrepare(f,Kind.PREPARE_DISCARD);EditableScene3DManualSession.Modal m=f.session.modal(f.v);ok(m!=null&&!m.cleanRecovery&&m.live==2&&m.saved==1,"exact consumed prepare modal");
   ok(!f.session.confirm(null,m,true)&&!f.session.confirm(f.v,null,true)&&!f.session.command(f.v,Action.simple(Kind.SAVE)),"foreign modal and other operation denied");
   ok(f.session.confirm(f.v,m,false)&&!f.session.confirm(f.v,m,true),"cancel one-use");f.pump();ok(f.api.canceled==1&&f.api.discardYes==0&&f.session.modal(f.v)==null&&f.session.snapshot(f.v).dirty(),"cancel retained dirty");
   doPrepare(f,Kind.PREPARE_DISCARD);m=f.session.modal(f.v);f.session.foreground(f.v,false);f.session.foreground(f.v,true);
   ok(f.session.modal(f.v)==null&&!f.session.confirm(f.v,m,true)&&f.api.discardYes==0,"stale foreground consent no effect");
   doPrepare(f,Kind.PREPARE_DISCARD);m=f.session.modal(f.v);ok(f.session.confirm(f.v,m,true)&&!f.session.confirm(f.v,m,true),"exact yes once");f.pump();
   ok(!f.session.hasCpu(f.v)&&f.api.discardYes==1,"explicit no-save release");f.session.foreground(f.v,false);ok(f.session.detach(f.v)&&f.session.cleanNoLease(),"clean entry proof after explicit release");
  }
 }
 static void doPrepare(Fixture f,Kind kind)throws Exception{
  ok(f.session.command(f.v,Action.simple(kind)),"explicit prepare");ok(f.session.modal(f.v)==null,"no modal before fresh main receipt");f.pump();ok(f.session.modal(f.v)!=null,"current modal only after receipt");
 }
 static void recovery()throws Exception{
  try(Fixture f=new Fixture()){
   f.open();f.api.obstruct=true;f.doAction(Action.simple(Kind.CLOSE));ok(f.session.hasCpu(f.v)&&f.session.snapshot(f.v).closeRejection()>0&&!f.session.can(f.v,Kind.PREPARE_DISCARD),"clean obstruction distinct");
   doPrepare(f,Kind.PREPARE_RECOVERY);EditableScene3DManualSession.Modal m=f.session.modal(f.v);ok(m.cleanRecovery,"distinct clean recovery");
   ok(f.session.confirm(f.v,m,false),"explicit no");f.pump();ok(f.api.canceled==1&&f.api.recoveryYes==0&&f.session.hasCpu(f.v),"keep clean owner");
   doPrepare(f,Kind.PREPARE_RECOVERY);ok(f.session.confirm(f.v,f.session.modal(f.v),true),"explicit recovery yes");f.pump();
   ok(f.api.recoveryYes==1&&f.session.hasCpu(f.v)&&f.session.snapshot(f.v).closeRejection()==0&&f.api.closeAttempts==1,"repaired obstruction no auto close");
   f.closeClean();ok(f.api.closeAttempts==2,"separate explicit normal close");
  }
 }
 static void schedulerFaults()throws Exception{
  ExecutorService cpu=Executors.newSingleThreadExecutor();Thread worker=cpu.submit(Thread::currentThread).get(10,TimeUnit.SECONDS);
  try{
   for(Kind k:new Kind[]{Kind.OPEN,Kind.ATTACH,Kind.RETIRE,Kind.CONFIRM_DISCARD,Kind.CONFIRM_RECOVERY,Kind.CONTEXT_LOST}){
    try{Action.simple(k);throw new AssertionError("raw kind accepted");}catch(IllegalArgumentException expected){checks++;}
   }
   {Native api=new Native();BlockingQueue<Runnable> q=new LinkedBlockingQueue<>();EglOwnerLoop<Object> l=new EglOwnerLoop<>(new EditableScene3DOwnerGlueFakeTest.BackendFake(),1);
    EditableScene3DManualSession<Object> x=new EditableScene3DManualSession<>(worker,api,l,q::add,work->{throw new RejectedExecutionException();},()->{});
    var v=x.claim(()->{});x.foreground(v,true);ok(!x.open(v,SPEC)&&api.n.opens==0&&x.canOpen(v),"rejected queue permits only explicit new attempt, no native");
    x.foreground(v,false);ok(x.detach(v)&&x.cleanNoLease()&&l.shutdownClean(2000),"clean no-work scope");}
   {Native api=new Native();BlockingQueue<Runnable> q=new LinkedBlockingQueue<>();EglOwnerLoop<Object> l=new EglOwnerLoop<>(new EditableScene3DOwnerGlueFakeTest.BackendFake(),1);
    EditableScene3DManualSession<Object> x=new EditableScene3DManualSession<>(worker,api,l,q::add,work->{try{cpu.submit(work).get(10,TimeUnit.SECONDS);}catch(Exception failure){throw new IllegalStateException(failure);}throw new RejectedExecutionException();},()->{});
    var v=x.claim(()->{});x.foreground(v,true);ok(!x.open(v,SPEC)&&api.n.opens==1&&x.pending(v)&&x.blocked(v),"throwing CPU scheduler after actual dispatch retains authority");q.remove().run();
    ok(x.blocked(v)&&x.hasCpu(v)&&!x.notice(v).contains("已核验 OPEN")&&!x.canOpen(v),"late real CPU result not published as success");
    x.foreground(v,false);ok(x.detach(v)&&!x.cleanNoLease()&&l.shutdownClean(2000),"uncertain scheduling retains gate");}
   {Native api=new Native();BlockingQueue<Runnable> q=new LinkedBlockingQueue<>();EglOwnerLoop<Object> l=new EglOwnerLoop<>(new EditableScene3DOwnerGlueFakeTest.BackendFake(),1);
    EditableScene3DManualSession<Object> x=new EditableScene3DManualSession<>(worker,api,l,q::add,Runnable::run,()->{});
    var v=x.claim(()->{});x.foreground(v,true);ok(x.open(v,SPEC)&&x.pending(v),"wrong CPU scheduler");q.remove().run();
    ok(api.n.opens==0&&x.blocked(v)&&!x.canOpen(v),"exact CPU thread prevents operation, quarantine no gate release");x.foreground(v,false);ok(x.detach(v)&&!x.cleanNoLease()&&l.shutdownClean(2000),"no fake release for lost operation");}
   {Native api=new Native();EglOwnerLoop<Object> l=new EglOwnerLoop<>(new EditableScene3DOwnerGlueFakeTest.BackendFake(),1);
    EditableScene3DManualSession<Object> x=new EditableScene3DManualSession<>(worker,api,l,work->{throw new RejectedExecutionException();},cpu,()->{});
    var v=x.claim(()->{});x.foreground(v,true);ok(x.open(v,SPEC),"queued exact worker before lost UI");cpu.submit(()->{}).get(10,TimeUnit.SECONDS);
    ok(api.n.opens==1&&x.pending(v)&&x.blocked(v)&&!x.canOpen(v),"lost UI delivery keeps CPU/exclusion, no retry");x.foreground(v,false);ok(x.detach(v)&&!x.cleanNoLease()&&l.shutdownClean(2000),"unreported actual fake lease not released");}
   {Native api=new Native();EglOwnerLoop<Object> l=new EglOwnerLoop<>(new EditableScene3DOwnerGlueFakeTest.BackendFake(),1);
    EditableScene3DManualSession<Object> x=new EditableScene3DManualSession<>(worker,api,l,Runnable::run,Runnable::run,()->{});
    var v=x.claim(()->{});x.foreground(v,true);ok(x.open(v,SPEC)&&x.pending(v)&&x.blocked(v)&&api.n.opens==0,"same-main inline callback never publishes or clears pending");
    x.foreground(v,false);ok(x.detach(v)&&!x.cleanNoLease()&&l.shutdownClean(2000),"inline scheduler failure preserves gate");}
   {Native api=new Native();BlockingQueue<Runnable> q=new LinkedBlockingQueue<>();EglOwnerLoop<Object> l=new EglOwnerLoop<>(new EditableScene3DOwnerGlueFakeTest.BackendFake(),1);
    EditableScene3DManualSession<Object> x=new EditableScene3DManualSession<>(worker,api,l,work->{q.add(work);throw new RejectedExecutionException();},cpu,()->{});
    var v=x.claim(()->{});x.foreground(v,true);ok(x.open(v,SPEC),"known actual fake open");cpu.submit(()->{}).get(10,TimeUnit.SECONDS);q.remove().run();
    ok(api.n.opens==1&&x.pending(v)&&x.blocked(v)&&!x.notice(v).contains("已核验 OPEN"),"throw after enqueue no late UI publication");
    x.foreground(v,false);ok(x.detach(v)&&!x.cleanNoLease()&&l.shutdownClean(2000),"thrown delivery keeps actual fake CPU");}
   // Initial other-thread early result plus one replacement wakeup.
   // 0 accepted, 1 reject-before, 2 reject-after-enqueue before delivery,
   // 3 valid UI delivery before wakeup throw, 4 wrong-thread, 5 duplicates.
   for(int m=0;m<6;m++){
    final int mode=m;Native api=new Native();BlockingQueue<Runnable> q=new LinkedBlockingQueue<>();
    Semaphore earlyRan=new Semaphore(0),secondRan=new Semaphore(0);
    java.util.concurrent.atomic.AtomicInteger posts=new java.util.concurrent.atomic.AtomicInteger();
    EglOwnerLoop<Object> l=new EglOwnerLoop<>(new EditableScene3DOwnerGlueFakeTest.BackendFake(),1);
    EditableScene3DManualSession<Object> x=new EditableScene3DManualSession<>(worker,api,l,work->{
     int n=posts.incrementAndGet();
     if(n==1){q.add(work);waitTest(earlyRan);return;}
     if(mode==1)throw new RejectedExecutionException("wakeup refused");
     if(mode==4){work.run();return;}
     q.add(work);
     if(mode==2)throw new RejectedExecutionException("wakeup queued then refused");
     if(mode==3){waitTest(secondRan);throw new RejectedExecutionException("wakeup delivered before anomalous throw");}
     if(mode==5)q.add(work);
    },cpu,()->{});
    var v=x.claim(()->{});x.foreground(v,true);ok(x.open(v,SPEC),"start exact early delivery test "+mode);
    Runnable early=q.poll(10,TimeUnit.SECONDS);ok(early!=null,"initial early callback");early.run();
    ok(x.pending(v)&&!x.blocked(v),"initial early async callback does no work");
    earlyRan.release();
    if(mode==3){Runnable accepted=q.poll(10,TimeUnit.SECONDS);ok(accepted!=null,"original ack replacement posted");accepted.run();
     ok(!x.pending(v)&&x.hasCpu(v)&&!x.blocked(v),"acknowledged result may deliver before wakeup's return");secondRan.release();}
    cpu.submit(()->{}).get(10,TimeUnit.SECONDS);
    for(Runnable queued;(queued=q.poll())!=null;)queued.run();
    boolean delivered=mode==0||mode==3||mode==5;
    ok(posts.get()==2&&api.n.opens==1,"one original native command, two queue wakeups "+mode);
    if(delivered)ok(!x.pending(v)&&x.hasCpu(v)&&!x.blocked(v)&&x.notice(v).contains("已核验 OPEN"),"original accepted result exact once "+mode);
    else ok(x.pending(v)&&x.blocked(v)&&!x.notice(v).contains("已核验 OPEN"),"undelivered result stays fenced "+mode);
    x.foreground(v,false);ok(x.detach(v)&&!x.cleanNoLease()&&l.shutdownClean(2000),"no auto close "+mode);
   }
  }finally{cpu.shutdownNow();}
 }
 static void waitTest(Semaphore done){try{if(!done.tryAcquire(10,TimeUnit.SECONDS))throw new RejectedExecutionException("test handshake timeout");}catch(InterruptedException e){Thread.currentThread().interrupt();throw new RejectedExecutionException(e);}}
 static void stale()throws Exception{
  try(Fixture f=new Fixture()){
   f.open();f.attach();ok(f.session.command(f.v,Action.simple(Kind.DRAW)),"queued draw");Runnable callback=f.held();
   f.session.foreground(f.v,false);ok(f.loop.revokeAndDrain(f.lease).clean(),"actual fake drain");f.session.onRetired(f.lease,f.loop.drainProof(f.lease));f.session.foreground(f.v,true);
   callback.run();f.pump();ok(!f.session.blocked(f.v)&&!f.session.drawReady(f.v)&&!f.session.canEdit(f.v)&&!f.session.hasPort(f.v),"old callback no new UI success");f.closeClean();
  }
  try(Fixture f=new Fixture()){
   ok(f.session.open(f.v,SPEC),"open pending");Runnable callback=f.held();EditableScene3DManualSession.Visit old=f.v;
   f.session.foreground(old,false);ok(f.session.detach(old)&&!f.session.cleanNoLease(),"process-held pending CPU");f.claim();callback.run();f.pump();
   ok(!f.session.canOpen(f.v)&&f.session.hasCpu(f.v)&&!f.session.notice(f.v).contains("已核验 OPEN")&&!f.session.command(old,Action.simple(Kind.CLOSE)),"old visit cannot deliver or reopen");f.closeClean();
  }
  try(Fixture f=new Fixture()){
   f.open();f.attach();f.backend.partial=true;Retirement r=f.drain();
   ok(!r.clean()&&f.session.blocked(f.v)&&f.session.hasPort(f.v)&&!f.session.command(f.v,Action.simple(Kind.CLOSE))&&!f.session.command(f.v,Action.simple(Kind.PREPARE_DISCARD)),"partial cleanup retains CPU/exclusion");f.session.foreground(f.v,false);ok(f.session.detach(f.v)&&!f.session.cleanNoLease(),"detached not clean release");
  }
 }
 public static void main(String[] a)throws Exception{entry();discard();recovery();schedulerFaults();stale();System.out.println("PASS "+checks+" isolated editable process entry/explicit UI consent/authority/refusal/retirement fake assertions");}
}
