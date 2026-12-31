package io.opencore.voxelpreview;
import java.nio.file.*;
import java.util.*;
import static io.opencore.voxelpreview.FiniteScene3DPreview.*;
import static io.opencore.voxelpreview.FiniteScene3DRoute.*;
/** Candidate-only exact route rejection/reconciliation: no fake freshness. */
public final class NativeRouteGuardTest{
 static void yes(boolean v,String m){if(!v)throw new AssertionError(m);}
 public static void main(String[] args)throws Exception{
  Path dir=Files.createTempDirectory(Path.of(args[0]),"known.");
  try(InfoAllocationBench.RF f=new InfoAllocationBench.RF(dir,true)){
   for(int k=0;k<4;k++){
    final int kind=k;FiniteScene3DInfo before=f.route.state();
    Command c=f.route.control(1,0,0,0,.004f,-.001f);
    yes(c!=null,"authorized operation");
    f.glThread.submit(()->{
     Dispatch d=f.route.authorize(c);yes(d!=null&&f.calls.invoke(c)==0,"actual native effect once");
     long lease=c.lease();
     // Present invalid-equivalent mismatched/consumed or actual absent.
     // A missing read (e.g. JNI exception) is separately represented by null.
     FiniteScene3DInfo.NativeRead first=null;
     if(kind==0)first=FiniteScene3DInfo.readNative(lease+1);
     if(kind==1){first=FiniteScene3DInfo.readNative(lease);yes(first.take(lease)!=null,"consume exact before route");}
     if(kind==2){first=FiniteScene3DInfo.readNative(Long.MAX_VALUE);}
     yes(f.route.settleNative(d,0,first)==null&&f.route.blockedByUnknown(),"no false completion from absent/mismatch/consumed read");
     yes(f.route.state()==before,"authoritative old state until exact known readback");
     Dispatch known=f.route.knownReadback(f.surface);yes(known==d,"known status same dispatch");
     yes(!f.route.readbackNative(known,FiniteScene3DInfo.readNative(lease+1))&&f.route.blockedByUnknown(),"mismatched readback fails closed");
     yes(f.exec.recover(f.surface)&&!f.route.blockedByUnknown()&&f.route.knownReadback(f.surface)==null,"exact recovery once, no re-invoke");
     yes(!f.exec.recover(f.surface),"no repeated readback");return null;
    }).get();
    yes(f.route.state().scene()==before.scene()+1&&!f.route.freshDrawForUi()&&!f.route.canEdit(),"actual one effect no fresh UI authority");
   }
   // A token read on UI must never be consumed on real GL owner even for
   // correct lease; owner exact guard refuses, then same-thread token remains.
   long id=f.route.state().lease();var t=FiniteScene3DInfo.readNative(id);
   yes(t.available(id)&&t.present(id),"UI token distinct actual read");
   yes(f.glThread.submit(()->t.take(id)==null&&!t.available(id)).get(),"foreign-thread consume rejected");
   yes(t.available(id)&&t.take(id)!=null&&!t.available(id),"fresh same-thread token exact once");
   yes(Arrays.equals(f.wire,f.bytes()),"no file/stock side effect");
  }
  AuthorityJniBench.removeFixture(dir);
  System.out.println("PASS actual route 4 known native effects with missing/foreign/consumed read, strict no fresh completion, wrong readback rejected, exact recover once, cross-thread token refusal");
 }
}
