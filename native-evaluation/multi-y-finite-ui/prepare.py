#!/usr/bin/env python3
"""Generate isolated exact F256 Java UI route/ports from approved D224 seams.
No production file changes, native edits, Android gate activation or build.
"""
from pathlib import Path
import hashlib,shutil,subprocess,sys
r=Path(__file__).resolve().parent;base=r.parent;out=Path(sys.argv[1]).resolve()
if out.is_relative_to(base.parent):raise SystemExit("scratch outside repository")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("empty scratch only")
def pin(p,h):
    if hashlib.sha256(p.read_bytes()).hexdigest()!=h:raise SystemExit("source pin mismatch "+p.name)
def once(s,a,b):
    if s.count(a)!=1:raise SystemExit("exact source anchor mismatch: "+a)
    return s.replace(a,b)
native=base/"multi-y-finite-jni"
pin(native/"results/SHA256SUMS","eee3fabb35cefb422f4e5244edc6ff2af5eb0a7fae4377762202cdd3f31e456f")
for line in (native/"results/SHA256SUMS").read_text().splitlines():
    h,name=line.split(maxsplit=1);pin(native/name,h)
glue=base/"multi-y-editable-owner-route-glue";manual=base/"multi-y-editable-manual-session"
for name,h in {
    "prepare.py":"ebfff0128dce6ccb318cb43c6bc3826b5ef5aa17f5441635b44d2618c0e4f450",
    "EditableScene3DCpuPort.java":"e987e25e6555e02ad9d3ffd94e6b0cf907cb3a8a2c77174e1d0de4e7876eedbf",
    "EditableScene3DExecution.java":"eaa3e7236f1cab855de1ce9763044234fdaaa26091b406d1ca03ed17bb88c076",
    "EditableScene3DOwnerPort.java":"842c06289801e4004ccd99d87c2a572026285ae239d2ba5f0bac87c3611542d9",
    "EditableScene3DJniCalls.java":"925effbde2c09e063ce0bbbee165b382e7cd67c2c4b31ea33c2c552a763f160e"}.items():pin(glue/name,h)
pin(manual/"EditableScene3DManualSession.java","a3065abbfad94aa80f1694ed6b94a48ceea4d5e5b9f2a5b5ba2d9c1ffad2058e")
pin(manual/"EditableScene3DEntryHandoff.java","fafdd7c62d2009489b1fbe1fd49debe708cfc9cb3c78f20d0095dd583caef14c")
subprocess.run([sys.executable,str(glue/"prepare.py"),str(out)],check=True)
for name,h in {"EditableScene3DInfo.java":"71282587e9a6e7acd4ac34a5ddd29338dce5b10873aea1d054a4f767ea28334a",
               "EditableScene3DRoute.java":"542dbeaba39faec81c7734b205e03fa07c42a14f718780f1efd15e327dd93a53",
               "EglOwnerLoop.java":"9e4255d858237e8ea151c0060271a7e3b168004625c9e0c4730578d65610a743"}.items():pin(out/name,h)
# Same shared launcher mutual-exclusion gate. Add only a distinctly typed
# finite mode to the reviewed current .23 source; verify predecessor too.
gate=base/"voxel-opt/android/src/io/opencore/voxelpreview/StreamingEntryGate.java"
g=gate.read_bytes();old=b"enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D }"
editable=b"enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D,EDITABLE3D }"
finite=b"enum Mode { ROAM,BENCHMARK,EDITABLE,SCENE3D,EDITABLE3D,FINITE3D }"
if hashlib.sha256(g).hexdigest()=="1cebc3f56c22f6b104ffca6f10a24c02fcc7f4b889c54d181aeb6901b07c8a12":
    if g.count(old)!=1:raise SystemExit("gate anchor")
    g=g.replace(old,editable)
if hashlib.sha256(g).hexdigest()!="2152583019ceb4fdef29842ae6f6d6550d3866df64eb7281ca77ed0803643cc0" or g.count(editable)!=1:
    raise SystemExit("reviewed shared gate mismatch")
(out/"StreamingEntryGate.java").write_bytes(g.replace(editable,finite))
def rename(s):return s.replace("EditableScene3D","FiniteScene3D").replace("Info224","Info256").replace("D224","F256")
# Exact D224 one-use worker/visit/retirement logic, replace action/disk
# transitions with strict F256 independently tested semantic predicates.
s=rename((out/"EditableScene3DRoute.java").read_text())
s=once(s,"CONTROL,SELECT,BEGIN_SHIFT","CONTROL,CRAFT,BEGIN_SHIFT")
s=once(s,"    synchronized Command select(int id){return gl()&&!state.pending()&&id>=1&&id<=7?issue(Kind.SELECT,null,false,false,id,0,0,0,0,0,0,0,surface):null;}",
       "    synchronized Command craft(){return canEdit()?issue(Kind.CRAFT,null,false,false,1,0,0,0,0,0,0,0,surface):null;}")
