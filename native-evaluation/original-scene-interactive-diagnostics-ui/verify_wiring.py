#!/usr/bin/env python3
"""Source-level integration gates only, no Android lifecycle runtime claim."""
import sys
from pathlib import Path
R=Path(__file__).resolve().parent;P=Path(sys.argv[1]);a=(P/'OriginalScene3DManualActivity.java').read_text();m=(P/'Scene3DManualSession.java').read_text();ui=(R/'activity-diagnostics.inc').read_text();s=(R/'session-diagnostics.inc').read_text();checks=0
def req(v):
 global checks
 if not v:raise AssertionError('wiring check '+str(checks+1))
 checks+=1
def once(text,q):req(text.count(q)==1)
for q in ['new OwnedEglPerfWindow.Config(DIAGNOSTIC_SWAPS,DIAGNOSTIC_OPS,DIAGNOSTIC_LIMIT)', 'd.observer=d.p.armDiagnostics(d.o,d.scope,diagnosticsWarmup,', 'd.observer.takeForUi(d.scope,true,o,c,result,accepted)', 'd.p.revokeDiagnosticsVisit(d.scope)', 'd.p.clearDiagnostics(d.observer,d.scope)', 'diagnosticsWarmup.snapshot==route.authoritative()', 'now-d.start>=DIAGNOSTIC_LIMIT']:
 once(m,q)
req(m.index('Completion accepted=sameFocus(v,epoch)&&owner==o&&error==null?p.takeForUi(loop,o,c,result):null;')<m.index('diagnosticsOnResult(i,p,o,c,result,accepted);')<m.index('if(done!=null)done.accept(exactInteractive(i)&&accepted!=null?'))
req('else if(!active){leaveDiagnostics();focusEpoch=null;interactive=null;}' in m)
req('if(lease!=null&&lease==portLease&&port!=null){leaveDiagnostics();interactive=null;' in m)
req('leaveDiagnostics();boolean scopeCleared=proof.mode!=RetireMode.NO_NATIVE' in m)
req('return false;leaveDiagnostics();visit=null;observer=null;return true;' in m)
req('leaveDiagnostics();return interactive=new Interactive(v,focusEpoch,port,owner);' in m)
req('if(i!=null&&i==interactive){leaveDiagnostics();interactive=null;}' in m)
req('if(!loop.currentOwner(o)){leaveDiagnostics();owner=null;interactive=null;' in m)
req('stopPlaying(Scene3DInteractive.Stop reason){abortLocalDiagnostics();clearTouch();if(ticker!=null)ticker.stop(reason);}' in a)
req('else{clearManualReceipt();stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);scene.foreground(visit,false);bridge.pauseAndRevoke();' in a)
req('onRevoking(SurfaceLease<Surface> lease){clearManualReceipt();stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);' in a)
req('destroyed=true;live=false;stopPlaying(Scene3DInteractive.Stop.LIFECYCLE);' in a)
req('if(touch!=null&&!playing)clearTouch();refreshLocalDiagnostics(playing);' in a)
req('armDiagnostics=button("明确采样",this::armLocalDiagnostics)' in a and 'scene.armDiagnostics(visit,SystemClock::elapsedRealtimeNanos,new OwnedEglPerfWindow.Clock()' in ui)
req('new OwnedEglPerfWindow.Clock()' not in m and 'android.os.Debug.threadCpuTimeNanos()' in ui)
req('previewDiagnostics=button("查看历史诊断",this::previewLocalDiagnostics)' in a and 'copyDiagnostics=button("主动复制",this::copyLocalDiagnostics)' in a)
req('diagnosticPreview.setText(sealed)' in ui and 'diagnosticPreview.setText("")' in ui and 'if(diagnosticShown!=null&&diagnosticShown!=sealed)clearDiagnosticsPreview();' in ui)
req(ui.index('if(scene.diagnosticsReport(visit)!=diagnosticShown)')<ui.index('clipboard.setPrimaryClip('));once(a,'clipboard.setPrimaryClip(')
req('if(!live||visit==null||ticker==null||!ticker.running()||!diagnosticPreviewOpen||diagnosticShown==null)return;' in ui)
req('armDiagnostics.setEnabled(live&&playing&&!scene.hasDiagnostics(visit));' in ui)
req('if(!live||!playing){abortLocalDiagnostics();}' in ui)
for forbidden in ['.post(','.postDelayed(','new Thread','new Handler','Executor','nativeRun','System.load','HttpURLConnection','URLConnection','http://','https://','FileOutputStream','ACTION_SEND','route.prepare(','route.execute','loop.command(','takeCompletion(','api.command(','api.info(']:
 req(forbidden not in ui and forbidden not in s)
print('PASS static source wiring checks='+str(checks)+'; explicit arm/one receipt/lifecycle/preview/copy, no extra task/native/network')
