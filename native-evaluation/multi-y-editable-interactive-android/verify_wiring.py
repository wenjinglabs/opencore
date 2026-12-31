#!/usr/bin/env python3
"""Exact source diff and narrow static wiring gate; not Android runtime proof."""
from pathlib import Path
import hashlib,sys
base=Path(sys.argv[1]);stage=Path(sys.argv[2]);p=Path("src/io/opencore/voxelpreview")
a=p/"EditableScene3DManualActivity.java";m=p/"EditableScene3DManualSession.java";t=p/"EditableScene3DInteractiveTicker.java"
def files(root):return {str(f.relative_to(root)):hashlib.sha256(f.read_bytes()).hexdigest() for f in root.rglob("*") if f.is_file()}
x,y=files(base),files(stage)
assert set(y)-set(x)=={str(t)} and not set(x)-set(y)
assert {k for k in x if x[k]!=y[k]}=={str(a),str(m)}
assert x["AndroidManifest.xml"]==y["AndroidManifest.xml"]
s=(stage/a).read_text();old=(base/a).read_text()
def body(method):
 start=s.index(method);begin=s.index("{",start);n=0
 for i in range(begin,len(s)):
  if s[i]=="{":n+=1
  elif s[i]=="}":
   n-=1
   if n==0:return s[begin:i+1]
 raise AssertionError(method)
b=body("private void setupInteractive(")
assert b.count("new EditableScene3DInteractiveTicker<>(")==1
assert "SystemClock::elapsedRealtimeNanos" in b and "ui.postDelayed(work,ms)" in b and "ui.removeCallbacks(work)" in b
assert "ticker.move(s,f)" in b and "ticker.look(x,y)" in b and "ticker.jump()" in b
for method in ("private void setupInteractive(","private Button holdButton(","private void interactiveChanged(","private void updateInteractiveStatus("):
 b=body(method)
 assert not any(x in b for x in ("Action.edit(","Kind.EDIT","native","Kind.SAVE","scene.open(","scene.attach(", "scene.command(")) or method=="private void setupInteractive("
assert "Action.edit(" not in body("private void setupInteractive(") and "scene.command(" not in body("private void setupInteractive(") and "scene.open(" not in body("private void setupInteractive(")
assert "MotionEvent.ACTION_CANCEL" in body("private void setupInteractive(") and "touch.cancelLook()" in body("private void setupInteractive(")
assert "MotionEvent.ACTION_CANCEL" in body("private Button holdButton(") and "touch.cancel(direction)" in body("private Button holdButton(")
assert s.count("ticker.start()")==1 and "touch.active(true)" in body("private void startPlaying(") and "if(ticker.start())" in body("private void startPlaying(")
assert "ticker.stop(reason)" in body("private void stopPlaying(") and "finally{try{clearTouch();}" in body("private void stopPlaying(")
assert "stoppingLifecycle|=lifecycle" in body("private void stopPlaying(") and "!stoppingLifecycle" in body("private void interactiveChanged(")
for method,barrier in (("private void updateFocus(","bridge.pauseAndRevoke()"),("protected void onDestroy(","bridge.detachCallbacks()"),("private void retire()","bridge.pauseAndRevoke()"),("public void onRevoking(","scene.onRevoking(lease)")):
 b=body(method);assert b.index("stopPlaying(EditableScene3DInteractiveTicker.Stop.LIFECYCLE)")<b.index(barrier) and "finally" in b
assert s.count("Action.edit(")==old.count("Action.edit(")==1
assert "!interactiveBusy()&&scene.canEdit(visit)" in body("private void edit(")
for method in ("private void action(","private void refreshPicture(","private void stageRemaining("):
 assert "interactiveBusy()" in body(method)
b=body("private void refresh(boolean")
assert "interactiveWait=interactiveBusy()" in b and "||interactiveWait" in b and "ordinary=live&&!busy" in b
assert "enabled(remove,ordinary&&scene.canEdit(visit))" in b and "enabled(place,ordinary&&scene.canEdit(visit))" in b
assert "overlayPad.setVisibility(play?View.VISIBLE:View.GONE)" in b and "enabled(stopInteractive,live&&play)" in b
assert "if(live&&!play&&pollBudget>0" in b
assert "ui.removeCallbacks(poll);pollPosted=false;pollBudget=100;" in body("private void startPlaying(")
# Lifecycle preserves existing exact private CPU/GL route and manifest; no
# new permission, native declaration, worker, launcher/entry or file writer.
for string in ("System.loadLibrary","static native ","new EglOwnerLoop<>","new ThreadPoolExecutor(","ENTRY.offer(", "scene.confirm(", "scene.detach("):
 assert s.count(string)==old.count(string)
print("PASS exact opt-in Start/Stop, gesture-only control, manual one-click edit gate, old owner/CPU/entry and mandatory lifecycle wiring")
