package io.opencore.voxelpreview;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
/** Candidate-only actual native ownership and one-use test; not timed. */
public final class NativeReadGuardTest{
 static void yes(boolean v,String m){if(!v)throw new AssertionError(m);}
 public static void main(String[] args)throws Exception{
  Path root=Path.of(args[0]);
  yes(FiniteScene3DHostEgl.create(false,160,120),"context");
  ExecutorService other=Executors.newSingleThreadExecutor();
  try{
   AuthorityJniBench.Fixture f=new AuthorityJniBench.Fixture(root);long n=f.s;Object receiver=new Object(),foreign=new Object();
   FiniteScene3DInfo.NativeRead t=FiniteScene3DInfo.readNative(n,receiver,false);
   yes(t.available(n,receiver,false)&&!t.available(n,foreign,false)&&!t.available(n,receiver,true)&&t.take(n,foreign,false)==null&&t.take(n,receiver,true)==null&&t.present(n,receiver,false)&&!t.available(n+1,receiver,false)&&!t.present(n+1,receiver,false)&&t.take(n+1,receiver,false)==null,"wrong lease no consume");
   yes(other.submit(()->!t.available(n,receiver,false)&&!t.present(n,receiver,false)&&t.take(n,receiver,false)==null).get(),"wrong thread no consume");
   FiniteScene3DInfo old=t.take(n,receiver,false);yes(old!=null&&!t.available(n,receiver,false)&&!t.present(n,receiver,false)&&t.take(n,receiver,false)==null,"one consumption");
   long[] bytes=InfoAllocationBench.array(old);
   for(int i=0;i<128;i++){
    long[] raw=nativeFinite3DInfo(n);yes(raw!=null,"actual read");
    yes(nativeFinite3DControl(n,1,raw[6],raw[133],raw[135],1,0,0,0,.005f,-.002f)==0,"look");
    FiniteScene3DInfo.NativeRead q=FiniteScene3DInfo.readNative(n,receiver,false);yes(q.available(n,receiver,false)&&q.present(n,receiver,false),"new actual read");
    FiniteScene3DInfo value=q.take(n,receiver,false);yes(value!=null&&value.scene()==raw[6]+1&&Arrays.equals(bytes,InfoAllocationBench.array(old)),"retained old immutable");
    Arrays.fill(raw,Long.MAX_VALUE);yes(Arrays.equals(bytes,InfoAllocationBench.array(old))&&value.scene()>old.scene(),"independent raw mutation");
    yes(!q.available(n,receiver,false)&&q.take(n,receiver,false)==null,"no reuse");
   }
   FiniteScene3DInfo.NativeRead absent=FiniteScene3DInfo.readNative(Long.MAX_VALUE,receiver,false);
   yes(absent.available(Long.MAX_VALUE,receiver,false)&&!absent.present(Long.MAX_VALUE,receiver,false)&&absent.take(Long.MAX_VALUE,receiver,false)==null&&!absent.available(Long.MAX_VALUE,receiver,false),"absent consumed distinctly");
   var counts=new AuthorityJniBench.Counts();counts.accept=counts.look=128;f.finish(AuthorityJniBench.raw(n),counts);
   var stale=FiniteScene3DInfo.readNative(n,receiver,false);yes(stale.available(n,receiver,false)&&!stale.present(n,receiver,false)&&stale.take(n,receiver,false)==null&&!stale.available(n,receiver,false),"retired absent");
  }finally{other.shutdownNow();yes(FiniteScene3DHostEgl.destroy(),"teardown");}
  System.out.println("PASS actual NativeRead exact lease/receiver/phase/thread/one-use, 128 newer look snapshots, stale/missing states and raw alias refusal");
 }
}
