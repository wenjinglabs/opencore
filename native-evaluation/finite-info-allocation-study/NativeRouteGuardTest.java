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
   FiniteScene3DInfo.NativeRead[] delayed={null};
   for(int k=0;k<6;k++){
    final int kind=k;FiniteScene3DInfo before=f.route.state();
    Command c=f.route.control(1,0,0,0,.004f,-.001f);
    yes(c!=null,"authorized operation");
    f.glThread.submit(()->{
     Dispatch d=f.route.authorize(c);yes(d!=null&&f.calls.invoke(c)==0,"actual native effect once");
     long lease=c.lease();
     // Invalid mismatched lease, receiver (including older same-lease,
     // same-thread unconsumed observation), phase, consumed or raw absent.
     // A missing read e.g. JNI exception is separately represented by null.
     FiniteScene3DInfo.NativeRead first=null;
     if(kind==0)delayed[0]=FiniteScene3DInfo.readNative(lease,d,false);
     if(kind==1){first=delayed[0];yes(first!=null&&!first.available(lease,d,false),"unconsumed older exact-thread lease wrong dispatch");}
     if(kind==2)first=FiniteScene3DInfo.readNative(lease+1,d,false);
     if(kind==3){first=FiniteScene3DInfo.readNative(lease,d,false);yes(first.take(lease,d,false)!=null,"consume exact before route");}
     if(kind==4)first=FiniteScene3DInfo.readNative(Long.MAX_VALUE,d,false);
     if(kind==5)first=FiniteScene3DInfo.readNative(lease,d,true);
     // Deliberate unused same-dispatch initial observation must not be
     // consumed by known-result recovery phase.
     var initialOnly=FiniteScene3DInfo.readNative(lease,d,false);
     yes(f.route.settleNative(d,0,first)==null&&f.route.blockedByUnknown(),"no false completion from absent/mismatch/consumed read");
     yes(f.route.state()==before,"authoritative old state until exact known readback");
     Dispatch known=f.route.knownReadback(f.surface);yes(known==d,"known status same dispatch");
     yes(!f.route.readbackNative(known,initialOnly)&&initialOnly.available(lease,d,false)&&f.route.blockedByUnknown(),"wrong phase readback fails closed");
     yes(!f.route.readbackNative(known,FiniteScene3DInfo.readNative(lease+1,d,true))&&f.route.blockedByUnknown(),"mismatched lease readback fails closed");
     yes(!f.route.readbackNative(known,FiniteScene3DInfo.readNative(lease,new Object(),true))&&f.route.blockedByUnknown(),"mismatched receiver readback fails closed");
     yes(f.exec.recover(f.surface)&&!f.route.blockedByUnknown()&&f.route.knownReadback(f.surface)==null,"exact recovery once, no re-invoke");
     yes(!f.exec.recover(f.surface),"no repeated readback");return null;
    }).get();
    yes(f.route.state().scene()==before.scene()+1&&!f.route.freshDrawForUi()&&!f.route.canEdit(),"actual one effect no fresh UI authority");
   }
   // A token read on UI must never be consumed on real GL owner even for
   // correct lease/receiver; same-thread token remains.
   long id=f.route.state().lease();Object receiver=new Object();var t=FiniteScene3DInfo.readNative(id,receiver,false);
   yes(t.available(id,receiver,false)&&t.present(id,receiver,false),"UI token distinct actual read");
   yes(f.glThread.submit(()->t.take(id,receiver,false)==null&&!t.available(id,receiver,false)).get(),"foreign-thread consume rejected");
   yes(t.available(id,receiver,false)&&t.take(id,receiver,false)!=null&&!t.available(id,receiver,false),"fresh same-thread token exact once");
   yes(Arrays.equals(f.wire,f.bytes()),"no file/stock side effect");
  }
  AuthorityJniBench.removeFixture(dir);
  System.out.println("PASS actual route 6 known native effects with missing/foreign/consumed/older dispatch/wrong phase, strict no fresh completion, wrong readback rejected, exact recover once, cross-thread token refusal");
 }
}
