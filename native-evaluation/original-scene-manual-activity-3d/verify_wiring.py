#!/usr/bin/env python3
"""Static source wiring checks, not an Activity runtime test."""
from pathlib import Path
here=Path(__file__).resolve().parent
a=(here/'OriginalScene3DManualActivity.java').read_text()
s=(here/'Scene3DManualSession.java').read_text()
e=(here/'Scene3DEntryHandoff.java').read_text()
checks=[
 ('one SurfaceView subclass',a.count('extends SurfaceView')==1 and a.count('new RatioSurface(this)')==1),
 ('explicit non-extra intent','new Intent(from,OriginalScene3DManualActivity.class)' in a and 'putExtra' not in a and 'getIntent()' not in a),
 ('claim before process','entry=ENTRY.claim();' in a and a.index('entry=ENTRY.claim();')<a.index('p=process();')),
 ('shared gate/executor','new Scene3DEntryHandoff(StreamingPreviewLaunch.GATE)' in a and 'StreamingPreviewLaunch.CPU' in a),
 ('explicit new vs resume','launch(from,false)' in a and 'launch(from,true)' in a and 'ENTRY.offer(resume)' in a),
 ('exact manual dimensions','new Size(160,120),new Size(320,240),new Size(512,384)' in a and 'bridge.selectSize(s)' in a),
 ('explicit size match','selected.equals(exact.size)' in a),
 ('early pause then super','resumed=false;updateFocus();super.onPause()' in a and 'scene.foreground(visit,false);bridge.pauseAndRevoke()' in a),
 ('strict destroy before detach','bridge.detachCallbacks();' in a and 'scene.detach(visit)' in a and a.index('bridge.detachCallbacks();')<a.index('scene.detach(visit)')),
 ('no EGL/native draw/swap direct',not any(x in a for x in ('GLSurfaceView','eglSwapBuffers','nativeScene','glDraw','Choreographer'))),
 ('async main always post','if(!h.post(work))' in a and 'whenCompleteAsync' in s and '.whenComplete(' not in s and 'runOnUiThread' not in a),
 ('manual explicit command actions',all(x in a for x in ('Action.simple(DEFAULT_ACQUIRE)','Action.simple(DRAW)','Action.simple(PRESENT_DEFAULT)','Action.simple(STAGE)','Action.simple(COMMIT)','Action.simple(CANCEL)','Action.shift(','Action.look(','Action.step('))),
 ('no copy/teleport/storage UI',not any(x in a for x in ('COPY_CREATE','TELEPORT','SWD2','FileOutputStream','java.net','nativeScene'))),
 ('fresh receipt guard','p.takeForUi(loop,o,c,result)' in s and 'route.hasFreshAcceptedSwap()' in s and 'pending==null&&!route.busy()&&route.hasFreshAcceptedSwap()' in s),
 ('exact gate release proof','process.cleanNoLease()' in a and 'scene.cleanNoLease()' in a and 'route.lease()==0&&route.authoritative()==null&&loop.canDispose()' in s),
 ('strict drain proof identity','proof!=loop.drainProof(lease)' in s and 'port.finishCleanNoNative(proof)' in s),
 ('parked gate exact mode','StreamingEntryGate.Mode.SCENE3D' in e and 'gate.active(active)' in e and 'gate.finish(exact)' in e),
 ('no FPS claim','不代表物理显示或 FPS' in s or '不代表物理显示或 FPS' in s.replace(' ',''))
]
for name,condition in checks:assert condition,name
print(f'PASS static Activity wiring checks={len(checks)}; not Android runtime')
