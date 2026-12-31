#!/usr/bin/env python3
"""Exact source delta and narrow static authority/no transport gates."""
from pathlib import Path
import hashlib,sys
base=Path(sys.argv[1]);stage=Path(sys.argv[2]);p=Path("src/io/opencore/voxelpreview")
a=p/"OriginalScene3DManualActivity.java";names=("PhoneProcessBoundary.java","AndroidPhoneProcessReader.java","PhoneProcessBoundaryFlow.java","PhoneProcessSampleWorker.java")
def files(root):return {str(f.relative_to(root)):hashlib.sha256(f.read_bytes()).hexdigest() for f in root.rglob("*") if f.is_file()}
x,y=files(base),files(stage)
assert set(y)-set(x)=={str(p/n) for n in names} and not set(x)-set(y)
assert {k for k in x if x[k]!=y[k]}=={str(a)}
s=(stage/a).read_text();old=(base/a).read_text();flow=(stage/p/names[2]).read_text();worker=(stage/p/names[3]).read_text()
def body(method):
 start=s.index(method);begin=s.index("{",start);depth=0
 for i in range(begin,len(s)):
  if s[i]=="{":depth+=1
  elif s[i]=="}":
   depth-=1
   if depth==0:return s[begin:i+1]
 raise AssertionError(method)
assert s.count("metrics.start()")==s.count("metrics.end()")==1
assert "metricBoundaryReady()" in body("private void startMetrics(") and "metricBoundaryReady()" in body("private void endMetrics(")
b=body("private boolean metricBoundaryReady(")
assert "!scene.pending(visit)" in b and "!ticker.running()" in b and "!ticker.busy()" in b
b=body("private Object currentMetricScope(")
for k in ("live&&!destroyed","scene.currentGl(visit)","!scene.blocked(visit)","b.fault()!=0","b.pending()","!b.routePresent()","sameIdentity(b)","sameGeneration(b)","sameWindow(b)","sameDefaultRoute(b)"):assert k in b
for method,end in (("public void onRevoking(","scene.onRevoking(lease)"),("private void updateFocus(","scene.foreground(visit,false)"),("protected void onDestroy(","bridge.detachCallbacks()"),("private void retire(","bridge.pauseAndRevoke()")):
 b=body(method);assert "revokeMetrics()" in b and b.index("revokeMetrics()")<b.index(end) and "finally" in b
b=body("private void buildMetrics(")
for k in ("this::startMetrics","this::endMetrics","metrics.cancel()","metrics.reveal()","this::copyMetrics","PhoneProcessSampleWorker.INSTANCE","new AndroidPhoneProcessReader(getApplicationContext())","delivery::post","WeakReference"):assert k in b
assert "setPrimaryClip" in body("private void copyMetrics(") and "metrics.copy()" in body("private void copyMetrics(")
assert "||metricSampling()" in body("private void startPlaying(") and "&&!metricSampling()" in body("private Button actionButton(")
b=body("private void refresh()")
assert "metrics.synchronize()" in b and "idle=live&&!wait&&!interactiveBusy&&!metricSampling()" in b and "refreshMetrics(idle&&gl&&healthy&&!pending&&b.routePresent())" in b
assert "metrics.start()" not in b and "metrics.end()" not in b
# Exact existing engine/owner and action paths; new classes don't execute
# native control or use a network/file writer. No extra scheduled callback.
for k in ("new EglOwnerLoop<>","scene.command(","scene.open(","scene.attach(","scene.closeCpu(","scene.cancelRetired(","ENTRY.offer(","ui.postDelayed(","ticker.start(","System.loadLibrary"):
 assert s.count(k)==old.count(k)
for name in names:
 java=(stage/p/name).read_text()
 for bad in ("java.net.","android.permission","HttpURLConnection","FileOutputStream","postDelayed(","ScheduledExecutor","nativeFrame(","nativeScene","scene.command(","Build.MODEL","getPid(","myPid("):assert bad not in java,(name,bad)
assert flow.count("PhoneProcessBoundary.capture(")==1 and "checkTime(r)" in flow and "MAX_NS" in flow
assert "new ArrayBlockingQueue<Runnable>(1)" in worker and "new ThreadPoolExecutor(1,1" in worker and "Thread.currentThread()==identity.get()" in worker
print("PASS explicit local start/end, exact foreground/scope, pending-sample fence, lifecycle revoke, preview/copy, bounded worker, no timer/native/upload wiring")