s=once(s,"a.operation()==1&&a.material()==1&&a.selection()==1&&a.attempts()==0&&\n                (!o.create||a.live()==1&&a.at(137)==0);",
       "a.operation()==1&&a.material()==7&&a.selection()==1&&a.inventoryRevision()==1&&a.deltaRevision()==a.savedDelta()&&a.attempts()==0&&\n                (!o.create||a.live()==1&&a.deltaRevision()==1&&a.at(137)==0&&a.amber()==0&&a.slate()==8);")
a=s.index("    private static boolean editReceipt(");b=s.index("    private static boolean closeRejection(",a)
s=s[:a]+'''    private static boolean editReceipt(Command c,FiniteScene3DInfo a,long status){
        return FiniteScene3DActionProof.attempt(c.before,a,c.kind==Kind.CRAFT?3:c.x,status);
    }
    private static boolean diskReceipt(Command c,FiniteScene3DInfo a,long status){
        return FiniteScene3DActionProof.disk(c.before,a,c.kind==Kind.RECONCILE,status);
    }
'''+s[b:]
s=once(s,"if(c.kind==Kind.EDIT&&a.attempts()!=b.attempts())","if((c.kind==Kind.EDIT||c.kind==Kind.CRAFT)&&a.attempts()!=b.attempts())")
s=once(s,"if(c.kind==Kind.EDIT&&(status==-16","if((c.kind==Kind.EDIT||c.kind==Kind.CRAFT)&&(status==-16")
s=once(s,"            case SELECT:return status==0&&b.sameIdentity(a)&&b.rangeEquals(a,4,50)&&b.sameDurable(a)&&b.sameAttempts(a)&&b.sameDisk(a)&&b.rangeEquals(a,83,93)&&a.selection()==next(b.selection())&&a.material()==c.x&&fixedRender(b,a)&&noNewAuthority(a);\n","")
(out/"FiniteScene3DRoute.java").write_text(s)
for name in ("EditableScene3DExecution.java","EditableScene3DCpuPort.java","EditableScene3DOwnerPort.java","EditableScene3DJniCalls.java"):
    s=rename((glue/name).read_text()).replace("nativeEditable3D","nativeFinite3D")
    if name=="EditableScene3DOwnerPort.java":s=once(s,"c.kind==Kind.PRESENT||c.kind==Kind.EDIT)","c.kind==Kind.PRESENT||c.kind==Kind.EDIT||c.kind==Kind.CRAFT)")
    if name=="EditableScene3DJniCalls.java":s=once(s,"case SELECT:return nativeFinite3DSelect(s,g,r,d,o,sel,c.x);","case CRAFT:return nativeFinite3DCraft(s,g,r,d,o,sel,1,b.front(),b.routeId(),b.swap(),b.attempts());")
    (out/name.replace("EditableScene3D","FiniteScene3D")).write_text(s)
s=rename((manual/"EditableScene3DManualSession.java").read_text())
s=once(s,"static Action select(int material){return new Action(Kind.SELECT,material,0,0,0,0,0,0,0);}","static Action craft(){return new Action(Kind.CRAFT,1,0,0,0,0,0,0,0);}")
s=once(s,"case CONTROL:case SELECT:case TELEPORT_CURRENT:return gl&&idle;","case CONTROL:case TELEPORT_CURRENT:return gl&&idle&&s.blocked()==0;")
s=once(s,"case EDIT:return canEdit(v);","case EDIT:case CRAFT:return canEdit(v);")
s=once(s,"case SELECT:return route.select(a.x);","case CRAFT:return route.craft();")
s=once(s,'else if(k==Kind.EDIT&&rc==0)say(v,epoch,"已核验一次方块变化；未保存状态需明确保存。");',
       'else if(k==Kind.CRAFT&&rc==0)say(v,epoch,"已核验一次配方：消耗两份板岩，产出一份琥珀砖；未保存的库存需明确保存。");\n        else if((k==Kind.CRAFT||k==Kind.EDIT)&&rc==-26)say(v,epoch,"当前库存不足；本次尝试已消耗当前帧授权，需重新绘制提交。");\n        else if(k==Kind.EDIT&&rc==0)say(v,epoch,"已核验一次方块变化；放置消耗库存，移除不返还；未保存状态需明确保存。");')
# Couple finite session construction, parked resume and gate release
# to the same actual typed process binding, not a caller-supplied Boolean.
s=once(s,"    private final Executor main,cpu;private final Runnable parkedCheck;",
       "    private final Executor main,cpu;private final Runnable parkedCheck;\n    private final FiniteScene3DEntryHandoff handoff;private final StreamingEntryGate.Entry entry;")
s=once(s,"FiniteScene3DManualSession(Thread cpuWorker,FiniteScene3DExecution.NativeCalls calls,EglOwnerLoop<S> loop,Executor main,Executor cpu,Runnable parkedCheck){",
       "FiniteScene3DManualSession(FiniteScene3DEntryHandoff handoff,StreamingEntryGate.Entry entry,Thread cpuWorker,FiniteScene3DExecution.NativeCalls calls,EglOwnerLoop<S> loop,Executor main,Executor cpu,Runnable parkedCheck){")
