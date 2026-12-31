#!/usr/bin/env python3
"""Generate only isolated identity/lifecycle seam additions from frozen sources."""
from pathlib import Path
import hashlib,sys
here=Path(__file__).resolve().parent
out=Path(sys.argv[1]).resolve()
base=here.parent
if out.is_relative_to(base.parent):raise SystemExit("generated output must be outside repository")
out.mkdir(parents=True,exist_ok=True)
if any(out.iterdir()):raise SystemExit("explicit empty scratch output required")
pins={
 base/'original-scene-android-egl-loop/EglOwnerLoop.java':'ac26d42b3a5f62dafb145ff13cf123a49f47c03587e033507a87c2f2ba4f818b',
 base/'multi-y-editable-ui-3d/EditableScene3DRoute.java':'75f9135a35df5f7619a1b61b2f560c285a466e2dd4a181d8adaf316cbeb2bf80',
 base/'multi-y-editable-ui-3d/EditableScene3DInfo.java':'71282587e9a6e7acd4ac34a5ddd29338dce5b10873aea1d054a4f767ea28334a',
 base/'original-scene-android-egl-loop/AndroidDisplayRef.java':'2df7f92480d53beb4ddcfd3683246543f7a2f7b5bafeb4982c26b77a19ea46b4',
 base/'original-scene-android-egl-loop/EglOwnerLoopTest.java':'4430e901082afcbf02effb30036d1036b879203bc0fe45a3a6849abdeec467a6',
 base/'multi-y-editable-ui-3d/EditableScene3DInfoTest.java':'a28cf8d5c5f79e7627e823765f781aacd87f44ed7ec120efbc6c260415aef0bd',
 base/'multi-y-editable-ui-3d/EditableScene3DRouteTest.java':'64418c86d316e62bf4f5170220ff60b3f53872981bdae96f854634d1ce9ad362',
 base/'multi-y-editable-ui-3d/EditableScene3DHostRouteTest.java':'6ac93c4d1a83307ab9ace3e074d680dc76f5750e0aaa6e69e5e6ec8ab6586359',
 base/'multi-y-editable-jni/tests/io/opencore/voxelpreview/EditableScene3DPreview.java':'23c96ef3ffafb649693e298c9eadde2a6a20c7076e8cb31a28849ef60cf924ca',
}
for p,digest in pins.items():
 if hashlib.sha256(p.read_bytes()).hexdigest()!=digest:raise SystemExit("frozen dependency digest mismatch "+p.name)
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit("source anchor mismatch")
 return s.replace(a,b,1)
loop=(base/'original-scene-android-egl-loop/EglOwnerLoop.java').read_text()
loop=once(loop,'    boolean onOwnerThread(){return Thread.currentThread()==thread;}','''    boolean onOwnerThread(){return Thread.currentThread()==thread;}
    /** Package-private identity only, no EGL/native/cleanup authority. The
     * editable route binds this exact existing worker for equality checks;
     * never interrupt, join or manage the returned thread. */
    Thread ownerThreadForLease(SurfaceLease<S> exact){
        synchronized(monitor){return exact!=null&&exact.loop==this&&available==exact&&!exact.revoked&&run==null&&!quarantine&&!shutdown?thread:null;}
    }''')
