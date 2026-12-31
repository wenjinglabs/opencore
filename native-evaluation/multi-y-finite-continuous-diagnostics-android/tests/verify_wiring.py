#!/usr/bin/env python3
from pathlib import Path
import sys,re,xml.etree.ElementTree as ET
base,a=map(Path,sys.argv[1:]);p=a/"src/io/opencore/voxelpreview"
act=(p/"FiniteScene3DManualActivity.java").read_text();ticker=(p/"FiniteScene3DInteractiveTicker.java").read_text();model=(p/"FiniteContinuousMetrics.java").read_text()
checks=0
def ok(b): 
 global checks
 assert b;checks+=1
ok((a/"AndroidManifest.xml").read_bytes()==(base/"AndroidManifest.xml").read_bytes())
ok(len(list((a/"src").rglob("*.java")))==89)
ok("getPackageManager().getPackageInfo(getPackageName(),0).versionName" in act)
ok(act.count("startPlaying(true)")==1 and act.count("startMeasured(actualVersion)")==1)
ok("if(measure?ticker.startMeasured(actualVersion):ticker.start())" in act)
ok(act.count("setPrimaryClip(")==1 and "this::copyMeasurement" in act and "this::previewMeasurement" in act)
ok("shownMeasurement!=ticker.measurementReport()" in act and "shownMeasurement=ticker.measurementReport()" in act)
ok("if(!live||interactiveBusy()||ticker==null" in act)
ok("cancelIntent();visibleModal=null;shownMeasurement=null; // nonallocating, before mandatory drain" in act)
ok("if(shownMeasurement==null&&measurementText.getText().length()!=0)" in act)
ok('return start(null);' in ticker and 'new FiniteContinuousMetrics(measuredVersion' in ticker)
ok(ticker.index('new FiniteContinuousMetrics(measuredVersion')<ticker.index('manual.beginInteractive(visit)'))
ok('a.kind==Kind.DRAW)r.metrics.beginDraw(readClock())' in ticker)
ok(ticker.index('!transition(before,after,a,result.status)')<ticker.index('r.metrics.accepted(readClock(),r.accepted)'))
ok('manual.interactiveSnapshot(r.token)==r.committed;' in ticker and 'else if(!measuredCurrent||!manual.canEdit(visit))why=FiniteContinuousMetrics.Invalid.AUTHORITY;' in ticker)
ok(ticker.index('manual.endInteractive(r.token')<ticker.index('r.metrics.finish(readClock()'))
ok(model.count('new long[MAX]')==1 and model.count('Arrays.sort(times,0,count)')==1)
ok("times[count++]=elapsed" in model)
ok("if(report!=null||invalid!=null)return false" in model)
ok("times=null;drawStart=-1;" in model)
ok(all(x not in model for x in ["native ", "android.", "java.net", "java.io", "System.gc", "seed()", "session()", "Digest"]))
ok("action(FiniteScene3DManualSession.Action.craft(),false,false)" in act and "action(FiniteScene3DManualSession.Action.edit(action),false,false)" in act)
ok("finally{try{bridge.pauseAndRevoke();}finally{ui.removeCallbacks(poll);pollPosted=false;}}" in act)
ok(not any(x in model+ticker for x in ["HttpURLConnection","FileOutputStream","SharedPreferences","Socket","Clipboard"]))
print(f"PASS {checks} exact source lifecycle, opt-in measurement/read-only/clipboard/native route boundaries")
