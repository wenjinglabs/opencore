package io.opencore.voxelpreview;
import android.content.Context;
import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.*;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
import static io.opencore.voxelpreview.FiniteScene3DRoute.*;

/** Actual host JNI + strict Java caller, same exact native A for both variants. */
public final class InfoAllocationBench {
 static final String[] CASES={"raw_info","checked_raw","checked_native","mixed_native","route_mixed"};
 static final int W=160,H=120;static final long G=1;
 static void ok(boolean x,String m){if(!x)throw new AssertionError(m);}
 static void eq(long a,long b,String m){if(a!=b)throw new AssertionError(m+" "+a+" != "+b);}
 static long cpu(){return AuthorityJniBench.cpu();}
 static long alloc(){return AuthorityJniBench.alloc();}
 static long mix(long h,long x){return AuthorityJniBench.mix(h,x);}
 static long[] array(FiniteScene3DInfo f){if(f==null)return null;long[] a=new long[256];for(int i=0;i<256;i++)a[i]=f.at(i);return a;}
 static long digest(FiniteScene3DInfo f){long[] a=array(f);return AuthorityJniBench.digestInfo(a,f.lease(),f.owner());}
 static long consume(long h,FiniteScene3DInfo f){ok(f!=null,"strict parsed");return AuthorityJniBench.observe(h,f);}
 static long observe(long h,long[] v){return AuthorityJniBench.observe(h,v);}
 static void write(DataOutputStream w,FiniteScene3DInfo a)throws IOException{
  if(w==null)return;
  if(a==null){w.writeInt(0);return;}AuthorityJniBench.writeInfo(w,array(a),a.lease(),a.owner());
 }
 static final class Totals{
  long cpu,wall,alloc,digest,infos,parses,controls,accepted;
  void add(long c,long w,long a){cpu+=c;wall+=w;alloc+=a;}
  String row(int n){return String.format(Locale.ROOT,"%d,%d,%d,%016x,%d,%d,%d,%d,%d",cpu,wall,alloc,digest,n,infos,parses,controls,accepted);}
 }
 static Totals direct(Path root,String name,int n,DataOutputStream out)throws Exception{
  ok(FiniteScene3DHostEgl.create(false,W,H),"explicit actual context");
  try{
   AuthorityJniBench.Fixture f=new AuthorityJniBench.Fixture(root);
   AuthorityJniBench.Counts c=new AuthorityJniBench.Counts();Totals t=new Totals();long h=0;
   FiniteScene3DInfo before=FiniteScene3DInfo.checked(f.initial,f.s),now=before;
   long a=alloc(),p=cpu(),w=System.nanoTime();
   for(int i=0;i<n;i++){
    switch(name){
     case "raw_info":{
      long[] v=AuthorityJniBench.raw(f.s);h=observe(h,v);t.infos++;
      if(out!=null)AuthorityJniBench.writeInfo(out,v,f.s,f.owner);break;
     }
     case "checked_raw":
      now=FiniteScene3DInfo.checked(f.initial,f.s);h=consume(h,now);t.parses++;
      if(out!=null)write(out,now);break;
     case "checked_native":
      now=InfoReader.read(f.s);h=consume(h,now);t.infos++;t.parses++;
      if(out!=null)write(out,now);break;
     case "mixed_native":
      h=mix(h,AuthorityJniBench.control(f,c,"mixed_checked",i,now.scene(),now.live(),now.operation(),false,out));
      now=InfoReader.read(f.s);ok(now.sameIdentity(before)&&now.sameDurable(before)&&now.sameSelection(before),"current identity/stock immutable");
      eq(now.scene(),before.scene()+i+1,"one scene");
      h=consume(h,now);t.infos++;t.parses++;t.controls++;t.accepted++;
      if(out!=null)write(out,now);break;
     default:throw new AssertionError(name);
    }
   }
   t.add(cpu()-p,System.nanoTime()-w,alloc()-a);
   final long[] actual=AuthorityJniBench.raw(f.s);t.digest=mix(h,AuthorityJniBench.digestInfo(actual,f.s,f.owner));
   for(int i=0;i<256;i++)eq(before.at(i),f.initial[i],"retained initial snapshot");
   if(out!=null){write(out,before);AuthorityJniBench.writeInfo(out,actual,f.s,f.owner);}
   f.finish(actual,c);return t;
  }finally{ok(FiniteScene3DHostEgl.destroy(),"exact EGL teardown");}
 }
 static final class RF implements AutoCloseable {
  final Path dir;final ExecutorService cpuThread=Executors.newSingleThreadExecutor(),glThread=Executors.newSingleThreadExecutor();
  final FiniteScene3DRoute route;final FiniteScene3DJniCalls calls;final FiniteScene3DExecution exec;
  Surface surface;Thread gl;boolean current=true;final FiniteScene3DInfo initial;final byte[] wire;
  RF(Path dir,boolean create)throws Exception{
   this.dir=dir;Files.setPosixFilePermissions(dir,PosixFilePermissions.fromString("rwxrwx--x"));
   Thread c=cpuThread.submit(Thread::currentThread).get();gl=glThread.submit(Thread::currentThread).get();
   route=new FiniteScene3DRoute(c);calls=new FiniteScene3DJniCalls(new Context(dir.toFile()));exec=new FiniteScene3DExecution(route,calls);
   route.foreground(true);run(route.open(new Open(create,41,-1,-2,-1,8.2f,16.001f,12.2f,0)),null,true);
   initial=route.state();ok(initial!=null&&initial.generation()==0,"verified CPU open");wire=bytes();
   ok(glThread.submit(()->FiniteScene3DHostEgl.create(false,W,H)).get(),"actual owner EGL");
   surface=route.reserveSurface(gl,W,H);ok(surface!=null,"exact reserved scope");run(route.attach(surface),null,true);
   eq(route.state().generation(),surface.generation,"exact attached");
  }
  byte[] bytes()throws IOException{return Files.readAllBytes(AuthorityJniBench.primary(dir));}
  FiniteScene3DExecution.Reply run(Command c,Totals t,boolean deliver)throws Exception{
   ok(c!=null,"authorized UI command");
   FiniteScene3DExecution.Reply r=(c.surface==null?cpuThread:glThread).submit(()->{
    long a=alloc(),p=cpu(),w=System.nanoTime();
    FiniteScene3DExecution.Reply q=exec.execute(c);
    long ww=System.nanoTime()-w,cc=cpu()-p,aa=alloc()-a;
    if(t!=null)t.add(cc,ww,aa);
    return q;
   }).get();
   ok(r.dispatched&&r.known&&!r.readbackOnly&&!route.blockedByUnknown(),"exact executed result: "+c.kind+" "+r.status);
   if(deliver)ok(r.completion!=null&&route.takeCompletion(r.completion)==r.completion&&route.takeCompletion(r.completion)==null,"one-use UI completion");
   else ok(r.completion==null,"no teardown UI authority");
   return r;
  }
  FiniteScene3DInfo control(int i,Totals t)throws Exception{
   int k=AuthorityJniBench.kind("mixed_checked",i);float x=0,z=0,yaw=0,pitch=0,dt=k==1?0f:.016f;
   if(k==1){yaw=i%2==0?.004f:-.003f;pitch=i%3==0?.002f:-.001f;}
   else switch(i&7){case 0:x=1;break;case 1:z=1;break;case 2:x=-1;break;case 3:z=-1;break;case 4:x=1;z=1;break;case 5:x=-1;z=1;break;case 6:break;default:x=1;z=-1;}
   Command cmd=route.control(k,dt,x,z,yaw,pitch);FiniteScene3DExecution.Reply r=run(cmd,t,true);eq(r.status,0,"actual native control");
   if(t!=null){t.controls++;t.accepted++;t.infos++;t.parses++;}
   FiniteScene3DInfo a=route.state();ok(r.completion.state==a&&a.sameDurable(initial),"immutable selected route snapshot");
   return a;
  }
  void frame(DataOutputStream out)throws Exception{
   eq(run(route.draw(),null,true).status,0,"real private draw");
   long lease=route.state().lease(),gen=route.state().generation();
   byte[] p=glThread.submit(()->FiniteScene3DHostEgl.snapshot(lease,gen,0)).get(),ref=glThread.submit(()->FiniteScene3DHostEgl.snapshot(lease,gen,1)).get();
   ok(p.length==W*H*8&&Arrays.equals(p,ref),"actual RGBA+D24 exact reference");
   eq(glThread.submit(()->FiniteScene3DHostEgl.inject(lease,gen,0,false)).get(),0,"host pre-swap capture fixture");
   eq(run(route.present(),null,true).status,0,"real explicit swap");
   ok(route.canEdit(),"current accepted finite authority");
   byte[] def=glThread.submit(()->FiniteScene3DHostEgl.snapshot(lease,gen,2)).get();ok(Arrays.equals(Arrays.copyOf(p,W*H*4),def),"actual default color");
   if(out!=null){write(out,route.state());out.writeInt(p.length);out.write(p);}
  }
  void drain()throws Exception{
   ok(current&&route.revokeSurface(surface),"exact revoke");
   glThread.submit(()->{
    if(route.state().route()){
     var r=exec.execute(route.retire(surface));ok(r.dispatched&&r.known&&r.status==0&&r.completion==null,"exact native retire");
    }
    var q=exec.execute(route.release(surface));ok(q.dispatched&&q.known&&q.status==0&&q.completion==null,"exact release");
    ok(FiniteScene3DHostEgl.destroy()&&route.afterActualTeardown(surface),"actual EGL teardown");
   }).get();
   current=false;eq(route.state().generation(),0,"native gen reset");ok(!route.scopeCurrent(surface),"scope cleared");
  }
  void closeCpu()throws Exception{eq(run(route.close(),null,true).status,0,"exact clean close");ok(!route.hasLease()&&route.state()==null,"clean absent observation");}
  public void close()throws Exception{try{if(current)drain();if(route.hasLease())closeCpu();}finally{cpuThread.shutdownNow();glThread.shutdownNow();}}
 }
 static Totals routed(Path root,int n,DataOutputStream out)throws Exception{
  Path dir=Files.createTempDirectory(root,"route.");Totals t=new Totals();
  try(RF f=new RF(dir,true)){
   FiniteScene3DInfo before=f.route.state();long[] snapshot=array(before);long h=0;
   if(out!=null)write(out,before);
   for(int i=0;i<n;i++){
    FiniteScene3DInfo a=f.control(i,t);
    eq(a.scene(),before.scene()+i+1,"exact one route revision");
    h=consume(h,a);if(out!=null)write(out,a);
   }
   ok(Arrays.equals(snapshot,array(before)),"old selected route immutable across later JNI reads");
   ok(Arrays.equals(f.wire,f.bytes()),"no implicit storage change");
   t.digest=mix(h,digest(f.route.state()));
   if(out!=null)write(out,f.route.state());
   // No actual dispatch for stale command/invalid UI controls.
   ok(f.route.control(0,Float.NaN,0,0,0,0)==null,"reject bad controls");
   Command reject=f.route.control(0,.016f,1,0,0,0);ok(reject!=null&&f.route.cancelQueuedMain(reject),"explicit canceled token");
   var q=f.glThread.submit(()->f.exec.execute(reject)).get();ok(!q.dispatched&&q.completion==null,"stale no JNI dispatch");
   ok(f.route.state().scene()==before.scene()+n,"refusal unchanged");
  }
  AuthorityJniBench.removeFixture(dir);return t;
 }
 static Totals sample(Path root,String name,int n,DataOutputStream out)throws Exception{
  return name.equals("route_mixed")?routed(root,n,out):direct(root,name,n,out);
 }
 static void rawOracle(Path root,DataOutputStream out)throws Exception{
  // Real current array allocation and defensive public ingress hostility.
  ok(FiniteScene3DHostEgl.create(false,W,H),"direct context");
  try{
   AuthorityJniBench.Fixture f=new AuthorityJniBench.Fixture(root);
   long[] a=AuthorityJniBench.raw(f.s),b=AuthorityJniBench.raw(f.s);
   ok(a!=b&&Arrays.equals(a,b),"distinct fresh JNI arrays");
   FiniteScene3DInfo retained=InfoReader.read(f.s),copy=FiniteScene3DInfo.checked(a,f.s);
   ok(copy.exact(retained),"same complete immutable value");long[] exact=array(retained);
   Arrays.fill(a,Long.MIN_VALUE);ok(Arrays.equals(exact,array(retained))&&Arrays.equals(exact,array(copy))&&Arrays.equals(exact,b),"no mutable alias");
   Random r=new Random(44231);
   for(int i=0;i<30000;i++){
    long[] hostile=b.clone();hostile[r.nextInt(256)]=r.nextLong();hostile[253+r.nextInt(3)]=1;
    ok(FiniteScene3DInfo.checked(hostile,f.s)==null,"hostile reserved mutation");
   }
   for(int i=0;i<256;i++){long[] hostile=b.clone();hostile[i]=Long.MIN_VALUE;FiniteScene3DInfo q=FiniteScene3DInfo.checked(hostile,f.s);out.writeBoolean(q!=null);if(q!=null)write(out,q);}
   ok(InfoReader.read(Long.MAX_VALUE)==null&&FiniteScene3DInfo.checked(b,f.s+1)==null&&FiniteScene3DInfo.checked(null,f.s)==null,"wrong/missing exact lease");
   byte[] hash=retained.packFingerprint();hash[0]^=1;ok(hash[0]!=retained.packFingerprint()[0],"defensive fingerprint");
   for(int i=0;i<256;i++){
    int rc=nativeFinite3DControl(f.s,G,b[6],b[133],b[135],1,0,0,0,.004f,-.001f);eq(rc,0,"actual look");
    FiniteScene3DInfo now=InfoReader.read(f.s);write(out,now);
    eq(now.scene(),b[6]+1,"fresh native changed scene");b=AuthorityJniBench.raw(f.s);
    ok(Arrays.equals(exact,array(retained)),"old snapshot across later JNI calls");
   }
   AuthorityJniBench.Counts counts=new AuthorityJniBench.Counts();counts.accept=counts.look=256;
   f.finish(b,counts);ok(InfoReader.read(f.s)==null,"retired lease absent");
  }finally{ok(FiniteScene3DHostEgl.destroy(),"raw oracle teardown");}
 }
 static void routeMutationOracle(Path root,DataOutputStream w)throws Exception{
  Path dir=Files.createTempDirectory(root,"craft-route.");byte[] saved;
  try(RF f=new RF(dir,true)){
   eq(f.run(f.route.acquire(),null,true).status>0?1:0,1,"actual default acquire");
   f.frame(w);eq(f.run(f.route.craft(),null,true).status,0,"actual craft");FiniteScene3DInfo crafted=f.route.state();eq(crafted.amber(),1,"craft amber");eq(crafted.slate(),6,"craft consume");
   float yaw=crafted.local(3),pitch=crafted.local(4);float dx=(float)(1.5*Math.PI)-yaw;if(dx>Math.PI)dx-=(float)(2*Math.PI);
   eq(f.run(f.route.control(1,0,0,0,dx,pitch+.9f),null,true).status,0,"actual aim");
   f.frame(w);eq(f.run(f.route.edit(2),null,true).status,0,"actual place");FiniteScene3DInfo placed=f.route.state();
   eq(placed.amber(),0,"place consumes");eq(placed.slate(),6,"slate unchanged");ok(Arrays.equals(f.bytes(),f.wire),"no implicit save");
   eq(crafted.amber(),1,"pre-place retained immutable");write(w,crafted);write(w,placed);
   f.frame(w);eq(f.run(f.route.edit(2),null,true).status,-26,"depleted actual place refused");
   f.drain();eq(f.run(f.route.save(),null,true).status,0,"actual durable save");saved=f.bytes();write(w,f.route.state());w.writeInt(saved.length);w.write(saved);
  }
  try(RF f=new RF(dir,false)){
   ok(Arrays.equals(f.bytes(),saved),"same actual file reopen");eq(f.route.state().amber(),0,"no refill");eq(f.route.state().slate(),6,"remaining stock");write(w,f.route.state());
  }
  AuthorityJniBench.removeFixture(dir);
 }
 public static void main(String[] args)throws Exception{
  ok(args.length>=2,"mode root");
  Path root=Path.of(args[1]);ok(Files.isDirectory(root),"scratch root");
  AuthorityJniBench.MX.setThreadCpuTimeEnabled(true);AuthorityJniBench.AMX.setThreadAllocatedMemoryEnabled(true);
  if(args[0].equals("oracle")){
   try(DataOutputStream w=new DataOutputStream(new BufferedOutputStream(Files.newOutputStream(Path.of(args[2]))))){
    for(String c:CASES){w.writeUTF(c);Totals t=sample(root,c,256,w);w.writeLong(t.digest);}
    rawOracle(root,w);routeMutationOracle(root,w);
   }
   System.out.println("PASS 5 actual JNI+caller traces x256, complete immutable snapshots, 30000 hostile raw mutations +256 field cases, actual route craft/place/depletion/save/reopen, stale no-dispatch and RGBA+D24");
  }else{
   ok(args[0].equals("bench"),"bench mode");
   try(BufferedReader in=new BufferedReader(new InputStreamReader(System.in))){
    for(String line;(line=in.readLine())!=null&&!line.isBlank();){
     String[] p=line.split(" ");ok(p.length==2&&Arrays.asList(CASES).contains(p[0]),"case");int n=Integer.parseInt(p[1]);ok(n>=1&&n<=32768,"bounded operations");
     Totals t=sample(root,p[0],n,null);ok(t.cpu>0&&t.wall>0&&t.alloc>=0,"actual clock/alloc");System.out.println(t.row(n));System.out.flush();
    }
   }
  }
 }
}
