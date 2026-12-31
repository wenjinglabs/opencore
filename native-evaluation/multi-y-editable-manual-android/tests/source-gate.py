#!/usr/bin/env python3
"""Independent static candidate boundary check; no Android run/network."""
from pathlib import Path
import re,sys,json,hashlib,xml.etree.ElementTree as E
root=Path(sys.argv[1]);base=Path(sys.argv[2]);s=root/"android/src/io/opencore/voxelpreview";p=json.loads((root/"source-gate.json").read_text())
a=(s/"EditableScene3DManualActivity.java").read_text();f=(s/"EditableScene3DForm.java").read_text();intent=(s/"EditableScene3DManualIntent.java").read_text();jni=(s/"EditableScene3DPreview.java").read_text()
assert len(p["added"])==12 and set(p["replaced"])=={"EglOwnerLoop.java","StreamingEntryGate.java"}
for name,digest in p["sha256"].items():assert hashlib.sha256((s/name).read_bytes()).hexdigest()==digest
assert (root/"android/AndroidManifest.xml").read_bytes()==(base/"AndroidManifest.xml").read_bytes()
assert (s/"LauncherActivity.java").read_bytes()==(base/"src/io/opencore/voxelpreview/LauncherActivity.java").read_bytes()
assert jni.count('System.loadLibrary("voxelpreview")')==1 and 'System.loadLibrary("editable3d")' not in jni
methods=re.findall(r"static native \S+ (nativeEditable3D\w+)\(",jni);assert len(methods)==len(set(methods))==26
assert all("static native " not in (s/name).read_text() for name in p["added"] if name!="EditableScene3DPreview.java")
assert all(t not in a+f+intent for t in ["getIntent(", "getExtras(", "getStringExtra(", "java.io.File", "getFilesDir(", "HttpURLConnection", "java.net.", "INTERNET", "GLSurfaceView(", "System.loadLibrary(", "nativeEditable3D", "SharedPreferences", "startService("])
assert a.count("ENTRY.offer(resume)")==1 and a.count("ENTRY.claim()")==1 and 'new Intent(from,EditableScene3DManualActivity.class)' in a
assert 'ThreadPoolExecutor(1,1,0,TimeUnit.MILLISECONDS,new ArrayBlockingQueue<Runnable>(1)' in a and 'identity.compareAndSet(null,t)?t:null' in a
assert 'if(!mainHandler.post(work))throw new RejectedExecutionException' in a and 'Context app=context.getApplicationContext()' in a
assert re.search(r'try\{scene.foreground\(visit,false\);\}\s*finally\{try\{bridge.pauseAndRevoke\(\);',a) and re.search(r'try\{scene.foreground\(visit,false\);\}\s*finally\{\s*try\{if\(bridge!=null\)bridge.detachCallbacks\(\);',a)
assert 'boolean detached=scene.detach(visit)' in a and 'if(detached&&entry!=null)ENTRY.detach(entry,scene.cleanNoLease())' in a
assert 'releaseParked(parked,true)' in a and 'process.cleanNoLease()' in a
assert 'visibleModal!=scene.modal(visit)' in a and 'scene.confirm(visit,exact,decision)' in a and 'AlertDialog' not in a
assert 'scene.canEdit(visit)' in a and 'Action.edit(action)' in a and a.count('()->edit(')==2
assert 'onRevoking(SurfaceLease<Surface> lease){cancelIntent()' in a and 'frameScope=new Object()' in a
assert 'if(allowExplicitIntent)advanceIntent()' in a and 'pollBudget--;refresh(false)' in a
assert 'Next.DRAW?Kind.DRAW:next==EditableScene3DManualIntent.Next.PRESENT?Kind.PRESENT:Kind.STAGE' in a
assert 'enum Next { WAIT,DRAW,PRESENT,STAGE,DONE,STOP }' in intent
assert 'Action.simple(Kind.SAVE)' in a and a.count('Action.simple(Kind.SAVE)')==1
assert 'Action.simple(Kind.RECONCILE)' in a and a.count('Action.simple(Kind.RECONCILE)')==1
assert 'scene.open(visit,exact)' in a and a.count('scene.open(visit,exact)')==1
assert 'scene.attach(visit,exact)' in a and a.count('scene.attach(visit,exact)')==1
assert 'java.net' not in (s/"EditableScene3DJniCalls.java").read_text()
print("PASS exact 12/2 source scope, native26 sole library and shared gate, trusted app CPU worker, foreground/retirement/one-use modal/frame/edit and no automatic save/open/placement/privacy static gates")
