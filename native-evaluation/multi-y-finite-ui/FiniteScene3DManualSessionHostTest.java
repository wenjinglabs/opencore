// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import android.content.Context;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.FiniteScene3DRoute.*;
import static io.opencore.voxelpreview.FiniteScene3DManualSession.Action;

/** Actual finite JNI on the same reviewed Mesa pbuffer. The new Java
 * typed route owns command authority; no production Activity or renderer. */
final class FiniteScene3DManualSessionHostTest{
 static int checks,calls,creates,destroys,draws,swaps,crafts,places,removes;
 static void yes(boolean x,String why){checks++;if(!x)throw new AssertionError(why+" @"+checks);}
 static final Size SIZE=new Size(160,120);
 static final class TestSurface{}
 static final class Backend implements EglOwnerLoop.Backend<TestSurface>{
  static final class Handle implements EglHandle {final TestSurface surface;final Size size;Handle(TestSurface s,Size z){surface=s;size=z;}}
  Thread owner;Handle handle;
  private void exact(){if(owner==null)owner=Thread.currentThread();if(owner!=Thread.currentThread())throw new AssertionError("one owner");}
  public Creation create(TestSurface s,Size z){exact();if(handle!=null||!FiniteScene3DHostEgl.create(false,z.width,z.height))return Creation.uncertain("actual create");
   creates++;return Creation.ready(handle=new Handle(s,z));}
  public boolean current(EglHandle h,TestSurface s,Size z){exact();return h==handle&&handle!=null&&handle.surface==s&&handle.size.equals(z);}
  public Teardown destroy(EglHandle h){exact();if(h!=handle||!FiniteScene3DHostEgl.destroy())return Teardown.failed("actual destroy");handle=null;destroys++;return Teardown.proved();}
 }
 static final class Instrumented implements FiniteScene3DExecution.NativeCalls{
  final FiniteScene3DJniCalls actual;volatile Kind loseInfo;
  private final ThreadLocal<Boolean> lose=ThreadLocal.withInitial(()->false);
  Instrumented(Path p){actual=new FiniteScene3DJniCalls(new Context(p.toFile()));}
  public long invoke(Command c){long rc=actual.invoke(c);calls++;if(rc==0){
    if(c.kind==Kind.CRAFT)crafts++;if(c.kind==Kind.DRAW)draws++;if(c.kind==Kind.PRESENT)swaps++;
    if(c.kind==Kind.EDIT){if(c.x==2)places++;else removes++;}
   }if(loseInfo==c.kind){loseInfo=null;lose.set(true);}return rc;}
  public long[] info(long id){if(lose.get()){lose.set(false);return null;}long[] a=actual.info(id);
   if(a!=null&&FiniteScene3DInfo.checked(a,id)==null)throw new AssertionError("actual typed inbound");return a;}
 }
 static final class Fixture implements AutoCloseable{
  final Path dir;final StreamingEntryGate gate;final FiniteScene3DEntryHandoff handoff;final StreamingEntryGate.Entry entry;
  final ExecutorService cpu=Executors.newSingleThreadExecutor();final Thread worker;final BlockingQueue<Runnable> main=new LinkedBlockingQueue<>();
  final Instrumented api;final EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(new Backend(),1);
  final FiniteScene3DManualSession<TestSurface> session;FiniteScene3DManualSession.Visit v;SurfaceLease<TestSurface> lease;
  Fixture(Path p,StreamingEntryGate g)throws Exception{
   dir=p;gate=g;handoff=new FiniteScene3DEntryHandoff(gate);yes(handoff.offer(false)!=null,"explicit new finite offer");entry=handoff.claim();yes(entry!=null,"one shared mode claim");
   worker=cpu.submit(Thread::currentThread).get(10,TimeUnit.SECONDS);api=new Instrumented(dir);
   session=new FiniteScene3DManualSession<>(handoff,entry,worker,api,loop,main::add,cpu,()->{});claim();
   try{new FiniteScene3DManualSession<>(handoff,entry,worker,api,loop,main::add,cpu,()->{});throw new AssertionError("duplicate process binding");}
   catch(IllegalStateException expected){yes(true,"same entry cannot bind second CPU session");}
  }
  void claim(){v=session.claim(()->{});yes(v!=null&&session.claim(()->{})==null,"one exact visit");session.foreground(v,true);}
  void pump()throws Exception{long end=System.nanoTime()+TimeUnit.SECONDS.toNanos(15);while(session.pending(v)&&System.nanoTime()<end){Runnable r=main.poll(25,TimeUnit.MILLISECONDS);if(r!=null)r.run();}yes(!session.pending(v),"settled result, blocked="+session.blocked(v));}
  Path store(){return dir.resolve("opencore-nwp-private-v2-3d/native-inventory-world-pair-v2-3d");}
  byte[] bytes()throws Exception{return Files.readAllBytes(store().resolve("world.nwp2"));}
  FiniteScene3DInfo state(){return session.snapshot(v);}
  void open(boolean create)throws Exception{yes(session.open(v,new Open(create,41,-1,-2,-1,8.2f,16.001f,12.2f,0)),"explicit open");pump();yes(session.hasCpu(v)&&!session.blocked(v),"verified owner");}
  void act(Action a)throws Exception{yes(session.command(v,a),"explicit "+a.kind);pump();yes(!session.blocked(v),"known post-state "+a.kind);}
  void attach()throws Exception{lease=loop.availableSurface(new TestSurface(),SIZE);yes(lease!=null&&session.attach(v,lease),"explicit actual GL");pump();yes(session.currentGl(v),"exact actual owner");act(Action.simple(Kind.ACQUIRE));}
  void frame()throws Exception{yes(!session.command(v,Action.craft())&&!session.command(v,Action.edit(2)),"no action without fresh accepted frame");act(Action.simple(Kind.DRAW));yes(session.drawReady(v)&&!session.canEdit(v),"private draw only");act(Action.simple(Kind.PRESENT));yes(session.canEdit(v)&&!session.drawReady(v),"one actual accepted action receipt");}
  void aim()throws Exception{float yaw=state().local(3),pitch=state().local(4);float dx=(float)(1.5*Math.PI)-yaw;if(dx>Math.PI)dx-=(float)(2*Math.PI);if(dx< -Math.PI)dx+=(float)(2*Math.PI);act(Action.look(dx,pitch+.9f));}
  void drain()throws Exception{session.onRevoking(lease);Retirement p=loop.revokeAndDrain(lease);session.onRetired(lease,p);yes(p.clean()&&!session.hasPort(v),"actual strict drain");pump();}
  void parkResume()throws Exception{
   session.foreground(v,false);yes(session.detach(v)&&handoff.detach(entry,session)&&handoff.canResume(),"exact process parked");
   yes(gate.offer(StreamingEntryGate.Mode.EDITABLE3D)==null&&gate.offer(StreamingEntryGate.Mode.SCENE3D)==null,"dirty/held finite owner excludes every other mode");
   yes(handoff.offer(true)!=null&&handoff.claim()==entry,"explicit exact resume, no second binding");claim();
  }
  void finish()throws Exception{session.foreground(v,false);yes(session.detach(v)&&session.cleanNoLease()&&handoff.detach(entry,session)&&!gate.busy(),"exact clean process gate release only");}
  FiniteScene3DManualSession.Modal prepare(Kind k)throws Exception{yes(session.command(v,Action.simple(k))&&session.modal(v)==null,"no consent until delivered prepare");pump();var m=session.modal(v);yes(m!=null,"exact fresh modal");return m;}
  @Override public void close(){cpu.shutdownNow();if(loop.canDispose())yes(loop.shutdownClean(3000),"actual owner shutdown");}
 }
 static void play(Path p,StreamingEntryGate gate)throws Exception{
  try(Fixture f=new Fixture(p,gate)){
   f.open(true);byte[] first=f.bytes();yes(f.state().amber()==0&&f.state().slate()==8&&f.state().live()==1&&f.state().deltaRevision()==1,"one explicit initial stock grant");
   f.attach();f.frame();long scene=f.state().scene(),epoch=f.state().epoch();f.act(Action.craft());
   yes(f.state().amber()==1&&f.state().slate()==6&&f.state().live()==2&&f.state().deltaRevision()==1&&f.state().scene()==scene&&f.state().epoch()==epoch&&f.state().dirty()&&Arrays.equals(first,f.bytes()),"one named craft only, pair not world edit");
   yes(!f.session.command(f.v,Action.craft()),"one accepted stamp consumed");
   f.aim();f.frame();f.act(Action.edit(2));
   yes(f.state().amber()==0&&f.state().slate()==6&&f.state().live()==3&&f.state().deltaRevision()==2&&f.state().at(169)==1&&f.state().at(175)==7&&Arrays.equals(first,f.bytes()),"actual stock placement signed receipt, no implicit disk");
   f.frame();f.act(Action.edit(2));yes(f.state().at(157)==-26&&f.state().live()==3&&f.state().deltaRevision()==2&&f.state().amber()==0&&!f.session.canEdit(f.v),"insufficient stock consumes attempt only");
   yes(!f.session.command(f.v,Action.simple(Kind.SAVE))&&!f.session.command(f.v,Action.shift(1,0,0)),"no active disk or dirty movement");
   f.drain();f.parkResume();yes(f.state().dirty()&&f.state().slate()==6,"exact parked state");
   f.api.loseInfo=Kind.SAVE;f.act(Action.simple(Kind.SAVE));byte[] saved=f.bytes();
   yes(f.state().saved()==3&&f.state().savedDelta()==2&&!f.state().dirty()&&!Arrays.equals(first,saved)&&!f.session.notice(f.v).contains("已核验明确保存"),"known readback actual pair saved, no fabricated fresh success");
   f.act(Action.simple(Kind.CLOSE));yes(!f.session.hasCpu(f.v),"explicit close");
   f.open(false);yes(f.state().amber()==0&&f.state().slate()==6&&f.state().live()==3&&f.state().deltaRevision()==2&&Arrays.equals(saved,f.bytes()),"explicit reopen no refill");
   // Actual no-drop removal of the placed amber at original ray target.
   f.attach();f.aim();f.frame();f.act(Action.edit(1));
   yes(f.state().at(157)==0&&f.state().at(174)==7&&f.state().at(175)==0&&f.state().amber()==0&&f.state().slate()==6&&f.state().live()==4&&f.state().deltaRevision()==3,"no-drop removal does not grant stock");
   f.drain();f.act(Action.simple(Kind.SAVE));byte[] clean=f.bytes();
   Files.setPosixFilePermissions(f.store(),PosixFilePermissions.fromString("rwxr-xr-x"));
   f.act(Action.simple(Kind.CLOSE));yes(f.session.hasCpu(f.v)&&f.state().closeRejection()>0,"actual clean close obstruction");
   var m=f.prepare(Kind.PREPARE_RECOVERY);yes(m.cleanRecovery,"separate clean recovery consent");
   Files.setPosixFilePermissions(f.store(),PosixFilePermissions.fromString("rwx------"));
   yes(f.session.confirm(f.v,m,true)&&!f.session.confirm(f.v,m,true),"exact one-use recovery");f.pump();
   yes(f.session.hasCpu(f.v)&&f.state().closeRejection()==0&&Arrays.equals(clean,f.bytes()),"actual -25 repair keeps CPU; never removes file");
   f.act(Action.simple(Kind.CLOSE));f.finish();
  }
 }
 static void discard(Path p,StreamingEntryGate gate)throws Exception{
  try(Fixture f=new Fixture(p,gate)){
   f.open(true);byte[] original=f.bytes();f.attach();f.frame();yes(f.session.command(f.v,Action.craft()),"explicit accepted craft");
   Runnable held=f.main.poll(15,TimeUnit.SECONDS);yes(held!=null&&f.state().amber()==1&&f.state().dirty(),"actual stock effect before UI");
   f.session.foreground(f.v,false);Retirement proof=f.loop.revokeAndDrain(f.lease);yes(proof.clean(),"actual strict revoke");f.session.onRetired(f.lease,proof);f.session.foreground(f.v,true);
   held.run();f.pump();yes(!f.session.canEdit(f.v)&&f.state().amber()==1&&f.state().slate()==6&&Arrays.equals(original,f.bytes())&&!f.session.notice(f.v).contains("已核验一次配方"),"stale craft UI success denied, actual unsaved pair retained");
   var no=f.prepare(Kind.PREPARE_DISCARD);yes(!no.cleanRecovery&&f.session.confirm(f.v,no,false)&&!f.session.confirm(f.v,no,true),"explicit modal no consumes once");f.pump();
   yes(f.state().dirty()&&f.state().amber()==1,"cancel retained stock");
   var stale=f.prepare(Kind.PREPARE_DISCARD);f.session.foreground(f.v,false);f.session.foreground(f.v,true);yes(!f.session.confirm(f.v,stale,true),"stale focus consent refused");
   var yesModal=f.prepare(Kind.PREPARE_DISCARD);yes(f.session.confirm(f.v,yesModal,true),"explicit fresh yes");f.pump();yes(!f.session.hasCpu(f.v)&&Arrays.equals(original,f.bytes()),"discard unsaved craft only, exact old pair survives");
   f.open(false);yes(f.state().slate()==8&&f.state().amber()==0&&f.state().live()==1,"reopen exact initial saved pair, not grant");
   f.act(Action.simple(Kind.CLOSE));f.finish();
  }
 }
 static void stockOnly(Path p,StreamingEntryGate gate)throws Exception{
  try(Fixture f=new Fixture(p,gate)){
   f.open(true);byte[] original=f.bytes();f.attach();long epoch=f.state().epoch();
   for(int i=1;i<=4;i++){
    f.frame();f.act(Action.craft());
    yes(f.state().amber()==i&&f.state().slate()==8-2*i&&f.state().live()==1+i&&f.state().deltaRevision()==1&&f.state().scene()==1&&f.state().epoch()==epoch&&Arrays.equals(original,f.bytes()),"one finite stock craft each fresh frame");
   }
   f.frame();f.act(Action.craft());yes(f.state().at(157)==-26&&f.state().amber()==4&&f.state().slate()==0&&f.state().live()==5&&f.state().deltaRevision()==1&&!f.session.canEdit(f.v),"actual depleted recipe attempt no grant");
   f.drain();f.act(Action.simple(Kind.SAVE));byte[] saved=f.bytes();
   yes(f.state().saved()==5&&f.state().savedDelta()==1&&f.state().epoch()==epoch&&f.state().at(201)==416&&!Arrays.equals(original,saved),"actual inventory-only pair CAS, delta unchanged, fixed8 wire");
   f.act(Action.simple(Kind.CLOSE));f.open(false);
   yes(f.state().live()==5&&f.state().deltaRevision()==1&&f.state().amber()==4&&f.state().slate()==0&&f.state().inventoryRevision()==1&&Arrays.equals(saved,f.bytes()),"explicit stock-only reopen exact with local inventory revision reset");
   f.act(Action.simple(Kind.CLOSE));f.finish();
  }
 }
 static Path dir(Path root,String name)throws Exception{Path p=Files.createDirectory(root.resolve(name));Files.setPosixFilePermissions(p,PosixFilePermissions.fromString("rwxrwx--x"));return p;}
 public static void main(String[] args)throws Exception{
   Path root=Path.of(args[0]);StreamingEntryGate gate=new StreamingEntryGate();
   for(StreamingEntryGate.Mode mode:StreamingEntryGate.Mode.values())if(mode!=StreamingEntryGate.Mode.FINITE3D){
      var other=gate.offer(mode);yes(other!=null&&gate.claim(mode)==other,"existing shared mode");
      var h=new FiniteScene3DEntryHandoff(gate);yes(h.offer(false)==null&&h.claim()==null,"existing mode forbids finite");yes(gate.finish(other),"existing clean test release");
   }
   play(dir(root,"play"),gate);discard(dir(root,"discard"),gate);stockOnly(dir(root,"stock-only"),gate);
   System.out.println("PASS "+checks+" actual F256 finite main-session/gate assertions; "+calls+" JNI calls, "+creates+"/"+destroys+" actual EGL creates/destroys, "+draws+" private draws, "+swaps+" accepted swaps, "+crafts+" explicit crafts, "+places+" placements, "+removes+" no-drop removals; no Android/production");
 }
}
