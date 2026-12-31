#!/usr/bin/env python3
"""Exact source-only finite interaction composition; no Android execution."""
from pathlib import Path
import hashlib,sys,json,re
base,stage=map(Path,sys.argv[1:3]);p=Path("src/io/opencore/voxelpreview")
def files(d):return {str(f.relative_to(d)):hashlib.sha256(f.read_bytes()).hexdigest() for f in d.rglob("*")if f.is_file()}
x,y=files(base),files(stage);g=json.loads((stage.parent/"gate.json").read_text())
checks=0
def ok(b,why):
 global checks
 checks+=1
 if not b:raise AssertionError(why)
added={str(p/"FiniteScene3DInteractiveTicker.java")};changed={str(p/"FiniteScene3DManualActivity.java"),str(p/"FiniteScene3DManualSession.java")}
ok(set(y)-set(x)==added and set(x)<=set(y) and {k for k in x if x[k]!=y[k]}==changed,"only three finite Java changes")
ok(len(list((stage/"src").rglob("*.java")))==88,"exact 88 source roots")
ok(g["added"]=={k:y[k]for k in added} and g["changed"]=={k:{"old":x[k],"new":y[k]}for k in changed},"gate binds exact tree")
ok(x["AndroidManifest.xml"]==y["AndroidManifest.xml"]=="9934ea07bcecb91ea5c7fc206cae3420dd2f243563079e95f75dcd1c53271701","version25 original ID exact manifest unchanged")
def read(n,d=stage):return (d/p/(n+".java")).read_text()
A=read("FiniteScene3DManualActivity");S=read("FiniteScene3DManualSession");T=read("FiniteScene3DInteractiveTicker")
B=read("FiniteScene3DManualActivity",base)
ok("Scene3DTouchInput" in A and y[str(p/"Scene3DTouchInput.java")]==x[str(p/"Scene3DTouchInput.java")],"exact shared pointer reducer")
ok("SystemClock::elapsedRealtimeNanos" in A and A.count("new FiniteScene3DInteractiveTicker<>(")==1,"one explicit owner-bound ticker")
ok("new Handler(Looper.getMainLooper())" in A and "return ui.postDelayed(work,ms);" in A,"single existing main Handler pacing")
ok("if(ticker.start())" in A and A.count("ticker.start()")==1 and "this::startPlaying" in A,"explicit start only")
ok("touch.active(true)" in A and "touch.active(false)" in A and "ACTION_CANCEL" in A and "frame.setMotionEventSplittingEnabled(true)" in A,"bounded touch with lifecycle cancellation")
ok("overlayPad.setVisibility(play?View.VISIBLE:View.GONE)" in A and "enabled(stopOverlay,live&&play)" in A,"explicit controls only during play")
ok("!live||intent!=null||interactiveBusy()" in A and "if(allowExplicitIntent&&!playing()&&!interactiveBusy())advanceIntent()" in A,"manual one-shot excluded while active/settling")
ok(A.count("Action.craft(),false,false")==1 and A.count("Action.edit(action),false,false")==1 and "Action.craft(),true" not in A and "Action.edit(action),true" not in A,"manual stock no auto refresh or mutation")
ok("b.slate()>=2&&scene.canEdit(visit)" in A and "action==2&&b.amber()>0" in A,"finite stock button exact guard")
ok("private void cancelIntent(){intent=null;frameScope=null;}" in A,"nonallocating revoke")
D=A.split("@Override protected void onDestroy(){",1)[1].split("private void enabled",1)[0]
ok(D.index("stopPlaying(")<D.index("scene.foreground(visit,false)")<D.index("bridge.detachCallbacks()")<D.index("ENTRY.detach(entry,scene)")<D.index("ui.removeCallbacks(poll)"),"stop, strict drain, exact detach before poll cleanup")
ok("finally{scene.foreground(visit,false);}" in D and "finally{\n                    try{if(bridge!=null)bridge.detachCallbacks();}" in D,"nested finally holder proof")
ok("if(live&&!play&&pollBudget>0" in A,"main auxiliary metadata poll dormant during interactive")
ok(S.count("new FiniteScene3DRoute(cpuWorker)")==1 and S.count("new FiniteScene3DExecution(route,calls)")==1,"same one native route/worker")
ok("interactive==null&&!manualFrameRequired" in S and "case EDIT:case CRAFT:return canEdit(v)" in S,"stock authority via current handoff and explicit fresh frame")
ok("manualFrameRequired=true;" in S and "got.nativeStatus==0&&route.canEdit()&&(!manualFrameRequired||manualDrawProved)" in S,"only fresh manual accepted result restores after late Stop")
q=S.split("boolean interactiveCommand(",1)[1].split("boolean command(",1)[0]
ok("case ACQUIRE:case DRAW:case PRESENT:break;" in q and "case CONTROL:" in q and "default:return false;" in q,"strict four-action whitelist")
ok("a.a!=1f/30f" in q and "Math.abs(a.d)>.5f" in q and "Math.abs(a.b)>1" in q,"fixed delta, bounded input")
ok("c.surface==null" in q and "route.cancelQueuedMain(c)" in q,"no CPU/disk operation from ticker")
ok("if(i==null){" in S and "if(c.kind==Kind.DRAW)manualDrawProved=got.nativeStatus==0&&route.freshDrawForUi()" in S and "done.accept(exactInteractive(i)&&got!=null?" in S,"held post-stop result cannot reauthorize stock")
ok("interactive=null;manualFrameRequired=true;" in S and "explicitQuiescentStop&&exactInteractive(i)&&pending==null&&i.acceptedFrame!=null&&i.acceptedFrame==route.state()&&route.canEdit()" in S,"exact lifecycle revoke/quiescent Stop")
ok("(kind!=Kind.PRESENT||!manualFrameRequired||manualDrawProved)" in S and "(!manualFrameRequired||manualDrawProved)&&currentGl" in S,"late interactive DRAW cannot be manually presented")
ok("if(c.kind!=Kind.PRESENT){manualFrameRequired=true;manualDrawProved=false;}" in S and "port=p;lease=exact;owner=null;retireRequested=false;manualFrameRequired=true;manualDrawProved=false;" in S and "observer=o;manualFrameRequired=true;manualDrawProved=false;" in S,"manual mutation, attach, and new visit invalidate latch")
ok("private FiniteScene3DInfo acceptedFrame;" in S and "i.acceptedFrame=got.state;" in S and "got.state!=null&&got.state==route.state()&&route.canEdit()" in S,"exact actual accepted frame identity in current token")
ok("i.acceptedFrame=null;return glCommand(i.visit,c,i,done)" in S and "if(interactive!=null)interactive.acceptedFrame=null;" in S and "i.acceptedFrame=null;\n        interactive=null" in S,"clear prior token frame before dispatch/end/retire")
ok("reason==Stop.USER&&!fault&&quiescent&&r.accepted>0" in T,"zero newly accepted swaps never authorize manual stock")
ok("r.inflight||r.chain!=null" in T and "r.ticket!=null" in T and "active!=r||r.ticket!=t" in T,"one chain and exact timer")
ok("r.dropped=add(r.dropped,due-1)" in T and "STEP_SECONDS=1f/30f" in T,"drop old steps, fixed30Hz simulation")
ok("!a.sameDurable(b)||!a.sameSelection(b)||!a.sameAttempts(b)||!a.sameDisk(b)" in T,"full F256 paired durable + inventory/attempt receipt unchanged")
ok("r.coalesced=inc(r.coalesced)" in T and "Math.max(-.5f,Math.min(.5f" in T,"bounded coalesced input")
ok(not re.search(r"Action\.(craft|edit|select|teleport|shift)\(|Kind\.(SAVE|RECONCILE|STAGE|COMMIT|CRAFT|EDIT)\b",T),"ticker cannot issue stock/disk/window")
ok("getApplicationContext()" in A and "ENTRY.current(exact,process)" in A and "process.loop.shutdownClean(1000)" in A,"unchanged exact process lifetime")
ok("System.loadLibrary" not in A+S+T and not re.search(r"\bstatic native\b",A+S+T),"no new native API or loader")
for f in ["MainActivity","LauncherActivity","StreamingEntryGate","FiniteScene3DPreview","FiniteScene3DRoute","FiniteScene3DInfo","FiniteScene3DActionProof","FiniteScene3DOwnerPort","EglOwnerLoop","SurfaceHolderEglBridge","EditableScene3DInteractiveTicker"]:
 ok(read(f)==read(f,base),"unchanged "+f)
print("PASS",checks,"exact .25 finite interactive source-only wiring checks")
