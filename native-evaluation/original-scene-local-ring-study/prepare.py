#!/usr/bin/env python3
"""Join pinned exact local ring and existing full default-color renderer."""
import argparse,hashlib,json,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent;L=D/'section-pose-local-ring';E=D/'original-scene-egl-present';F=D/'original-scene-front-blit';S=D/'section-scene-transition-3d';O=D/'original-scene-service-3d'
PINS={
 L/'prepare.py':'616d787beb654b39716d3af919c15301f011735c42f590cadc4ae34b123721d5',
 L/'ring.rs':'460c5a8e760494b648540aba6644c1a13fc03d715584b664f0fb6d1b922d2c13',
 L/'budget_ring.rs':'7db38a1b87cdea794fc83e28b6ad4b7707f3befd178d288f488bb946af6000f8',
 L/'study.rs':'382ef388604b40be3ad7703490abfaa680ca0cdeaafe728a07075c5a17c26c72',
 E/'prepare.py':'03ac17cc00d4923e0e673996d6dc90c2501d7d27706f6b71329a37c8addbf560',
 E/'default-present.rs':'0fcc797a82cdf1b52aa9947ef2b9658210680e95761dce6b8a69f84ce263826a',
 E/'service-present.rs':'51c511b2ac33551ed58971d7b67b0c3292363abffbdd8313bd478605a185d2e7',
 E/'pbuffer.rs':'3ffc71691819b6cbb497a83c4f4762f74e17ff4aa922b9f29d541d268ec4aaaf',
 F/'prepare.py':'9e6f65f599493657b542a404b347a0080fa456ae3615dc757ac8d19264343698',
 F/'modules-copy.rs':'660b832a92257d4e3f2bd06f82ad1f72fdf8556487946934cf7eae09dabc16ba',
 F/'fixture-copy.rs':'88a996f2df484e71341e4a46153b19b92895f88a848d659e08191599935ad6f6',
 F/'capture-copy.rs':'e27f07fa56e1f3f0cd950258a3784c7672fc85391aad70a4ada80c4f5590223a',
 S/'scene_view.rs':'611bf644ad1b5710399848e054b0f8e7b3d6eece4bf380e9b99460bde3062b13',
 O/'presenter.rs':'3e11c5758d148a215fcce0592f90758b1da3f0fc7b4ed0ea1bbf2281c5dfee1d',
 O/'service.rs':'51a5868aaa6fd2969c00f99c26bd19c19dd5341bec926dba93ba19c8a22e832e',
 O/'original.rs':'c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f',
}
def change(s,a,b):
 if s.count(a)!=1:raise SystemExit('approved source context mismatch')
 return s.replace(a,b)
def append(p,s):
 with p.open('a')as f:f.write(s)
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source pin mismatch')
 subprocess.run([sys.executable,str(E/'prepare.py'),str(out)],check=True)
 ring=out/'ring-pinned';subprocess.run([sys.executable,str(L/'prepare.py'),str(ring)],check=True)
 # Add the exact previously approved geometry-only owner/budget helpers.
 append(out/'owner.rs','\n#[path='+json.dumps(str(L/'ring.rs'))+']mod ring;pub(crate) use ring::LocalRing;\n')
 append(out/'budget.rs','\n#[path='+json.dumps(str(L/'budget_ring.rs'))+']mod ring_budget;\n')
 # Reuse the exact prior extension to original shared controller.
 c=(out/'controller.rs').read_text();rc=(ring/'controller.rs').read_text()
 if not rc.startswith(c):raise SystemExit('shared controller mismatch')
 (out/'controller.rs').write_text(rc)
 # Baseline read-only diagnostic method copied exactly from approved
 # local-ring study (no production gameplay ray edit action).
 bs=(ring/'baseline_session.rs').read_text();needle="\nimpl WindowSession<'_>{pub(crate) fn diagnostic_ray"
 assert bs.count(needle)==1
 append(out/'session_scene.rs',bs[bs.index(needle):])
 # Candidate Session is exact approved generated source, append exact
 # scene projection/owner borrow with ONLY Session type rename.
 rs=(ring/'ring_session.rs').read_text()
 (out/'ring_session.rs').write_text(rs+'\n#[path="ring_scene_view.rs"]mod scene_view;\n')
 scene=(S/'scene_view.rs').read_text();(out/'ring_scene_view.rs').write_text(change(scene,"impl<'r> WindowSession<'r>","impl<'r> RingWindowSession<'r>"))
 append(out/'adapter.rs','\n#[path="ring_session.rs"]mod ring_session;pub use ring_session::RingWindowSession;\n')
 # Exact prior generated original+diagnostic, original baseline semantics.
 (out/'original.rs').write_bytes((ring/'original.rs').read_bytes())
 (out/'ring_original.rs').write_bytes((ring/'ring_original.rs').read_bytes())
 # Full renderer / transfers unchanged code, separate namespace of same
 # implementation specialized to previously approved RingOriginalSession.
 # Actual mesh/cache and controller modules shared. No fence variant.
 s=(out/'presenter.rs').read_text();s=change(s,'original::OriginalSession','ring_original::RingOriginalSession as OriginalSession')
 (out/'ring_presenter.rs').write_text(s)
 s=(out/'service.rs').read_text();s=change(s,'original::{OriginalSession,Center,Shift,MoveToken,Phase,Counters,SessionError}','ring_original::{RingOriginalSession as OriginalSession,Center,Shift,MoveToken,Phase,Counters,SessionError}')
 s=change(s,'presenter::{Presenter,Surface,RenderBudget,Receipt,FrontStatus,RenderError,RenderCounters,Memory}','ring_presenter::{Presenter,Surface,RenderBudget,Receipt,FrontStatus,RenderError,RenderCounters,Memory}')
 s=change(s,'include!("service-transfer.rs");','include!("ring-service-transfer.rs");');s=change(s,'include!("service-present.rs");','include!("ring-service-present.rs");')
 (out/'ring_service.rs').write_text(s)
 for n in ('service-transfer.rs','service-present.rs'):
  (out/('ring-'+n)).write_text((out/n).read_text().replace('crate::presenter::','crate::ring_presenter::'))
 for f in R.glob('*.rs'):(out/f.name).write_bytes(f.read_bytes())
if __name__=='__main__':main()
