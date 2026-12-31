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
   AuthorityJniBench.Fixture f=new AuthorityJniBench.Fixture(root);long n=f.s;
   FiniteScene3DInfo.NativeRead t=FiniteScene3DInfo.readNative(n);
   yes(t.available(n)&&t.present(n)&&!t.available(n+1)&&!t.present(n+1)&&t.take(n+1)==null,"wrong lease no consume");
   yes(other.submit(()->!t.available(n)&&!t.present(n)&&t.take(n)==null).get(),"wrong thread no consume");
   FiniteScene3DInfo old=t.take(n);yes(old!=null&&!t.available(n)&&!t.present(n)&&t.take(n)==null,"one consumption");
   long[] bytes=InfoAllocationBench.array(old);
   for(int i=0;i<128;i++){
    long[] raw=nativeFinite3DInfo(n);yes(raw!=null,"actual read");
    yes(nativeFinite3DControl(n,1,raw[6],raw[133],raw[135],1,0,0,0,.005f,-.002f)==0,"look");
    FiniteScene3DInfo.NativeRead q=FiniteScene3DInfo.readNative(n);yes(q.available(n)&&q.present(n),"new actual read");
    FiniteScene3DInfo value=q.take(n);yes(value!=null&&value.scene()==raw[6]+1&&Arrays.equals(bytes,InfoAllocationBench.array(old)),"retained old immutable");
    Arrays.fill(raw,Long.MAX_VALUE);yes(Arrays.equals(bytes,InfoAllocationBench.array(old))&&value.scene()>old.scene(),"independent raw mutation");
    yes(!q.available(n)&&q.take(n)==null,"no reuse");
   }
   FiniteScene3DInfo.NativeRead absent=FiniteScene3DInfo.readNative(Long.MAX_VALUE);
   yes(absent.available(Long.MAX_VALUE)&&!absent.present(Long.MAX_VALUE)&&absent.take(Long.MAX_VALUE)==null&&!absent.available(Long.MAX_VALUE),"absent consumed distinctly");
   var counts=new AuthorityJniBench.Counts();counts.accept=counts.look=128;f.finish(AuthorityJniBench.raw(n),counts);
   var stale=FiniteScene3DInfo.readNative(n);yes(stale.available(n)&&!stale.present(n)&&stale.take(n)==null&&!stale.available(n),"retired absent");
  }finally{other.shutdownNow();yes(FiniteScene3DHostEgl.destroy(),"teardown");}
  System.out.println("PASS actual NativeRead exact lease/thread/one-use, 128 newer look snapshots, stale/missing states and raw alias refusal");
 }
}