route=(base/'multi-y-editable-ui-3d/EditableScene3DRoute.java').read_text()
route=once(route,'private boolean foreground=false,destroyed=false,quarantined=false,revoked=false,actualDestroyed=false;','private boolean foreground=false,destroyed=false,quarantined=false,revoked=false,actualDestroyed=false,surfaceClean=false;')
route=once(route,'!size(width,height)||generationHigh==Long.MAX_VALUE)return null;', '!size(width,height)||generationHigh==Long.MAX_VALUE||serial==Long.MAX_VALUE||visit==Long.MAX_VALUE)return null;')
route=once(route,'surface=new Surface(owner,++generationHigh,width,height);revoked=actualDestroyed=false;','surface=new Surface(owner,++generationHigh,width,height);revoked=actualDestroyed=surfaceClean=false;')
start=route.index('    /** Trusted adapter ONLY after actual EGL')
end=route.index('    private Command issue(',start)
route=route[:start]+'''    /** Exact EGL worker may revoke its own route for driver failure or
     * owner-loop retirement. No UI consent, command dispatch or disk authority. */
    synchronized boolean revokeSurfaceFromOwner(Surface exact){
        if(exact==null||surface!=exact||Thread.currentThread()!=exact.owner)return false;
        if(!revoked){revoked=true;revokeView();}return true;
    }
    synchronized boolean cancelQueuedMain(Command c){
        if(!ui()||c==null||queued!=c||c.teardown)return false;
        queued=null;return true;
    }
    synchronized boolean cancelQueuedOwner(Surface exact,Command c){
        if(exact==null||surface!=exact||Thread.currentThread()!=exact.owner||c==null||c.surface!=exact||queued!=c||c.teardown)return false;
        queued=null;return true;
    }
    /** Current exact known-result readback dispatch only; not a native
     * mutation permit. Caller may read Info, never invoke command again. */
    synchronized Dispatch knownReadback(Surface exact){
        if(unresolved==null||knownStatus==null||quarantined||Thread.currentThread()!=unresolved.thread||
                unresolved.command.surface!=exact||exact!=null&&surface!=exact)return null;
        return unresolved;
    }
    synchronized long knownReadbackLease(Dispatch d){
        return d!=null&&unresolved==d&&knownStatus!=null&&Thread.currentThread()==d.thread?lease:0;
    }
    private void clearFullyRetired(){
        if(surfaceClean&&actualDestroyed&&unresolved==null&&!quarantined&&state!=null&&state.generation()==0){
            surface=null;revoked=actualDestroyed=surfaceClean=false;
        }
    }
    /** Known context destruction may exist while actual surface cleanup is
     * unverified. Permit explicit native ContextLost, but retain the old
     * Java surface reservation until separately proved full EGL cleanup. */
    synchronized boolean afterActualContextDestroyed(Surface exact){
        if(exact==null||surface!=exact||Thread.currentThread()!=exact.owner||!revoked||queued!=null||inFlight!=null)return false;
        actualDestroyed=true;freshDraw=freshAccepted=null;return true;
    }
    /** Full actual unbind/context/surface/thread-owner cleanup proof from
     * trusted adapter, never a timeout or a guessed numeric handle. */
    synchronized boolean afterActualTeardown(Surface exact){
        if(!afterActualContextDestroyed(exact))return false;
        surfaceClean=true;clearFullyRetired();return true;
    }
    /** Trusted outer scheduler has exact clean NO_NATIVE drain proof and
     * no native attach reservation. The UI validates that proof before this
     * method. Only the unused Java scope may be cleared. */
    synchronized boolean finishUnusedSurface(Surface exact){
        if(!ui()||exact==null||surface!=exact||!revoked||!idle()||quarantined||
                state==null||state.generation()!=0||state.lastGeneration()>=exact.generation)return false;
        surface=null;revoked=actualDestroyed=surfaceClean=false;return true;
    }
    synchronized boolean scopeCurrent(Surface exact){return exact!=null&&surface==exact;}
    synchronized boolean freshDrawForUi(){return ready()&&freshDraw==state&&state!=null&&state.frontEligible();}
''' +route[end:]
route=once(route,'if(c.kind==Kind.CONTEXT_LOST&&status==0&&actualDestroyed){surface=null;revoked=actualDestroyed=false;}','if(c.kind==Kind.CONTEXT_LOST&&status==0)clearFullyRetired();')
route=once(route,'if(actualDestroyed&&state!=null&&state.generation()==0){surface=null;revoked=actualDestroyed=false;}','clearFullyRetired();')
(out/'EglOwnerLoop.java').write_text(loop)
(out/'EditableScene3DRoute.java').write_text(route)
(out/'EditableScene3DInfo.java').write_bytes((base/'multi-y-editable-ui-3d/EditableScene3DInfo.java').read_bytes())