s=once(s,"if(cpuWorker==null||calls==null||loop==null||main==null||cpu==null||parkedCheck==null)",
       "if(handoff==null||entry==null||cpuWorker==null||calls==null||loop==null||main==null||cpu==null||parkedCheck==null)")
s=once(s,"this.loop=loop;this.main=main;this.cpu=cpu;this.parkedCheck=parkedCheck;",
       "this.loop=loop;this.main=main;this.cpu=cpu;this.parkedCheck=parkedCheck;this.handoff=handoff;this.entry=entry;\n        if(!handoff.bind(entry,this))throw new IllegalStateException(\"one exact finite process binding\");")
s=once(s,"private boolean active(Visit v){return current(v)&&foreground;}","private boolean active(Visit v){return current(v)&&foreground&&handoff.current(entry,this);}")
s=once(s,"if(visit!=null||o==null)return null;","if(visit!=null||o==null||!handoff.current(entry,this))return null;")
s=once(s,"if(!current(v)||foreground==value)return;","if(!current(v)||foreground==value||value&&!handoff.current(entry,this))return;")
s=once(s,"    boolean cleanNoLease(){","    boolean detached(){ui();return visit==null&&!foreground;}\n    boolean cleanNoLease(){")
(out/"FiniteScene3DManualSession.java").write_text(s)
s=rename((manual/"EditableScene3DEntryHandoff.java").read_text()).replace("EDITABLE3D","FINITE3D")
s=once(s,"private Offer offered;private StreamingEntryGate.Entry active;private boolean attached;",
       "private Offer offered;private StreamingEntryGate.Entry active;private boolean attached;private FiniteScene3DManualSession<?> bound;")
start=s.index("    /** Trusted process coordinator")
end=s.index("    synchronized StreamingEntryGate.Entry parked()",start)
s=s[:start]+"""    synchronized boolean bind(StreamingEntryGate.Entry exact,FiniteScene3DManualSession<?> session){
        if(!onUi()||session==null||bound!=null||exact==null||active!=exact||!attached||!gate.active(exact))return false;
        bound=session;return true;
    }
    synchronized boolean current(StreamingEntryGate.Entry exact,FiniteScene3DManualSession<?> session){
        return onUi()&&session!=null&&bound==session&&exact!=null&&active==exact&&attached&&gate.active(exact);
    }
    /** Only an exact never-bound offer may be abandoned without a native
     * clean proof. Bound process remains parked until its own clean check. */
    synchronized boolean abandonUnbound(StreamingEntryGate.Entry exact){
        if(!onUi()||exact==null||active!=exact||!attached||bound!=null||offered!=null||!gate.finish(exact))return false;
        active=null;attached=false;return true;
    }
    synchronized boolean detach(StreamingEntryGate.Entry exact,FiniteScene3DManualSession<?> session){
        if(!current(exact,session)||!session.detached())return false;
        attached=false;if(session.cleanNoLease())releaseParked(exact,session);return true;
    }
    synchronized boolean releaseParked(StreamingEntryGate.Entry exact,FiniteScene3DManualSession<?> session){
        if(!onUi()||session==null||bound!=session||exact==null||active!=exact||attached||offered!=null||!session.cleanNoLease()||!gate.active(exact)||!gate.finish(exact))return false;
        active=null;bound=null;return true;
    }
"""+s[end:]
(out/"FiniteScene3DEntryHandoff.java").write_text(s)
# Exactly the finite native generated Java ABI (pinned old declaration + same
# substitutions as the reviewed F256 native generator).
p=base/"multi-y-editable-jni/tests/io/opencore/voxelpreview/EditableScene3DPreview.java"
pin(p,"23c96ef3ffafb649693e298c9eadde2a6a20c7076e8cb31a28849ef60cf924ca")
s=rename(p.read_text()).replace("nativeEditable3D","nativeFinite3D").replace('loadLibrary("editable3d")','loadLibrary("finite3d")')
s=once(s,"static native int nativeFinite3DSelect(long s,long g,long r,long d,long o,long selection,int material);",
       "static native int nativeFinite3DCraft(long s,long g,long r,long d,long o,long selection,int recipe,long front,long route,long swap,long attempt);")
(out/"FiniteScene3DPreview.java").write_text(s)
# Actual test source instrumented ONLY at exact existing Info helper: no
# changed native calls, expected values, fixtures or lifecycle.
p=native/"tests/io/opencore/voxelpreview/Finite3DHostTest.java"
s=once(p.read_text(),"long[] v=nativeFinite3DInfo(s);ok(v!=null);","long[] v=nativeFinite3DInfo(s);ok(v!=null);FiniteScene3DActualProbe.accept(v);")
(out/"Finite3DHostTest.java").write_text(s)
shutil.copyfile(native/"tests/io/opencore/voxelpreview/ReviewerFiniteProfiles.java",out/"ReviewerFiniteProfiles.java")
