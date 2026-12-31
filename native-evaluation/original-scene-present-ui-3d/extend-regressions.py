#!/usr/bin/env python3
"""Adapt frozen offscreen test only in scratch for additive route regression."""
from pathlib import Path
import hashlib,sys
here=Path(__file__).resolve().parent;out=Path(sys.argv[1])
base=here.parent/'original-scene-ui-3d'/'Scene3DRouteHostTest.java'
assert hashlib.sha256(base.read_bytes()).hexdigest()=='0dbb5ba46058ce578063c62aece5ea9b3e85b49dc4b7033d82f290975860eb97'
t=base.read_text().replace('Scene3DInfo','Scene3DPresentInfo').replace('Scene3DJniAdapter','Scene3DPresentJniAdapter').replace('nativeSceneInfo','nativeScenePresentInfo')
def one(a,b):
 global t
 assert t.count(a)==1,(a,t.count(a))
 t=t.replace(a,b)
one('''ok(create(slot));
        AttachTicket t=r.prepareAttach(160,120);ok(t!=null&&r.prepareAttach(160,120)==null);''','''ok(create(slot));SurfaceScope scope=r.selectSurface(160,120);
        ok(scope!=null);AttachTicket t=r.prepareAttach(scope);ok(t!=null&&r.prepareAttach(scope)==null);''')
one('''r.reconcileRetirement()&&r.ownerContext()==null&&!r.blocked());''','''r.reconcileRetirement()&&r.ownerContext()==null&&!r.blocked()&&r.surfaceActuallyDestroyed(c.surface()));''')
one('''ok(destroy(0));r.foreground(true);
        ok(r.authoritative().pending()''','''ok(destroy(0)&&r.surfaceActuallyDestroyed(c2.surface()));r.foreground(true);
        ok(r.authoritative().pending()''')
one('''r.releaseGl(c)==0&&destroy(0));r.foreground(true);CpuTicket close''','''r.releaseGl(c)==0&&destroy(0)&&r.surfaceActuallyDestroyed(c.surface()));r.foreground(true);CpuTicket close''')
one('''ok(create(0));AttachTicket t=r.prepareAttach(160,120);a.mutateCreate=true;''','''ok(create(0));SurfaceScope scope=r.selectSurface(160,120);AttachTicket t=r.prepareAttach(scope);a.mutateCreate=true;''')
# Other prepareAttach(w,h)==null assertions are deliberately now exact selection gate.
t=t.replace('r.prepareAttach(160,120)==null','r.selectSurface(160,120)==null').replace('exact Info112 reports','exact atomic Info132 reports (pinned offscreen regression)')
assert 'prepareAttach(160,120)' not in t
(out/'Scene3DRouteHostTest.java').write_text(t)
native=here.parent/'original-scene-present-jni-3d'/'tests/io/opencore/voxelpreview/Scene3DPresentHostTest.java'
n=native.read_text()
old='long[] v=nativeScenePresentInfo(s);ok(v!=null&&v.length==132&&v[1]==s&&v[112]==1,"extended atomic report");'
assert n.count(old)==1
(out/'Scene3DPresentHostTest.java').write_text(n.replace(old,old+'if(Scene3DPresentInfo.checked(v,s)==null)throw new AssertionError("strict present parser refused actual native report");'))
