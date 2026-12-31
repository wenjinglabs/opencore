// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Arrays;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.EditableScene3DRoute.*;
import static io.opencore.voxelpreview.EditableScene3DManualSession.Action;
import static io.opencore.voxelpreview.EglOwnerLoop.*;
import static io.opencore.voxelpreview.EditableScene3DOwnerGlueHostTest.*;

/** Actual approved original SWD2/D224 combined JNI and owned Mesa pbuffer
 * through new main-side explicit coordinator. No Android Activity/Surface
 * or user world. A fake main queue tests delayed receipt delivery. */
final class EditableScene3DManualSessionHostTest{
 static int asserts;
 static void yes(boolean x,String m){asserts++;if(!x)throw new AssertionError(m+" @"+asserts);}
 static final class Fixture implements AutoCloseable{
  final Path dir;final ExecutorService cpu=Executors.newSingleThreadExecutor();final BlockingQueue<Runnable> main=new LinkedBlockingQueue<>();
  final Thread worker;final Instrumented api;
  final HostBackend backend=new HostBackend();final EglOwnerLoop<TestSurface> loop=new EglOwnerLoop<>(backend,2);
  final EditableScene3DManualSession<TestSurface> session;
  EditableScene3DManualSession.Visit v;SurfaceLease<TestSurface> lease;
  Fixture(Path dir)throws Exception{
   this.dir=dir;worker=cpu.submit(Thread::currentThread).get(10,TimeUnit.SECONDS);api=new Instrumented(dir);
   session=new EditableScene3DManualSession<>(worker,api,loop,main::add,cpu,()->{});claim();
  }
  void claim(){v=session.claim(()->{});yes(v!=null,"one actual UI visit");session.foreground(v,true);}
  void pump()throws Exception{long until=System.nanoTime()+TimeUnit.SECONDS.toNanos(15);while(session.pending(v)&&System.nanoTime()<until){Runnable r=main.poll(50,TimeUnit.MILLISECONDS);if(r!=null)r.run();}yes(!session.pending(v),"main result settled; blocked="+session.blocked(v));}
  Runnable held()throws Exception{Runnable r=main.poll(15,TimeUnit.SECONDS);yes(r!=null,"actual worker posted result");return r;}
  Path primary(){return dir.resolve("opencore-swd-private-v2-3d/streaming-world-delta-v2-3d/world.swd2");}
  byte[] bytes()throws Exception{return Files.readAllBytes(primary());}
  void open(boolean create)throws Exception{
   yes(session.canOpen(v)&&session.open(v,new Open(create,SEED,X,Y,Z,FX,FY,FZ,0)),"explicit open/create");pump();yes(session.hasCpu(v)&&!session.blocked(v),"verified new CPU");
  }
  void action(Action a)throws Exception{yes(session.command(v,a),"explicit "+a.kind);pump();}
  void attach()throws Exception{lease=loop.availableSurface(new TestSurface(false),SIZE);yes(lease!=null&&session.attach(v,lease),"explicit pbuffer");pump();yes(session.currentGl(v),"accepted same actual EGL owner");action(Action.simple(Kind.ACQUIRE));}
  void frame()throws Exception{yes(!session.command(v,Action.edit(1))&&!session.command(v,Action.simple(Kind.PRESENT)),"no edit/front before fresh render");action(Action.simple(Kind.DRAW));yes(session.drawReady(v)&&!session.canEdit(v),"private complete fresh receipt only");action(Action.simple(Kind.PRESENT));yes(session.canEdit(v)&&!session.drawReady(v),"explicit current accepted swap authorizes one edit");}
  void dirty()throws Exception{action(Action.look(0,session.snapshot(v).local(4)+1.5f));frame();action(Action.edit(1));yes(session.snapshot(v).dirty()&&!session.canEdit(v),"actual stamped edit");}
  Retirement drain(){session.onRevoking(lease);Retirement p=loop.revokeAndDrain(lease);session.onRetired(lease,p);return p;}
  void closeClean()throws Exception{action(Action.simple(Kind.CLOSE));yes(!session.hasCpu(v),"actual close");session.foreground(v,false);yes(session.detach(v)&&session.cleanNoLease(),"exact release after view detach");}
  EditableScene3DManualSession.Modal prepare(Kind k)throws Exception{
   yes(session.command(v,Action.simple(k))&&session.modal(v)==null,"no modal until delivered prepare");pump();EditableScene3DManualSession.Modal m=session.modal(v);yes(m!=null,"exact current modal");return m;
  }
  @Override public void close(){cpu.shutdownNow();if(loop.canDispose())yes(loop.shutdownClean(3000),"actual owner shutdown only cleaned");}
 }
 static void discard(Path dir)throws Exception{
  try(Fixture f=new Fixture(dir)){
   f.open(true);byte[] original=f.bytes();f.attach();f.dirty();yes(Arrays.equals(original,f.bytes()),"dirty RAM edit not automatically saved");
   yes(f.drain().clean()&&!f.session.hasPort(f.v)&&f.session.snapshot(f.v).dirty(),"actual drain retains dirty CPU");
   EditableScene3DManualSession.Modal no=f.prepare(Kind.PREPARE_DISCARD);yes(!no.cleanRecovery,"distinct discard modal");yes(f.session.confirm(f.v,no,false)&&!f.session.confirm(f.v,no,true),"explicit no one-use");f.pump();yes(f.session.snapshot(f.v).dirty()&&Arrays.equals(original,f.bytes()),"native canceled, old exact bytes unchanged");
   EditableScene3DManualSession.Modal stale=f.prepare(Kind.PREPARE_DISCARD);f.session.foreground(f.v,false);f.session.foreground(f.v,true);yes(!f.session.confirm(f.v,stale,true)&&f.session.modal(f.v)==null,"stale focus no discard");
   EditableScene3DManualSession.Modal yes=f.prepare(Kind.PREPARE_DISCARD);yes(f.session.confirm(f.v,yes,true)&&!f.session.confirm(f.v,yes,true),"exact explicit yes once");f.pump();
   yes(!f.session.hasCpu(f.v)&&Arrays.equals(original,f.bytes()),"native discard lost volatile edit only");
   f.open(false);yes(f.session.snapshot(f.v).live()==1&&!f.session.snapshot(f.v).dirty()&&Arrays.equals(original,f.bytes()),"explicit reopen authoritatively old saved state");f.closeClean();
  }
 }
 static void saveAndRecovery(Path dir)throws Exception{
  try(Fixture f=new Fixture(dir)){
   f.open(true);byte[] original=f.bytes();f.attach();f.dirty();yes(!f.session.command(f.v,Action.simple(Kind.SAVE)),"no active renderer disk operation");
   yes(f.drain().clean(),"actual strict drain");
   f.api.loseInfo=Kind.SAVE;f.action(Action.simple(Kind.SAVE));byte[] saved=f.bytes();
   yes(!Arrays.equals(saved,original)&&!f.session.snapshot(f.v).dirty()&&!f.session.notice(f.v).contains("已核验明确保存")&&!f.session.blocked(f.v),"known missing successful save result recovered state, not fresh UI success");
   // Same exact existing native file slot: repair obstruction requires a
   // different explicit normal close, never automatically retries it.
   Files.setPosixFilePermissions(f.primary().getParent(),PosixFilePermissions.fromString("rwxr-xr-x"));
   f.action(Action.simple(Kind.CLOSE));yes(f.session.hasCpu(f.v)&&f.session.snapshot(f.v).closeRejection()>0,"real clean close obstruction");
   EditableScene3DManualSession.Modal modal=f.prepare(Kind.PREPARE_RECOVERY);yes(modal.cleanRecovery,"separate clean recovery modal");
   Files.setPosixFilePermissions(f.primary().getParent(),PosixFilePermissions.fromString("rwx------"));
   yes(f.session.confirm(f.v,modal,true),"explicit obstruction recovery");f.pump();yes(f.session.hasCpu(f.v)&&f.session.snapshot(f.v).closeRejection()==0&&f.session.notice(f.v).contains("仍保留")&&Arrays.equals(saved,f.bytes()),"repair retains CPU exact saved bytes");
   f.closeClean();
  }
 }
 static void stale(Path dir)throws Exception{
  try(Fixture f=new Fixture(dir)){
   f.open(true);f.attach();yes(f.session.command(f.v,Action.simple(Kind.DRAW)),"held current draw");Runnable result=f.held();
   f.session.foreground(f.v,false);yes(f.loop.revokeAndDrain(f.lease).clean(),"strict actual old EGL owner stopped");f.session.onRetired(f.lease,f.loop.drainProof(f.lease));f.session.foreground(f.v,true);
   result.run();f.pump();yes(!f.session.blocked(f.v)&&!f.session.canEdit(f.v)&&!f.session.drawReady(f.v)&&!f.session.hasPort(f.v),"old accepted draw cannot publish after focus/retire");f.closeClean();
  }
 }
 static void staleEdit(Path dir)throws Exception{
  try(Fixture f=new Fixture(dir)){
   f.open(true);byte[] original=f.bytes();f.attach();f.action(Action.look(0,f.session.snapshot(f.v).local(4)+1.5f));f.frame();
   yes(f.session.command(f.v,Action.edit(1)),"explicit edit before delayed UI receipt");Runnable late=f.held();
   yes(f.session.snapshot(f.v).dirty(),"actual edit already changed authoritative RAM");
   f.session.foreground(f.v,false);Retirement proof=f.loop.revokeAndDrain(f.lease);yes(proof.clean(),"actual owner drained before callback");f.session.onRetired(f.lease,proof);f.session.foreground(f.v,true);
   late.run();f.pump();yes(!f.session.blocked(f.v)&&!f.session.canEdit(f.v)&&f.session.snapshot(f.v).dirty()&&Arrays.equals(original,f.bytes())&&!f.session.notice(f.v).contains("已核验一次方块变化"),"stale edit no newer UI success; RAM dirty retained");
   var m=f.prepare(Kind.PREPARE_DISCARD);yes(f.session.confirm(f.v,m,true),"separate explicit discard");f.pump();
   yes(!f.session.hasCpu(f.v)&&Arrays.equals(original,f.bytes()),"no auto save, original saved bytes survive");f.session.foreground(f.v,false);yes(f.session.detach(f.v)&&f.session.cleanNoLease(),"clean release");
  }
 }
 public static void main(String[] args)throws Exception{
  Path root=Path.of(args[0]);discard(folder(root,"discard"));saveAndRecovery(folder(root,"save-recover"));stale(folder(root,"stale"));staleEdit(folder(root,"stale-edit"));
  System.out.println("PASS "+asserts+" actual D224 main-side session assertions, "+nativeCalls+" actual native calls, "+created+"/"+destroyed+" EGL creates/destroys, "+draws+" private draws, "+swaps+" accepted pbuffer swaps, "+edits+" actual stamped edits; no phone/production");
 }
}
