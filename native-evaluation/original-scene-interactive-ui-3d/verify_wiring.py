#!/usr/bin/env python3
"""Static staged Activity/ticker wiring; not UI runtime/interactions."""
from pathlib import Path
import sys
a=(Path(sys.argv[1])/'OriginalScene3DManualActivity.java').read_text()
t=(Path(__file__).resolve().parent/'Scene3DInteractiveTicker.java').read_text()
checks=[
 ("one SurfaceView",a.count("extends SurfaceView")==1 and a.count("new RatioSurface(this)")==1),
 ("unchanged static shared gate","Scene3DEntryHandoff(StreamingPreviewLaunch.GATE)" in a and "entry=ENTRY.claim()" in a),
 ("fixed logical selection", "new Size(160,120),new Size(320,240),new Size(512,384)" in a and "bridge.selectSize(s)" in a),
 ("explicit start choices","startPlaying(Scene3DInteractive.Target.HZ30)" in a and "startPlaying(Scene3DInteractive.Target.HZ60)" in a),
 ("same model token","scene.beginInteractive(visit)" in a and "new Scene3DInteractive.ManualDriver<>(scene,token)" in a),
 ("one Handler schedule","ui.postDelayed(r,delay)" in a and "ui.removeCallbacks(r)" in a and "SystemClock::elapsedRealtimeNanos" in a and "r.posted" in t),
 ("no automatic start lifecycle", "startPlaying" not in a[a.index("private void updateFocus"):a.index("private void refresh")]),
 ("stop before surface listener revoke","stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);if(visit!=null)scene.onRevoking(lease)" in a),
 ("stop before foreground revoke","else{clearManualReceipt();stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);scene.foreground(visit,false);bridge.pauseAndRevoke();" in a),
 ("stop before mandatory destroy","destroyed=true;live=false;stopPlaying(Scene3DInteractive.Stop.LIFECYCLE)" in a and "bridge.detachCallbacks();" in a),
 ("stop before manual retire","stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);bridge.pauseAndRevoke()" in a),
 ("touch only explicit running","if(!live||!ticker.running())" in a and "touch.active(true)" in a and "touch.active(false)" in a),
 ("multi-touch dpad/drag/jump","frame.setMotionEventSplittingEnabled(true)" in a and "touch.down(direction,id)" in a and "touch.drag(heldId" in a and "touch.jump()" in a),
 ("overlay visible only playing","overlayPad.setVisibility(playing?View.VISIBLE:View.GONE)" in a and "overlayRight.setVisibility(playing?View.VISIBLE:View.GONE)" in a),
 ("manual blocked while running/inflight","idle=live&&!wait&&!interactiveBusy" in a and "ticker.busy()" in a),
 ("no direct native/GL/automatic swap",not any(x in a for x in ("GLSurfaceView","eglSwapBuffers","nativeScene","glDraw","Choreographer","putExtra","getIntent()"))),
 ("status not physical FPS","不是FPS" in a and "逻辑提交上限" in a and "REPORT_NS=250_000_000L" in t),
 ("manual fresh receipt exact scope","manualAcceptedBefore+1&&scene.currentAccepted(visit)" in a and "b.generation()==manualGeneration&&b.routeSerial()==manualRoute" in a),
 ("missing pointer cancels intercept","else{touch.cancelLook();intercept(v,touch.engaged());}" in a and "touch.cancel(direction);intercept(v,touch.engaged());" in a),
 ("no new platform actor or network",not any(x in a for x in ("ThreadPoolExecutor","new Thread(","java.net","FileOutputStream","SWD2"))),
]
for name,ok in checks:assert ok,name
print(f"PASS staged interactive Activity static wiring checks={len(checks)}; not Android runtime")
