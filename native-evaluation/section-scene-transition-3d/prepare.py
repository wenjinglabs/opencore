#!/usr/bin/env python3
"""Join exact pinned 3D pose/budget and mesh/cache in a fresh scratch tree."""
import argparse,hashlib,json,subprocess,sys,shutil
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent
P=D/'section-window-pose-3d';M=D/'section-mesh-3d-cache';A=D/'section-controller-mesh-3d'
PINS={
 P/'prepare.py':'51a23ee6224377e918fed47eaffb0c71b8725e3038a4cc47d28e4babdcbbc0f6',
 P/'pose_gate.rs':'d3b6db7bb435a83c15a5225b03cd418eeff89fc99625252c47ef36357ed9e4a7',
 P/'session.rs':'90819d8ea7d3762014c32ea5a45c777e4f986d8ff7921d624da602a93b471b5e',
 M/'prepare.py':'74a9755c4d0e9c010c3f3cadb825950552781ff564925c92cb7a4336929a22b3',
 M/'cache.rs':'4dfe72bc2223ef46fbd3ab45ac72ff8254862513df6dbbc8df94cd944dc673c9',
 A/'min-anchor.rs':'edb647480747e0aa0391986402f5cf631e4622eafe84d1483926a3b399e98385',
 D/'voxel-opt/native/render.rs':'7554506e51b56d794a275399d6c2d5f8a6b6edfddb778ea6449db4e362534323',
}
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('source pin mismatch')
 subprocess.run([sys.executable,str(P/'prepare.py'),str(out)],check=True)
 mesh=out/'mesh-pinned';subprocess.run([sys.executable,str(M/'prepare.py'),str(mesh)],check=True)
 for f in ('mesh3.rs','diagnostic.rs','reference.rs','fixtures.rs','faces.rs','gl_common.rs','egl_helpers.rs','materials.rs','compact.rs','packed_gl.rs','cache.rs','context.rs'):
  shutil.copyfile(mesh/f,out/f)
 with (out/'mesh3.rs').open('ab') as f:f.write(b'\n'+(A/'min-anchor.rs').read_bytes())
 shutil.copyfile(D/'voxel-opt/native/render.rs',out/'flat_render.rs')
 with (out/'budget.rs').open('a') as f:f.write('\n#[path='+json.dumps(str(R/'scene_budget.rs'))+']mod scene_budget;\n')
 adapter=out/'adapter.rs';s=adapter.read_text()
 old='#[path='+json.dumps(str(P/'session.rs'))+']mod transition;'
 new='#[path='+json.dumps(str(out/'session_scene.rs'))+']mod transition;'
 if s.count(old)!=1:raise SystemExit('session include mismatch')
 adapter.write_text(s.replace(old,new))
 (out/'session_scene.rs').write_bytes((P/'session.rs').read_bytes()+('\n#[path='+json.dumps(str(R/'scene_view.rs'))+']mod scene_view;\n').encode())
 shutil.copyfile(R/'check.rs',out/'scene_check.rs')
if __name__=='__main__':main()
